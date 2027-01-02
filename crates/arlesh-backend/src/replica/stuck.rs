//! Noticing a change that is stuck while saving (`docs/spec/client-mode.md`, *A change that gets
//! stuck*).
//!
//! The task that runs the queue is the one that gets stuck, so it cannot be what notices. This
//! keeps its own ledger of the changes that are not saved, told by the queue as each one moves, and
//! a thread of its own looks at it once a second. Nothing here waits on anything the queue holds:
//! the one lock is taken for a moment's bookkeeping and never across a write.
//!
//! Only time the app was awake counts: each look adds at most two ticks, so a laptop that slept
//! for a night has not been stuck for a night.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, MutexGuard, Weak},
    time::{Duration, Instant},
};

use serde::Serialize;

mod describe;
pub use describe::Description;

/// One change that is not saved, as the windows list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StuckChange {
    /// What kind of change: a port method's name, or a gesture's.
    pub name: String,
    /// How many nodes it changes.
    pub count: usize,
    /// The node it changes, when it is of one.
    pub node: Option<String>,
    /// The title it gives that node, when it names one.
    pub title: Option<String>,
    /// For the stuck change, how long it has been running; `None` for the others.
    pub stuck_secs: Option<u64>,
    /// Sent to the server with no answer: the server may have saved it.
    pub maybe_saved: bool,
}

/// What the windows are told. The warning is up while `changes` is not empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StuckReport {
    /// Which telling this is: an older one that arrives late is ignored.
    pub version: u64,
    /// Every change not saved, in the order they were asked for.
    pub changes: Vec<StuckChange>,
    /// Set once, when a warning ends with everything saved: how many changes that was.
    pub saved: Option<usize>,
}

/// Told when the warning comes up, changes or goes.
pub type OnStuck = Arc<dyn Fn(&StuckReport) + Send + Sync>;

/// What the server said of a change that was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Saved.
    Saved,
    /// Refused: nothing was saved.
    Refused,
    /// No answer came: it may have been saved.
    Unknown,
}

/// A stretch of awake time.
#[derive(Debug, Clone, Copy)]
struct Running {
    age: Duration,
    seen: Instant,
}

impl Running {
    fn since(now: Instant) -> Self {
        Self {
            age: Duration::ZERO,
            seen: now,
        }
    }

    fn advance(&mut self, now: Instant, most: Duration) {
        self.age += now.saturating_duration_since(self.seen).min(most);
        self.seen = now;
    }
}

enum Phase {
    /// Not sent.
    Unsent,
    /// On its way to the server.
    Sending(Running),
    /// Sent, and no answer came.
    Unanswered,
}

struct Change {
    description: Description,
    phase: Phase,
}

/// What the queue's task is doing.
struct Step {
    /// The change it is writing, when it is writing one.
    change: Option<u64>,
    running: Running,
}

/// The warning that is up, or was until the changes it listed are all saved.
#[derive(Default)]
struct Episode {
    listed: BTreeSet<u64>,
    lost: bool,
}

/// The changes that are not saved, and for how long what is running has been.
pub struct Ledger {
    after: Duration,
    tick: Duration,
    changes: BTreeMap<u64, Change>,
    next: u64,
    step: Option<Step>,
    episode: Option<Episode>,
    told: StuckReport,
}

impl Ledger {
    /// A ledger that calls a change stuck once it has run for `after`, looked at every `tick`.
    pub fn new(after: Duration, tick: Duration) -> Self {
        Self {
            after,
            tick,
            changes: BTreeMap::new(),
            next: 0,
            step: None,
            episode: None,
            told: StuckReport::default(),
        }
    }

    /// A change was asked for.
    pub fn submit(&mut self, description: Description) -> u64 {
        let id = self.next;
        self.next += 1;
        self.changes.insert(
            id,
            Change {
                description,
                phase: Phase::Unsent,
            },
        );
        id
    }

    /// The queue's task started on something.
    pub fn busy(&mut self, now: Instant) {
        self.step = Some(Step {
            change: None,
            running: Running::since(now),
        });
    }

