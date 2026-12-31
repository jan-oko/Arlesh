//! Which buttons a notification offers, and why the rules refuse one now.
//!
//! [`refusal`] is the one rule: [`offer`] is every button of the notification's kind that it does
//! not refuse, so what is offered when the message is sent and what is accepted when a button is
//! pressed cannot drift apart. See `docs/spec/notifications.md`, *Buttons*.

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use crate::agents::model::{AgentStanding, AgentsOverview};
use crate::tasks::{
    model::{AgenticStatus, Status, TaskStatus, Verdict},
    rules::gestures::{self, StatusBlock, SubItems},
};

use super::super::model::{Action, ActionRefusal, Offer};

/// How many hex digits of a basis digest are sent: enough to tell two states apart, and short.
const BASIS_DIGITS: usize = 16;

/// What the buttons of a Task's notification read of it.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskState {
    /// The status the board serves.
    pub status: Status,
    /// Whether it consists of its sub-items.
    pub compound: bool,
    /// What its sub-items say about a status.
    pub sub_items: SubItems,
    /// Whether it has any block reason, written or derived.
    pub blocked: bool,
    /// Whether its agentic brief has a Spec.
    pub has_spec: bool,
    /// Whether it is a Habit occurrence.
    pub occurrence: bool,
}

/// A hand lock that holds the capacity lock set.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandLock {
    /// A lock on one agent, by its id.
    Agent(String),
    /// A lock on every agent of an account, by its label.
    Account(String),
}

/// The hand locks holding the capacity lock set, read off the agents listing: what a host that has
/// the listing and no database offers **Unlock** by. The same locks, spelled the same, as the
/// press reads off the database.
pub fn hand_locks_of(overview: &AgentsOverview) -> Vec<HandLock> {
    let holding = overview.agents.iter().filter(|summary| {
        summary.agent.parent_id.is_none()
            && summary.agent.claim.is_some()
            && summary.standing == AgentStanding::Active
    });
    let mut agents = Vec::new();
    let mut accounts = BTreeSet::new();
    for summary in holding {
        if summary.agent.locked {
            agents.push(HandLock::Agent(format!("{:?}", summary.agent.id)));
        }
        let account_locked = overview
            .accounts
            .iter()
            .any(|account| account.label == summary.agent.account && account.locked);
        if account_locked {
            accounts.insert(summary.agent.account.clone());
        }
    }
    agents.extend(accounts.into_iter().map(HandLock::Account));
    agents
}

/// What a notification tells of, as far as its buttons care.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// A Task that became Overdue.
    Overdue(TaskState),
    /// A generated Task: a Habit occurrence, or a wait's check.
    Generated(TaskState),
    /// A Task in progress.
    Progress(TaskState),
    /// A Commitment waiting for its verdict.
    Commitment(Verdict),
    /// An agent's open review.
    Review,
    /// An agent's open question.
    Question,
    /// The capacity lock, with the hand locks holding it.
    Capacity(Vec<HandLock>),
}

impl Subject {
    /// The buttons this kind of notification can have, in order.
    fn candidates(&self) -> &'static [Action] {
        match self {
            Self::Overdue(_) => &[Action::Done, Action::Start],
            Self::Generated(_) => &[Action::Done, Action::Start, Action::Skip],
            Self::Progress(_) => &[Action::Done, Action::Pause],
            Self::Commitment(_) => &[Action::Kept, Action::Broken, Action::AskLater],
            Self::Review => &[Action::Approve, Action::RequestChanges],
            Self::Question => &[Action::Reply],
            Self::Capacity(_) => &[Action::Unlock],
        }
    }

    fn task(&self) -> Option<&TaskState> {
        match self {
            Self::Overdue(task) | Self::Generated(task) | Self::Progress(task) => Some(task),
            _ => None,
        }
    }
}

/// The status **Start** writes on a Task reading `current`, or why it writes none.
pub fn started(current: Status) -> Result<Status, ActionRefusal> {
    match current {
        Status::Ordinary(TaskStatus::Todo | TaskStatus::Started) => {
            Ok(Status::Ordinary(TaskStatus::InProgress))
        }
        Status::Ordinary(TaskStatus::InProgress) => Err(ActionRefusal::AlreadyBegun),
        Status::Agentic(AgenticStatus::Todo) => Ok(Status::Agentic(AgenticStatus::Doing)),
        Status::Agentic(AgenticStatus::Doing) => Err(ActionRefusal::AlreadyBegun),
        Status::Agentic(AgenticStatus::OnAgent | AgenticStatus::Review) => {
            Err(ActionRefusal::HeldByAgent)
        }
        Status::Ordinary(TaskStatus::Done) | Status::Agentic(AgenticStatus::Done) => {
            Err(ActionRefusal::AlreadyDone)
        }
    }
}

