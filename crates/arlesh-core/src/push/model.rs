//! What phone push notifications are made of: the five kinds of event, and what the server
//! records about each device. See `docs/spec/notifications.md`.

use serde::{Deserialize, Serialize};

/// The key under which the lock state last notified is recorded.
pub const CAPACITY_KEY: &str = "capacity";

/// The reserved key under which what a device's app supports is recorded. No look forgets it.
pub const SUPPORTS_KEY: &str = "supports";

/// What an app says it supports when its notifications can carry buttons.
pub const SUPPORTS_ACTIONS: &str = "actions";

/// What an app says it supports when it has the Commitments channel.
pub const SUPPORTS_COMMITMENT_DUE: &str = "commitment_due";

/// What an app says it supports when it can mirror the Tasks in progress.
pub const SUPPORTS_TASK_PROGRESS: &str = "task_progress";

/// The value of an event that takes a notification down: once sent, its record is forgotten.
pub const WITHDRAWN: &str = "withdraw";

/// The value of an event that takes a notification down and leaves its record, which then reads
/// so: the fact still holds, and it is not to be announced again.
pub const SETTLED: &str = "settled";

/// The value of an Overdue event that stands for "New task" too: the Task was born Overdue. A
/// phone with the Overdue channel switched off shows it as a new Task.
pub const WITH_NEW: &str = "with_new";

/// [`WITH_NEW`], of a Task already begun.
pub const WITH_NEW_BEGUN: &str = "with_new_begun";

/// Whether an event of this value takes a notification down.
pub fn is_withdrawal(value: &str) -> bool {
    value == WITHDRAWN || value == SETTLED
}

/// What an app says it supports when it can be told to take down a notification of an agent's
/// wait, or of an Overdue or new Task, and keeps what must not be lost when it does.
pub const SUPPORTS_CLOSED_WITHDRAWAL: &str = "closed_withdrawal";

/// What an app says it supports when it can show a Task born Overdue under whichever of the
/// Overdue and New task channels the user left on, so that it is sent one message for both.
pub const SUPPORTS_NEW_OR_OVERDUE: &str = "new_or_overdue";

/// The kind of event a notification tells of. Each is one Android notification channel, named by
/// [`Channel::as_str`], so the user can switch each off in the system settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// An agent asked a question: a Task went to Review.
    AgentQuestion,
    /// A Task became Overdue.
    TaskOverdue,
    /// A task was generated: a Habit occurrence, a wait's check task.
    TaskGenerated,
    /// The agent capacity lock was set.
    CapacityLocked,
    /// The agent capacity lock was cleared.
    CapacityCleared,
    /// A Commitment's window ended with no verdict.
    CommitmentDue,
    /// A Task is in progress. The phone's only, silent, and taken down when it stops being.
    TaskProgress,
}

impl Channel {
    /// The channels the desktop notifies on too, in the order the app lists them.
    pub const ON_DESKTOP: [Channel; 6] = [
        Self::AgentQuestion,
        Self::TaskOverdue,
        Self::TaskGenerated,
        Self::CommitmentDue,
        Self::CapacityLocked,
        Self::CapacityCleared,
    ];

    /// The channel's id on the wire and on the phone.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AgentQuestion => "agent_question",
            Self::TaskOverdue => "task_overdue",
            Self::TaskGenerated => "task_generated",
            Self::CapacityLocked => "capacity_locked",
            Self::CapacityCleared => "capacity_cleared",
            Self::CommitmentDue => "commitment_due",
            Self::TaskProgress => "task_progress",
        }
    }
}

/// One notification to send: a fact that became true, and what to say of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct PushEvent {
    /// The fact's key, which is also the notification's tag on the phone.
    pub key: String,
    /// What to record under the key once it is sent: empty, or the lock state.
    pub value: String,
    /// The channel it goes out on.
    pub channel: Channel,
    /// The Task it is about, keyed as the board keys it (`task-12`); what a tap opens.
    pub task: Option<String>,
    /// The Task's title.
    pub title: Option<String>,
    /// What a device that supports buttons is told besides; empty for one that does not.
    #[serde(flatten)]
    pub content: Content,
}

/// What a notification with buttons carries. See `docs/spec/notifications.md`, *The message*.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Content {
    /// The offered buttons, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// The state the buttons were drawn for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    /// Whether an agent's wait is a question or a review.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<WaitShape>,
    /// Whether the review links a pull request.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub merges: bool,
    /// The question's or review's text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Whether that text was cut to fit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// What an agent's wait asks of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitShape {
    /// A question: an answer.
    Question,
    /// A review: a verdict.
    Review,
}

/// What is true of the board now that a notification could tell of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Observed {
    /// The facts that hold: open questions, Overdue Tasks, generated Tasks.
    pub facts: Vec<PushEvent>,
    /// Whether the agent capacity lock is set.
    pub capacity_locked: bool,
}

/// A fact recorded as notified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SentEntry {
    /// The fact's key.
    pub key: String,
    /// What was recorded with it.
    pub value: String,
}

