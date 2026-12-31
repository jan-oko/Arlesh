//! Desktop notifications: the board events the phone is told of, shown by the system while the app
//! runs, tray included (`docs/spec/notifications.md`, *On the desktop*).
//!
//! The rules are the core's ([`arlesh_core::push::rules::desktop`]): this module is the one process
//! -wide [`Notifications`] that feeds them the change events the app already receives, in both modes,
//! and hands what they say to a [`Deliver`]. One service for the whole process is what makes
//! several windows produce one notification: the windows never see the events as a trigger, the
//! shell does, once.
//!
//! The switches, how long a result stays, the snooze time and what is remembered of Commitments (those asked about,
//! the reminders **Ask later** owes) are this device's own,
//! in `notifications.json` beside the mode setting: the server stores none for the phone either
//! (Android keeps them), and a switch for the desktop must not follow the board to another machine.
//!
//! On Linux the notifications carry the phone's buttons: [`desk`] holds what is on screen, [`look`]
//! what each reads, [`bus`] speaks to the notification service and [`press`] writes.

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, MutexGuard,
    },
};

use arlesh_core::push::rules::{commitments::MISSED_KEY, snooze};
use arlesh_core::push::{
    model::{Channel, Gone, PushEvent, UndoOutcome},
    rules::desktop::{Change, DesktopNotifier, Intake, Memory, Switches},
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::backend::revision::{BoardChange, CurrentBoard};

#[cfg(target_os = "linux")]
pub mod bus;
pub mod compose;
pub mod desk;
pub mod look;
#[cfg(target_os = "linux")]
pub mod menu;
pub mod press;
#[cfg(test)]
mod tests;

/// The file in the app's data directory that holds the switches.
pub const SETTINGS_FILE: &str = "notifications.json";

/// How many seconds a result stays unless the device says otherwise.
pub const DEFAULT_RESULT_SECONDS: u32 = 3;
/// What the device may say instead.
const RESULT_SECONDS: std::ops::RangeInclusive<u32> = 1..=30;

/// What the user sees: a notification's title and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The channel it belongs to.
    pub channel: Channel,
    /// The title: the app's name, as the phone's.
    pub title: String,
    /// What happened, and to which Task.
    pub text: String,
    /// The Task it is about, keyed as the board keys it (`task-12`), if it is about one.
    pub task: Option<String>,
    /// The open wait an agent's question is about (the id after `question:` in the fact's key).
    pub wait: Option<String>,
    /// The fact it tells of, which its buttons are read off the board for.
    pub event: PushEvent,
}

/// What a click on a notice shows: the Review list at a Task, focusing one wait's box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewTarget<'a> {
    /// The Task that holds the question, keyed as the board keys it.
    pub task: &'a str,
    /// The question itself, when the notice knows it.
    pub wait: Option<&'a str>,
}

impl Notice {
    /// What to show in the Review list when this notice is clicked: only an agent's question opens
    /// anything, and only when it names its Task. Every other notice does nothing on a click, as
    /// before.
    pub fn review_target(&self) -> Option<ReviewTarget<'_>> {
        match (self.channel, self.task.as_deref()) {
            (Channel::AgentQuestion, Some(task)) => Some(ReviewTarget {
                task,
                wait: self.wait.as_deref(),
            }),
            _ => None,
        }
    }
}

/// The wait an agent's question is about: the fact's key is `question:<wait>`.
fn wait_of(event: &PushEvent) -> Option<String> {
    match event.channel {
        Channel::AgentQuestion => event.key.strip_prefix("question:").map(str::to_owned),
        _ => None,
    }
}

/// The words of a notification: the phone's (`push_strings.xml`), in English.
pub fn notice_for(event: &PushEvent) -> Notice {
    let title = event.title.as_deref().unwrap_or_default();
    let text = match event.channel {
        Channel::CommitmentDue if event.key == MISSED_KEY => format!(
            "{} more commitments are waiting for a verdict. Open Arlesh to judge them.",
            event.value
        ),
        Channel::AgentQuestion => format!("An agent is waiting for your answer: {title}"),
        Channel::TaskOverdue => format!("Overdue: {title}"),
        Channel::TaskGenerated => format!("New task: {title}"),
        Channel::CapacityLocked => "Agent capacity lock set".to_owned(),
        Channel::CapacityCleared => "Agent capacity lock cleared".to_owned(),
        Channel::CommitmentDue => format!("Kept or broken? {title}"),
        // The phone's only: the desktop's facts never hold one.
        Channel::TaskProgress => format!("In progress: {title}"),
    };
    Notice {
        channel: event.channel,
        title: "Arlesh".to_owned(),
        text,
        task: event.task.clone(),
        wait: wait_of(event),
        event: event.clone(),
    }
}

/// Shows a notice to the user.
pub trait Deliver: Send + Sync {
    /// Shows `notice`. A failure is the deliverer's to log: it is never the board's.
    fn show(&self, notice: &Notice);

