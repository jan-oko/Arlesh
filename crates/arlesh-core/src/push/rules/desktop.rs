//! What the desktop app tells its user, and when: the push rules run on the change events the app
//! already receives, in both modes (`docs/spec/notifications.md`, *On the desktop*).
//!
//! A phone is told by the server, which derives the board and keeps a record of what each device
//! was told. The desktop has no server to do that in Client mode, and in Standalone it is its own
//! server, so it follows the publisher's change events instead: [`DesktopNotifier`] holds a
//! [`BoardView`] kept true by those events, and each event is the same two steps the server's
//! look is, [`observed`](BoardView::observed) and [`plan`], against a record of its own.
//!
//! A notification the board has overtaken is named by [`DesktopNotifier::take_withdrawn`]. For a
//! Commitment that is the phone's rule, [`settled::review`], over the record kept here.
//!
//! Commitments wait for [`DesktopNotifier::catch_up`]: a board the app may act on, against which
//! it asks about what came due while it was closed, out of the [`Memory`] it kept.
//!
//! Pure, and told everything: the event, the switches, the time of nothing. Delivery is the
//! shell's.

use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::board::ChangeOrigin;

use crate::tasks::model::Verdict;

use super::super::model::Observed;
use super::{
    super::model::{Channel, Gone, PushEvent, SentEntry, UndoOutcome, CAPACITY_KEY, SETTLED},
    baseline,
    commitments::{self, Waiting},
    news, plan, settled, told as told_entries,
    view::{BoardView, Progressed, ViewError},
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

/// What the notifier keeps of Commitments across runs. The caller writes it down whenever it
/// differs from what was last written, which is only when what waits changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    /// The waiting Commitments this device has asked about, by fact key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<String>,
    /// When what waits last changed: one that came due after it was never heard of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commitments_seen_until: Option<NaiveDateTime>,
    /// The Commitments **Ask later** put off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminders: Vec<SentEntry>,
}

/// Follows a host's change events and says what to show. See the module's documentation.
#[derive(Debug, Clone, Default)]
pub struct DesktopNotifier {
    followed: Option<Followed>,
    told: Option<Vec<SentEntry>>,
    /// As the last run left it, until [`Self::catch_up`]; after it only the parts
    /// [`Self::memory`] does not read off `told`.
    memory: Memory,
    /// Whether Commitments are being told: not before [`Self::catch_up`].
    caught_up: bool,
    /// The keys whose notifications are to be taken down, until taken.
    withdrawn: Vec<String>,
    /// The missed Commitments the count at the start stands for, while any of them still waits.
    counted: BTreeSet<String>,
    /// How far each Task had got at the last look.
    progressed: HashMap<String, Progressed>,
    /// When the board was last looked at: a Commitment that came due since is told even of the
    /// user's own change.
    looked_at: Option<NaiveDateTime>,
}

impl DesktopNotifier {
    /// A notifier that has seen nothing: the first board it is given counts as already told.
    pub fn new() -> Self {
        Self::default()
    }