    /// The queue's task is waiting for something to do.
    pub fn idle(&mut self) {
        self.step = None;
    }

    /// The queue's task started writing `id`.
    pub fn writing(&mut self, id: u64, now: Instant) {
        self.step = Some(Step {
            change: Some(id),
            running: Running::since(now),
        });
    }

    /// `id` was sent to the server.
    pub fn sending(&mut self, id: u64, now: Instant) {
        if let Some(change) = self.changes.get_mut(&id) {
            change.phase = Phase::Sending(Running::since(now));
        }
    }

    /// The server's answer to `id` came, or did not.
    pub fn answered(&mut self, id: u64, outcome: Outcome) {
        match outcome {
            Outcome::Saved => {
                self.changes.remove(&id);
            }
            Outcome::Refused => self.dropped(id),
            Outcome::Unknown => {
                if let Some(change) = self.changes.get_mut(&id) {
                    change.phase = Phase::Unanswered;
                }
            }
        }
    }

    /// The queue let `id` go. One that was not saved before this never will be.
    pub fn dropped(&mut self, id: u64) {
        if self.changes.remove(&id).is_some() {
            if let Some(episode) = self.episode.as_mut() {
                episode.lost = true;
            }
        }
    }

    /// The stuck change, and how long it has been running.
    fn stuck(&self) -> Option<(u64, Duration)> {
        let oldest = *self.changes.keys().next()?;
        if let Some(step) = self
            .step
            .as_ref()
            .filter(|step| step.running.age >= self.after)
        {
            let named = step.change.filter(|id| self.changes.contains_key(id));
            return Some((named.unwrap_or(oldest), step.running.age));
        }
        self.changes
            .iter()
            .find_map(|(id, change)| match change.phase {
                Phase::Sending(running) if running.age >= self.after => Some((*id, running.age)),
                _ => None,
            })
    }

    fn listed(&self) -> Vec<StuckChange> {
        let Some((stuck, age)) = self.stuck() else {
            return Vec::new();
        };
        self.changes
            .iter()
            .map(|(id, change)| StuckChange {
                name: change.description.name.clone(),
                count: change.description.count,
                node: change.description.node.clone(),
                title: change.description.title.clone(),
                stuck_secs: (*id == stuck).then_some(age.as_secs()),
                maybe_saved: !matches!(change.phase, Phase::Unsent),
            })
            .collect()
    }

    /// The warning as it stands, for a window that was not listening when it came up.
    pub fn current(&self) -> StuckReport {
        StuckReport {
            version: self.told.version,
            changes: self.listed(),
            saved: None,
        }
    }

    /// While the warning is up: how many changes closing the app now would lose, and how many
    /// more the server may have.
    pub fn stuck_loss(&self) -> Option<(usize, usize)> {
        self.stuck()?;
        let sent = self
            .changes
            .values()
            .filter(|change| !matches!(change.phase, Phase::Unsent))
            .count();
        Some((self.changes.len() - sent, sent))
    }

    /// Looks at the clock, and answers what to tell the windows when that is not what they have.
    pub fn observe(&mut self, now: Instant) -> Option<StuckReport> {
        let most = self.tick * 2;
        if let Some(step) = self.step.as_mut() {
            step.running.advance(now, most);
        }
        for change in self.changes.values_mut() {
            if let Phase::Sending(running) = &mut change.phase {
                running.advance(now, most);
            }
        }
        let changes = self.listed();
        if !changes.is_empty() {
            let episode = self.episode.get_or_insert_with(Episode::default);
            episode.listed.extend(self.changes.keys());
        }
        let saved = match self.episode.take() {
            Some(episode) if self.changes.is_empty() => {
                (!episode.lost).then_some(episode.listed.len())
            }
            other => {
                self.episode = other;
                None
            }
        };
        if saved.is_none() && same_but_for_the_age(&changes, &self.told.changes) {
            return None;
        }
        self.told = StuckReport {
            version: self.told.version + 1,
            changes,
            saved,
        };
        Some(self.told.clone())
    }
}

