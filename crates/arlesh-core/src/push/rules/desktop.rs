//! What the desktop app tells its user, and when: the push rules run on the change events the app
//! already receives, in both modes (`docs/spec/notifications.md`, *On the desktop*).
//!
//! A phone is told by the server, which derives the board and keeps a record of what each device
//! was told. The desktop has no server to do that in Client mode, and in Standalone it is its own
//! server, so it follows the publisher's change events instead: [`DesktopNotifier`] holds a
//! [`BoardView`] kept true by those events, and each event is the same two steps the server's
//! look is, [`observed`](BoardView::observed) and [`plan`], against a record of its own.
//!
//! Pure, and told everything: the event, the switches, the time of nothing. Delivery is the
//! shell's.

use std::collections::HashSet;

use chrono::NaiveDateTime;
use serde_json::Value;

use crate::board::ChangeOrigin;

use crate::tasks::model::Verdict;

use super::super::model::Observed;
use super::{
    super::model::{Channel, Gone, PushEvent, SentEntry, UndoOutcome},
    baseline,
    commitments::{self, Waiting},
    plan, told as told_entries,
    view::{BoardView, ViewError},
};

/// Which events this device shows: one switch per [`Channel`], all on until the user switches one
/// off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Switches {
    off: HashSet<Channel>,
}

impl Switches {
    /// Switches with exactly `off` switched off.
    pub fn with_off(off: impl IntoIterator<Item = Channel>) -> Self {
        Self {
            off: off.into_iter().collect(),
        }
    }

    /// Whether `channel` is shown.
    pub fn is_on(&self, channel: Channel) -> bool {
        !self.off.contains(&channel)
    }
}

/// One change event, as the notifier reads it.
#[derive(Debug, Clone, Copy)]
pub struct Change<'a> {
    /// The run of the host the event belongs to.
    pub epoch: &'a str,
    /// The publication the event brings the board to; `None` for an older host's event.
    pub seq: Option<u64>,
    /// The changed entries, when they were sent.
    pub changes: Option<&'a Value>,
    /// Whether the host says to load the whole board instead.
    pub reload: bool,
    /// Who caused the publication's changes; `None` for a host that does not say, which is told as
    /// anyone but the user.
    pub origin: Option<ChangeOrigin>,
    /// The time the event is read at.
    pub now: NaiveDateTime,
}

/// What a change event asks of the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intake {
    /// Show these notifications.
    Show(Vec<PushEvent>),
    /// The event cannot be followed (a gap, a new run, no changes): load the whole board and
    /// [`DesktopNotifier::load`] it.
    Resync,
}

#[derive(Debug, Clone)]
struct Followed {
    view: BoardView,
    epoch: String,
    seq: u64,
}

/// Follows a host's change events and says what to show. See the module's documentation.
#[derive(Debug, Clone, Default)]
pub struct DesktopNotifier {
    followed: Option<Followed>,
    told: Option<Vec<SentEntry>>,
    /// The Commitments **Ask later** put off in an earlier run, until the first board is in.
    put_off: Vec<SentEntry>,
    /// When the board was last looked at: a Commitment that came due since is told even of the
    /// user's own change.
    looked_at: Option<NaiveDateTime>,
}

impl DesktopNotifier {
    /// A notifier that has seen nothing: the first board it is given counts as already told.
    pub fn new() -> Self {
        Self::default()
    }

    /// A notifier that still owes the reminders `put_off`, as [`Self::put_offs`] gave them.
    pub fn with_put_offs(put_off: Vec<SentEntry>) -> Self {
        Self {
            put_off,
            ..Self::default()
        }
    }

    /// Takes in a whole board (`GET /board/current` as JSON) at publication `seq` of `epoch`.
    ///
    /// The first board ever taken in counts as already told, so starting the app tells of nothing
    /// that was true before. A later one (after a gap, or a new run of the server) is read like any
    /// event: what is new on it is told.
    pub fn load(
        &mut self,
        board: &Value,
        epoch: &str,
        seq: u64,
        switches: &Switches,
        now: NaiveDateTime,
    ) -> Result<Vec<PushEvent>, ViewError> {
        let view = BoardView::from_json(board)?;
        self.followed = Some(Followed {
            view,
            epoch: epoch.to_owned(),
            seq,
        });
        if self.told.is_none() {
            self.start(now);
            return Ok(Vec::new());
        }
        Ok(self.tell(None, switches, now))
    }

    /// Follows one change event.
    pub fn follow(&mut self, change: &Change<'_>, switches: &Switches) -> Intake {
        let (Some(seq), Some(changes), false) = (change.seq, change.changes, change.reload) else {
            return Intake::Resync;
        };
        let Some(followed) = self.followed.as_mut() else {
            return Intake::Resync;
        };
        if followed.epoch != change.epoch || seq > followed.seq + 1 {
            return Intake::Resync;
        }
        if seq <= followed.seq {
            return Intake::Show(Vec::new());
        }
        if followed.view.apply(changes).is_err() {
            return Intake::Resync;
        }
        followed.seq = seq;
        Intake::Show(self.tell(change.origin, switches, change.now))
    }