    /// Takes down the notification of the fact `key` names, if one is up and it can be. Only where
    /// the app speaks to the notification service itself.
    fn withdraw(&self, _key: &str) {}
}

/// A deliverer whose notices are shown on a thread of their own, one at a time and in order.
///
/// Events are followed on the async runtime, and showing a notification must not happen there: on
/// Linux it blocks on a tokio runtime of its own, which panics the task that asked. One that
/// cannot be shown, by a panic included, is logged and the next is shown.
pub struct OwnThread {
    notices: mpsc::Sender<Notice>,
}

impl OwnThread {
    /// Starts the thread that shows `deliver`'s notices. It ends when this is dropped.
    pub fn spawn(deliver: impl Deliver + 'static) -> std::io::Result<Self> {
        let (notices, queue) = mpsc::channel::<Notice>();
        std::thread::Builder::new()
            .name("notifications".to_owned())
            .spawn(move || {
                for notice in queue {
                    if catch_unwind(AssertUnwindSafe(|| deliver.show(&notice))).is_err() {
                        tracing::error!(
                            channel = notice.channel.as_str(),
                            "showing a notification panicked"
                        );
                    }
                }
            })?;
        Ok(Self { notices })
    }
}

impl Deliver for OwnThread {
    fn show(&self, notice: &Notice) {
        if self.notices.send(notice.clone()).is_err() {
            tracing::warn!(
                channel = notice.channel.as_str(),
                "no thread to show a notification on"
            );
        }
    }
}

/// One switch as the settings page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Switch {
    /// The event.
    pub channel: Channel,
    /// Whether it is shown.
    pub enabled: bool,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct SettingsFile {
    #[serde(default)]
    off: Vec<Channel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    snooze_minutes: Option<i64>,
    /// What is remembered of Commitments over a restart.
    #[serde(flatten)]
    memory: Memory,
}

/// What this device keeps, in `notifications.json`.
struct SettingsStore {
    path: PathBuf,
    held: Mutex<SettingsFile>,
}

impl SettingsStore {
    fn open(app_dir: &Path) -> Self {
        let path = app_dir.join(SETTINGS_FILE);
        let file: SettingsFile = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| {
                serde_json::from_str(&text)
                    .map_err(|error| {
                        tracing::warn!(error = %error, "could not read the notification settings");
                    })
                    .ok()
            })
            .unwrap_or_default();
        Self {
            path,
            held: Mutex::new(file),
        }
    }

    fn current(&self) -> SettingsFile {
        lock(&self.held).clone()
    }

    fn switches(&self) -> Switches {
        Switches::with_off(lock(&self.held).off.clone())
    }

    /// Changes what is held and writes it; nothing is kept when the write fails.
    fn change(&self, change: impl FnOnce(&mut SettingsFile)) -> std::io::Result<()> {
        let mut held = lock(&self.held);
        let mut next = held.clone();
        change(&mut next);
        let text = serde_json::to_string_pretty(&next).map_err(std::io::Error::other)?;
        // Replaced whole, so a power cut leaves the old file or the new one.
        let beside = self.path.with_extension("json.new");
        let mut file = std::fs::File::create(&beside)?;
        std::io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&beside, &self.path)?;
        *held = next;
        Ok(())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the shell does after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followed {
    /// The event was followed, and whatever it said is shown.
    Done,
    /// The event could not be followed: load the whole board and give it to [`Notifications::load`].
    NeedsBoard,
}

/// The one notification service of the process. See the module's documentation.
pub struct Notifications {
    notifier: Mutex<DesktopNotifier>,
    store: SettingsStore,
    deliver: Arc<dyn Deliver>,
    loading: AtomicBool,
}

fn raw_json(raw: &serde_json::value::RawValue) -> Option<Value> {
    serde_json::from_str(raw.get()).ok()
}

/// The device's clock, as the board tells its time.
fn now() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

impl Notifications {
    /// A service showing through `deliver`, with the settings saved in `app_dir`.
    pub fn new(app_dir: &Path, deliver: Arc<dyn Deliver>) -> Self {
        let store = SettingsStore::open(app_dir);
        let notifier = DesktopNotifier::resuming(store.current().memory);
        Self {
            notifier: Mutex::new(notifier),
            store,
            deliver,
            loading: AtomicBool::new(false),
        }
    }

    /// Follows one change event, as a window is told it.
    pub fn on_change(&self, change: &BoardChange) -> Followed {
        let changes = change.changes.as_deref().and_then(raw_json);
        let event = Change {
            epoch: &change.epoch,
            seq: change.seq,
            changes: changes.as_ref(),
            reload: change.reload || (change.changes.is_some() && changes.is_none()),
            origin: change.origin,
            now: now(),
        };
        let intake = self.with_notifier(|notifier, switches| notifier.follow(&event, switches));
        match intake {
            Intake::Show(events) => {
                self.show(&events);
                Followed::Done
            }
            Intake::Resync => Followed::NeedsBoard,
        }
    }