/// Whether two lists differ only in how long the stuck change has been running, which the windows
/// count for themselves.
fn same_but_for_the_age(one: &[StuckChange], other: &[StuckChange]) -> bool {
    one.len() == other.len()
        && one.iter().zip(other).all(|(a, b)| {
            a.stuck_secs.is_some() == b.stuck_secs.is_some()
                && StuckChange {
                    stuck_secs: None,
                    ..a.clone()
                } == StuckChange {
                    stuck_secs: None,
                    ..b.clone()
                }
        })
}

/// The ledger as the queue and the app share it.
#[derive(Clone)]
pub struct Watch(Arc<Mutex<Ledger>>);

impl Watch {
    /// A watch calling a change stuck after `after`, with the thread that looks every `tick` and
    /// tells `on_stuck`. The thread ends once the watch is gone.
    pub fn start(after: Duration, tick: Duration, on_stuck: OnStuck) -> std::io::Result<Self> {
        let watch = Self(Arc::new(Mutex::new(Ledger::new(after, tick))));
        let ledger = Arc::downgrade(&watch.0);
        std::thread::Builder::new()
            .name("arlesh-stuck-watch".to_owned())
            .spawn(move || look(&ledger, tick, &on_stuck))?;
        Ok(watch)
    }

    fn lock(&self) -> MutexGuard<'_, Ledger> {
        lock(&self.0)
    }

    /// A change was asked for; it is listed until the answer is dropped or it is saved.
    pub fn submit(&self, description: Description) -> Entry {
        let id = self.lock().submit(description);
        Entry(Some(Handle {
            watch: self.clone(),
            id,
        }))
    }

    /// The queue's task is on something until the answer is dropped.
    pub fn busy(&self) -> Busy {
        self.lock().busy(Instant::now());
        Busy(self.clone())
    }

    /// The warning as it stands.
    pub fn current(&self) -> StuckReport {
        self.lock().current()
    }

    /// See [`Ledger::stuck_loss`].
    pub fn stuck_loss(&self) -> Option<(usize, usize)> {
        self.lock().stuck_loss()
    }
}

fn lock(ledger: &Mutex<Ledger>) -> MutexGuard<'_, Ledger> {
    // The ledger is only counters and a list: whole whatever panicked beside it.
    ledger
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn look(ledger: &Weak<Mutex<Ledger>>, tick: Duration, on_stuck: &OnStuck) {
    loop {
        std::thread::sleep(tick);
        let Some(ledger) = ledger.upgrade() else {
            return;
        };
        // Told outside the lock: the callback reaches the windows.
        let report = lock(&ledger).observe(Instant::now());
        if let Some(report) = report {
            if !report.changes.is_empty() && report.version == 1 {
                tracing::warn!(changes = report.changes.len(), "a change is stuck");
            }
            on_stuck(&report);
        }
    }
}

/// The queue's task on something: idle again when this is dropped.
pub struct Busy(Watch);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.lock().idle();
    }
}

/// One change in the ledger.
#[derive(Clone)]
pub struct Handle {
    watch: Watch,
    id: u64,
}

impl Handle {
    /// See [`Ledger::sending`].
    pub fn sending(&self) {
        self.watch.lock().sending(self.id, Instant::now());
    }

    /// See [`Ledger::answered`].
    pub fn answered(&self, outcome: Outcome) {
        self.watch.lock().answered(self.id, outcome);
    }
}

/// The ledger's place for a queued write, which goes with the write: however the queue lets it go,
/// it leaves the list.
#[derive(Default)]
pub struct Entry(Option<Handle>);

impl Entry {
    /// The write is being made on the board now.
    pub fn writing(&self) {
        if let Some(handle) = &self.0 {
            handle.watch.lock().writing(handle.id, Instant::now());
        }
    }

    /// A handle for the task that sends the write.
    pub fn handle(&self) -> Option<Handle> {
        self.0.clone()
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        if let Some(handle) = &self.0 {
            handle.watch.lock().dropped(handle.id);
        }
    }
}

#[cfg(test)]
mod tests;