    /// A notifier that remembers `memory`, as [`Self::memory`] gave it to an earlier run.
    pub fn resuming(memory: Memory) -> Self {
        Self {
            memory,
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

    /// The keys of the notifications overtaken since this was last asked, whoever did it: a
    /// question or review no longer open (answered, released, archived or deleted), a Task's
    /// *Overdue* once it is no longer Overdue, a Task's *Overdue* or *new* once it was set In Progress or Done, skipped, archived or deleted, a
    /// Commitment's once it has a verdict or is archived or deleted, and the capacity lock's once
    /// nothing holds it, unless news of that takes its place.
    pub fn take_withdrawn(&mut self) -> Vec<String> {
        std::mem::take(&mut self.withdrawn)
    }

    /// Notes what the Tasks have moved on to, and withdraws the news of those that moved up.
    fn withdraw_overtaken(&mut self) {
        let Some(followed) = self.followed.as_ref() else {
            return;
        };
        let now = followed.view.task_progress();
        for (key, before) in &self.progressed {
            if now.get(key).copied().unwrap_or(Progressed::Over) > *before {
                let id = key.strip_prefix("task-").unwrap_or(key);
                self.withdrawn
                    .extend([format!("overdue:{id}"), format!("generated:{id}")]);
            }
        }
        self.progressed = now;
    }

    /// Whether `key` records the news of a Task that is closed or gone: the record is kept, so
    /// undoing that tells nothing again. One merely begun keeps its record while its fact holds, so
    /// that a window that lapses and comes round again is news.
    fn moved_on(&self, key: &str) -> bool {
        let id = key
            .strip_prefix("overdue:")
            .or_else(|| key.strip_prefix("generated:"));
        id.is_some_and(|id| {
            matches!(
                self.progressed.get(&format!("task-{id}")),
                None | Some(Progressed::Over)
            )
        })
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
    pub fn put_off(
        &mut self,
        key: &str,
        now: NaiveDateTime,
        minutes: Option<i64>,
    ) -> Result<NaiveDateTime, Gone> {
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
        let at = commitments::asks_again(now, minutes);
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

    /// Asks about what came due while the app was closed, once per run and only once a board is
    /// followed. `board` is one that can be acted on (the database's own, or the server's), not
    /// a copy kept from an earlier run: its Commitments replace those held.
    ///
    /// Asked about are the waiting Commitments that came due since the last run noted a change,
    /// those it had asked about and that still wait, and those whose **Ask later** is due. A
    /// device with no memory has missed none.
    pub fn catch_up(
        &mut self,
        board: &Value,
        switches: &Switches,
        now: NaiveDateTime,
    ) -> Result<Vec<PushEvent>, ViewError> {
        let Some(followed) = self.followed.as_mut().filter(|_| !self.caught_up) else {
            return Ok(Vec::new());
        };
        followed
            .view
            .adopt_commitments(BoardView::from_json(board)?);
        let waiting = followed.view.commitments_waiting(now);
        self.caught_up = true;
        let memory = std::mem::take(&mut self.memory);
        let asked: HashSet<&str> = memory.asked.iter().map(String::as_str).collect();
        let mut still_asked = BTreeSet::new();
        let mut due = Vec::new();
        for one in waiting {
            let key = one.event.key.clone();
            let reminder = memory.reminders.iter().find(|entry| entry.key == key);
            let put_off = reminder.filter(|entry| {
                !commitments::still_told(std::slice::from_ref(*entry), now).is_empty()
            });
            let ask = match reminder {
                Some(_) => put_off.is_none(),
                None => {
                    asked.contains(key.as_str())
                        || commitments::came_due_unseen(one.since, memory.commitments_seen_until)
                }
            };
            self.record(SentEntry {
                key: key.clone(),
                value: put_off.map(|entry| entry.value.clone()).unwrap_or_default(),
            });
            let ask = ask && switches.is_on(one.event.channel);
            if ask || asked.contains(key.as_str()) {
                still_asked.insert(key);
            }
            if ask {
                due.push(one);
            }
        }
        self.memory.asked = still_asked.into_iter().collect();
        self.memory.commitments_seen_until = Some(now);
        self.looked_at = Some(now);
        let due_keys: Vec<String> = due.iter().map(|one| one.event.key.clone()).collect();
        let events = commitments::missed(due);
        self.counted = due_keys
            .into_iter()
            .filter(|key| events.iter().all(|event| event.key != *key))
            .collect();
        Ok(events)
    }

    /// What is to be kept over a restart.
    pub fn memory(&self) -> Memory {
        if !self.caught_up {
            return self.memory.clone();
        }
        Memory {
            reminders: self.put_offs(),
            ..self.memory.clone()
        }
    }

    /// The reminders still owed.
    fn put_offs(&self) -> Vec<SentEntry> {
        self.told
            .iter()
            .flatten()
            .filter(|entry| commitments::is_put_off(&entry.value))
            .cloned()
            .collect()
    }

    /// The Commitments recorded as told and still asking: those that wait.
    fn told_commitments(&self) -> BTreeSet<String> {
        self.told
            .iter()
            .flatten()
            .filter(|entry| is_commitment(&entry.key))
            .filter(|entry| entry.value != SETTLED && !settled::is_lapsed(&entry.value))
            .map(|entry| entry.key.clone())
            .collect()
    }

    /// Notes what waits now that it may differ from `before`, and that `events` asked about it.
    fn remember(&mut self, before: &BTreeSet<String>, events: &[PushEvent], now: NaiveDateTime) {
        let held = self.told_commitments();
        if held != *before {
            self.memory.commitments_seen_until = Some(now);
        }
        let mut asked: BTreeSet<String> = self.memory.asked.drain(..).collect();
        asked.extend(events.iter().map(|event| event.key.clone()));
        asked.retain(|key| held.contains(key));
        self.memory.asked = asked.into_iter().collect();
    }

    /// Takes down the question of each Commitment that has its answer, or is gone, keeping the
    /// record so that taking the verdict back asks nothing again.
    fn settle_commitments(&mut self, now: NaiveDateTime) {
        let Some(followed) = self.followed.as_ref().filter(|_| self.caught_up) else {
            return;
        };
        let withdrawn = &mut self.withdrawn;
        self.told.get_or_insert_with(Vec::new).retain_mut(|entry| {
            if !is_commitment(&entry.key) {
                return true;
            }
            let key = entry.key.replacen(':', "-", 1);
            let (ended, standing) = followed.view.commitment_standing(&key, now);
            match settled::review(&entry.value, ended, standing) {
                settled::Review::Keep => true,
                settled::Review::Mark(value) => {
                    entry.value = value.to_owned();
                    true
                }
                settled::Review::Forget => false,
                settled::Review::Withdraw { keep } => {
                    withdrawn.push(entry.key.clone());
                    entry.value = SETTLED.to_owned();
                    keep
                }
            }
        });
        if self.counted.is_empty() {
            return;
        }
        let waiting = self.told_commitments();
        self.counted.retain(|key| waiting.contains(key));
        if self.counted.is_empty() {
            self.withdrawn.push(commitments::MISSED_KEY.to_owned());
        }
    }

    fn record(&mut self, entry: SentEntry) {
        let told = self.told.get_or_insert_with(Vec::new);
        told.retain(|each| each.key != entry.key);
        told.push(entry);
    }

    /// Everything true on the first board counts as told. Commitments are
    /// [`Self::catch_up`]'s.
    fn start(&mut self, now: NaiveDateTime) {
        let (observed, _) = self.observed(now);
        self.told = Some(baseline(&observed));
        self.withdraw_overtaken();
        self.looked_at = Some(now);
    }

    /// What is true on the board followed at `now`, with the Commitments waiting among it.
    fn observed(&self, now: NaiveDateTime) -> (Observed, Vec<Waiting>) {
        let Some(followed) = self.followed.as_ref() else {
            return (Observed::default(), Vec::new());
        };
        let mut observed = followed.view.observed(followed.view.capacity_locked());
        let waiting = if self.caught_up {
            followed.view.commitments_waiting(now)
        } else {
            Vec::new()
        };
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
        self.withdraw_overtaken();
        let (observed, waiting) = self.observed(now);
        let looked_at = self.looked_at.replace(now);
        let waited = self.told_commitments();
        self.settle_commitments(now);
        let told = self.told.get_or_insert_with(Vec::new);
        let before = told.clone();
        let mut counted_as_told = commitments::still_told(told, now);
        counted_as_told.retain(|entry| !settled::is_lapsed(&entry.value));
        let mut plan = plan(&observed, &counted_as_told);
        // With Overdue switched off, a Task born Overdue is still told as new.
        if switches.is_on(Channel::TaskOverdue) {
            news::fold(&mut plan.send);
        }
        let covered: HashSet<&str> = counted_as_told
            .iter()
            .filter(|entry| entry.value == settled::COVERED)
            .map(|entry| entry.key.as_str())
            .collect();
        let forget: Vec<String> = plan
            .forget
            .iter()
            .filter(|key| {
                !is_commitment(key) && !self.moved_on(key) && !covered.contains(key.as_str())
            })
            .cloned()
            .collect();
        // A question closed, or a Task no longer Overdue: its notification asks nothing.
        let over = forget
            .iter()
            .filter(|key| key.starts_with("question:") || key.starts_with("overdue:"));
        self.withdrawn.extend(over.cloned());
        let told = self.told.get_or_insert_with(Vec::new);
        told.retain(|entry| !forget.contains(&entry.key));
        for entry in news::unfold(told_entries(&plan.send)) {
            told.retain(|each| each.key != entry.key);
            told.push(entry);
        }
        let cleared_now = plan
            .send
            .iter()
            .any(|event| event.channel == Channel::CapacityCleared);
        let events: Vec<PushEvent> = plan
            .send
            .into_iter()
            .filter(|event| switches.is_on(event.channel))
            .filter(|event| {
                !silent
                    || looked_at.is_some_and(|since| {
                        commitments::made_by_time(event, &waiting, &before, since)
                    })
            })
            .collect();
        // News that the lock cleared takes the lock's place; unshown, the lock's has to go.
        let cleared = |event: &PushEvent| event.channel == Channel::CapacityCleared;
        if cleared_now && !events.iter().any(cleared) {
            self.withdrawn.push(CAPACITY_KEY.to_owned());
        }
        if self.caught_up {
            let asked: Vec<PushEvent> = events
                .iter()
                .filter(|event| event.channel == Channel::CommitmentDue)
                .cloned()
                .collect();
            self.remember(&waited, &asked, now);
        }
        events
    }
}

/// Whether `key` records a Commitment.
fn is_commitment(key: &str) -> bool {
    key.starts_with("commitment:")
}

#[cfg(test)]
mod tests;