/// What one device needs now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// Facts newly true, or a lock change, that the device was not told of.
    pub send: Vec<PushEvent>,
    /// Recorded facts that no longer hold, to forget, so that holding again is news.
    pub forget: Vec<String>,
}

/// A registered device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct PushDevice {
    /// The device's client name.
    pub client: String,
    /// Its FCM registration token.
    pub fcm_token: String,
}

/// A device and what it is to be sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct DevicePlan {
    /// The device.
    pub device: PushDevice,
    /// What it is to be sent, in order.
    pub events: Vec<PushEvent>,
}

/// A button a notification can carry. Its wire name is what the message lists and a press sends
/// back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Set the Task Done.
    Done,
    /// Begin the Task.
    Start,
    /// Archive this one Habit occurrence.
    Skip,
    /// Set the Task in progress aside as Started.
    Pause,
    /// Record that a Commitment was held to.
    Kept,
    /// Record that a Commitment was not held to.
    Broken,
    /// Be asked about a Commitment again later. Writes nothing on the board.
    AskLater,
    /// Release a review as approved.
    Approve,
    /// Release a review as needing changes, with a note.
    RequestChanges,
    /// Release a question with a typed answer.
    Reply,
    /// Clear the hand locks that hold the capacity lock set.
    Unlock,
}

impl Action {
    /// The action's name on the wire and on the phone.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Start => "start",
            Self::Skip => "skip",
            Self::Pause => "pause",
            Self::Kept => "kept",
            Self::Broken => "broken",
            Self::AskLater => "ask_later",
            Self::Approve => "approve",
            Self::RequestChanges => "request_changes",
            Self::Reply => "reply",
            Self::Unlock => "unlock",
        }
    }
}

/// The buttons a notification is to carry, and the state they were drawn for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Offer {
    /// The offered buttons, in the order they are drawn.
    pub actions: Vec<Action>,
    /// Opaque to the phone, which sends it back with a press: a digest of what the buttons write.
    /// Absent where the board itself cannot be written twice (a wait, a Commitment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
}

/// One press of a button, as the phone sends it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ActRequest {
    /// The notification's tag: the fact's key.
    pub key: String,
    /// The button pressed.
    pub action: Action,
    /// The basis the notification carried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    /// What was typed, for a reply or a request for changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Why the rules refuse a button now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActionRefusal {
    /// The notification never offers this button for what it tells of.
    NotOffered,
    /// The Task is blocked.
    Blocked,
    /// The Task consists of its sub-items: it has no status of its own.
    Compound,
    /// A counted sub-item is not Done.
    OpenSubItems,
    /// The Task is already Done.
    AlreadyDone,
    /// The Task is already begun this way.
    AlreadyBegun,
    /// An agent holds the Task.
    HeldByAgent,
    /// The Agentic Task has no Spec.
    NoSpec,
    /// The item is not a Habit occurrence, so there is nothing to skip.
    NotAnOccurrence,
    /// The Commitment has a verdict.
    Judged,
    /// No hand lock holds the capacity lock set.
    NoHandLock,
    /// A reply or a note was sent empty.
    EmptyText,
    /// The writer refused the write; the outcome's message says why.
    Writer,
}

/// What a press finds instead of what the notification told of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Gone {
    /// Deleted or archived.
    NotThere,
    /// The question or review was released some other way.
    Answered,
    /// The Commitment was judged the other way.
    Judged {
        /// The verdict it has.
        verdict: crate::tasks::model::Verdict,
    },
}

/// Something worth saying about a successful press.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActNote {
    /// A full usage window still holds the capacity lock.
    UsageLimit {
        /// When the window resets, as the agent reported it.
        resets_at: String,
    },
    /// The wait had a staged answer that the press did not send. **Undo** stages it again.
    StagedNotSent {
        /// Its text.
        text: String,
    },
    /// **Ask later** was taken: the Commitment is asked about again.
    Reminder {
        /// When, on the server's clock.
        at: String,
    },
}

/// What **Undo** on a press's result came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum UndoOutcome {
    /// The press was taken back.
    Undone,
    /// It had been already; nothing was written.
    Already,
    /// What it wrote has changed since, or its step is gone; nothing was written.
    Stale,
}

/// What a press did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ActOutcome {
    /// Written.
    Done {
        /// Something worth saying about it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<ActNote>,
        /// The write's undo step, when the press can be taken back.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<String>,
    },
    /// What the button asks for already holds; nothing was written.
    Already {
        /// Something worth saying about it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<ActNote>,
    },
    /// What the notification told of is no longer there to act on; nothing was written.
    Gone {
        /// What it now is.
        now: Gone,
    },
    /// The state differs from what the buttons were drawn for; nothing was written.
    Changed {
        /// The notification's current title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// The buttons it should carry now.
        offer: Offer,
    },
    /// The rules refuse the press now; nothing was written.
    Refused {
        /// Why.
        reason: ActionRefusal,
        /// The writer's own words, for [`ActionRefusal::Writer`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        /// The buttons still offered.
        offer: Offer,
    },
}