/// The status **Done** writes, in the model `current` is held in.
pub fn finished(current: Status) -> Status {
    match current {
        Status::Ordinary(_) => Status::Ordinary(TaskStatus::Done),
        Status::Agentic(_) => Status::Agentic(AgenticStatus::Done),
    }
}

/// The status **Pause** writes on a Task reading `current`, or why it writes none. An Agentic
/// Task has no Started: pausing one would hand it back to the agent, which no button does.
pub fn paused(current: Status) -> Result<Status, ActionRefusal> {
    match current {
        Status::Ordinary(TaskStatus::InProgress) => Ok(Status::Ordinary(TaskStatus::Started)),
        Status::Ordinary(TaskStatus::Started) => Err(ActionRefusal::AlreadyBegun),
        Status::Ordinary(TaskStatus::Done) => Err(ActionRefusal::AlreadyDone),
        Status::Ordinary(TaskStatus::Todo) | Status::Agentic(_) => Err(ActionRefusal::NotOffered),
    }
}

/// Why `action` is refused on `subject`, or `None` when it is offered.
pub fn refusal(subject: &Subject, action: Action) -> Option<ActionRefusal> {
    if !subject.candidates().contains(&action) {
        return Some(ActionRefusal::NotOffered);
    }
    match (subject, action) {
        (_, Action::Done) => done_refusal(subject.task()?),
        (_, Action::Start) => start_refusal(subject.task()?),
        (_, Action::Pause) => pause_refusal(subject.task()?),
        (_, Action::Skip) => subject
            .task()
            .filter(|task| !task.occurrence)
            .map(|_| ActionRefusal::NotAnOccurrence),
        (Subject::Commitment(verdict), _) => {
            (*verdict != Verdict::Unresolved).then_some(ActionRefusal::Judged)
        }
        (Subject::Capacity(locks), _) => locks.is_empty().then_some(ActionRefusal::NoHandLock),
        _ => None,
    }
}

/// The buttons of `subject`'s notification now, and their basis.
pub fn offer(subject: &Subject) -> Offer {
    Offer {
        actions: subject
            .candidates()
            .iter()
            .copied()
            .filter(|action| refusal(subject, *action).is_none())
            .collect(),
        basis: basis(subject),
    }
}

/// A digest of what `subject`'s buttons write: a Task's status, or the hand locks.
pub fn basis(subject: &Subject) -> Option<String> {
    let parts: Vec<String> = match subject {
        Subject::Overdue(task) | Subject::Generated(task) | Subject::Progress(task) => {
            vec![format!("{:?}", task.status)]
        }
        Subject::Capacity(locks) => {
            let mut locks = locks.clone();
            locks.sort();
            locks.iter().map(|lock| format!("{lock:?}")).collect()
        }
        Subject::Commitment(_) | Subject::Review | Subject::Question => return None,
    };
    let digest = Sha256::digest(parts.join("\n").as_bytes());
    let mut hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    hex.truncate(BASIS_DIGITS);
    Some(hex)
}

fn refused_by_block(block: StatusBlock) -> ActionRefusal {
    match block {
        StatusBlock::Compound => ActionRefusal::Compound,
        StatusBlock::OpenSubItems => ActionRefusal::OpenSubItems,
        // Begun is the highest a floor reaches, so neither button lands below one.
        StatusBlock::BelowSubItems => ActionRefusal::OpenSubItems,
    }
}

fn done_refusal(task: &TaskState) -> Option<ActionRefusal> {
    if task.status.is_done() {
        return Some(ActionRefusal::AlreadyDone);
    }
    if let Some(block) =
        gestures::status_block(finished(task.status), task.compound, task.sub_items)
    {
        return Some(refused_by_block(block));
    }
    task.blocked.then_some(ActionRefusal::Blocked)
}

fn start_refusal(task: &TaskState) -> Option<ActionRefusal> {
    if task.compound {
        return Some(ActionRefusal::Compound);
    }
    let next = match started(task.status) {
        Ok(next) => next,
        Err(refusal) => return Some(refusal),
    };
    if let Some(block) = gestures::status_block(next, task.compound, task.sub_items) {
        return Some(refused_by_block(block));
    }
    if task.blocked {
        return Some(ActionRefusal::Blocked);
    }
    (next.is_agentic() && !task.has_spec).then_some(ActionRefusal::NoSpec)
}

fn pause_refusal(task: &TaskState) -> Option<ActionRefusal> {
    let next = match paused(task.status) {
        Ok(next) => next,
        Err(refusal) => return Some(refusal),
    };
    if let Some(block) = gestures::status_block(next, task.compound, task.sub_items) {
        return Some(refused_by_block(block));
    }
    task.blocked.then_some(ActionRefusal::Blocked)
}

#[cfg(test)]
mod tests;