    /// Looks again with nothing written: a Commitment's window ends, and a reminder comes due, by
    /// time alone.
    pub fn tick(&mut self, switches: &Switches, now: NaiveDateTime) -> Vec<PushEvent> {
        if self.told.is_none() {
            return Vec::new();
        }
        self.tell(None, switches, now)
    }

    /// **Ask later**: the Commitment `key` names (`commitment:3`) is asked about again. Answers
    /// when, or what it now is if it no longer waits.
    pub fn put_off(&mut self, key: &str, now: NaiveDateTime) -> Result<NaiveDateTime, Gone> {
        let Some(followed) = self.followed.as_ref() else {
            return Err(Gone::NotThere);
        };
        let waits = followed
            .view
            .commitments_waiting(now)
            .iter()
            .any(|one| one.event.key == key);
        if !waits {
            let judged = followed
                .view
                .verdict(&key.replacen(':', "-", 1))
                .filter(|verdict| *verdict != Verdict::Unresolved);
            return Err(judged.map_or(Gone::NotThere, |verdict| Gone::Judged { verdict }));
        }
        let at = commitments::asks_again(now);
        self.record(SentEntry {
            key: key.to_owned(),
            value: commitments::put_off(at),
        });
        Ok(at)
    }

    /// **Undo** of **Ask later**: the Commitment counts as told again, so no reminder comes.
    pub fn cancel_put_off(&mut self, key: &str) -> UndoOutcome {
        let held = self
            .told
            .as_ref()
            .and_then(|told| told.iter().find(|entry| entry.key == key));
        let Some(entry) = held else {
            return UndoOutcome::Stale;
        };
        if !commitments::is_put_off(&entry.value) {
            return UndoOutcome::Already;
        }
        self.record(SentEntry {
            key: key.to_owned(),
            value: String::new(),
        });
        UndoOutcome::Undone
    }

    /// The reminders still owed, to be kept over a restart.
    pub fn put_offs(&self) -> Vec<SentEntry> {
        self.told
            .as_ref()
            .unwrap_or(&self.put_off)
            .iter()
            .filter(|entry| commitments::is_put_off(&entry.value))
            .cloned()
            .collect()
    }

    fn record(&mut self, entry: SentEntry) {
        let told = self.told.get_or_insert_with(Vec::new);
        told.retain(|each| each.key != entry.key);
        told.push(entry);
    }

    /// Everything true on the first board counts as told, the reminders still owed aside.
    fn start(&mut self, now: NaiveDateTime) {
        let (observed, _) = self.observed(now);
        self.told = Some(baseline(&observed));
        let holding: HashSet<&str> = observed
            .facts
            .iter()
            .map(|fact| fact.key.as_str())
            .collect();
        for entry in std::mem::take(&mut self.put_off) {
            if holding.contains(entry.key.as_str()) {
                self.record(entry);
            }
        }
        self.looked_at = Some(now);
    }

    /// What is true on the board followed at `now`, with the Commitments waiting among it.
    fn observed(&self, now: NaiveDateTime) -> (Observed, Vec<Waiting>) {
        let Some(followed) = self.followed.as_ref() else {
            return (Observed::default(), Vec::new());
        };
        let mut observed = followed.view.observed(followed.view.capacity_locked());
        let waiting = followed.view.commitments_waiting(now);
        observed
            .facts
            .extend(waiting.iter().map(|one| one.event.clone()));
        (observed, waiting)
    }

    /// What is new on the board now: recorded as told whether or not it is shown, so a switch
    /// turned on later does not bring back what it missed.
    ///
    /// Nothing is shown of the user's own change: whatever it made true is recorded as told, so it
    /// is not owed later either. A Commitment time asked for since the last look is shown all the
    /// same.
    fn tell(
        &mut self,
        origin: Option<ChangeOrigin>,
        switches: &Switches,
        now: NaiveDateTime,
    ) -> Vec<PushEvent> {
        let silent = origin.is_some_and(|origin| !origin.notifies());
        let (observed, waiting) = self.observed(now);
        let looked_at = self.looked_at.replace(now);
        let told = self.told.get_or_insert_with(Vec::new);
        let before = told.clone();
        let plan = plan(&observed, &commitments::still_told(told, now));
        told.retain(|entry| !plan.forget.contains(&entry.key));
        for entry in told_entries(&plan.send) {
            told.retain(|each| each.key != entry.key);
            told.push(entry);
        }
        plan.send
            .into_iter()
            .filter(|event| switches.is_on(event.channel))
            .filter(|event| {
                !silent
                    || looked_at.is_some_and(|since| {
                        commitments::made_by_time(event, &waiting, &before, since)
                    })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