    /// Takes in the whole board: the first one counts as told, a later one tells what is new.
    pub fn load(&self, board: &CurrentBoard) {
        let (Some(json), Some(stamp)) = (raw_json(&board.load), board.revision.as_ref()) else {
            tracing::warn!("a board without a revision cannot be followed for notifications");
            return;
        };
        let seq = board.seq.unwrap_or(0);
        let shown = self.with_notifier(|notifier, switches| {
            notifier.load(&json, &stamp.epoch, seq, switches, now())
        });
        match shown {
            Ok(events) => self.show(&events),
            Err(error) => {
                tracing::warn!(error = %error, "the board could not be read for notifications")
            }
        }
    }

    /// Asks about the Commitments that came due while the app was closed, off a board that can be
    /// acted on: this device's own, or the server's. Once, after the first [`Self::load`].
    pub fn catch_up(&self, board: &CurrentBoard) {
        let Some(json) = raw_json(&board.load) else {
            tracing::warn!("the board for missed Commitments could not be read");
            return;
        };
        let shown =
            self.with_notifier(|notifier, switches| notifier.catch_up(&json, switches, now()));
        match shown {
            Ok(events) => self.show(&events),
            Err(error) => {
                tracing::warn!(error = %error, "the board could not be read for missed Commitments")
            }
        }
    }

    /// Looks again with nothing written: what time alone brings, a Commitment's window ending or a
    /// reminder coming due.
    pub fn tick(&self) {
        let events = self.with_notifier(|notifier, switches| notifier.tick(switches, now()));
        self.show(&events);
    }

    /// **Ask later** on the Commitment `key` names: when it is asked about again.
    pub fn put_off(&self, key: &str) -> Result<NaiveDateTime, Gone> {
        let minutes = self.snooze_minutes();
        self.with_notifier(|notifier, _| notifier.put_off(key, now(), Some(minutes)))
    }

    /// **Undo** of **Ask later**.
    pub fn cancel_put_off(&self, key: &str) -> UndoOutcome {
        self.with_notifier(|notifier, _| notifier.cancel_put_off(key))
    }

    /// Claims the right to load the board for this service: `false` while another load runs.
    pub fn begin_load(&self) -> bool {
        !self.loading.swap(true, Ordering::AcqRel)
    }

    /// Releases what [`Self::begin_load`] claimed.
    pub fn end_load(&self) {
        self.loading.store(false, Ordering::Release);
    }

    /// Every event with whether the user has it switched on.
    pub fn switches(&self) -> Vec<Switch> {
        let switches = self.store.switches();
        Channel::ON_DESKTOP
            .into_iter()
            .map(|channel| Switch {
                channel,
                enabled: switches.is_on(channel),
            })
            .collect()
    }

    /// Switches one event on or off, and keeps the choice.
    pub fn set_enabled(&self, channel: Channel, enabled: bool) -> std::io::Result<()> {
        self.store.change(|file| {
            file.off.retain(|each| *each != channel);
            if !enabled {
                file.off.push(channel);
            }
        })
    }

    /// How many seconds a result of a button stays, and its **Undo** with it.
    pub fn result_seconds(&self) -> u32 {
        let stored = self.store.current().result_seconds;
        stored
            .unwrap_or(DEFAULT_RESULT_SECONDS)
            .clamp(*RESULT_SECONDS.start(), *RESULT_SECONDS.end())
    }

    /// Keeps how long a result stays, within what it may be.
    pub fn set_result_seconds(&self, seconds: u32) -> std::io::Result<()> {
        let seconds = seconds.clamp(*RESULT_SECONDS.start(), *RESULT_SECONDS.end());
        self.store
            .change(|file| file.result_seconds = Some(seconds))
    }

    /// How long **Ask later** waits on this device.
    pub fn snooze_minutes(&self) -> i64 {
        snooze::minutes(self.store.current().snooze_minutes)
    }

    /// Keeps the snooze time, within what it may be.
    pub fn set_snooze_minutes(&self, minutes: i64) -> std::io::Result<()> {
        let minutes = minutes.clamp(snooze::MIN_MINUTES, snooze::MAX_MINUTES);
        self.store
            .change(|file| file.snooze_minutes = Some(minutes))
    }

    /// Runs `work` on the notifier with the switches, and keeps what it then remembers.
    fn with_notifier<T>(&self, work: impl FnOnce(&mut DesktopNotifier, &Switches) -> T) -> T {
        let switches = self.store.switches();
        let mut notifier = lock(&self.notifier);
        let done = work(&mut notifier, &switches);
        for key in notifier.take_withdrawn() {
            self.deliver.withdraw(&key);
        }
        let memory = notifier.memory();
        if memory != self.store.current().memory {
            let kept = self.store.change(|file| file.memory = memory);
            if let Err(error) = kept {
                tracing::warn!(error = %error, "could not keep what was asked about");
            }
        }
        done
    }

    fn show(&self, events: &[PushEvent]) {
        for event in events {
            self.deliver.show(&notice_for(event));
        }
    }
}
