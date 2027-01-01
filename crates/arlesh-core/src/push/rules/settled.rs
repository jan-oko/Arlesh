//! When a notification no longer asks anything of the user, so it is taken down. See
//! `docs/spec/notifications.md`, *Withdrawal*.
//!
//! A wait's notification and a Task in progress's go when their fact stops holding, and the record
//! is forgotten; the capacity lock's goes when nothing holds the lock. A Task's news (Overdue,
//! newly generated) goes when the Task is begun or closed, which need not end the fact: a Task In
//! Progress may still be Overdue. A Commitment's question goes with its verdict, which must not be
//! asked for again when the verdict is taken back. The records of these two therefore say how they
//! stand, and [`review`] is their whole life.

use chrono::NaiveDateTime;

use crate::{
    mindmap::model::MindmapLoad,
    nodes::id::NodeId,
    tasks::{
        lifecycle::{Archival, ItemLifecycle},
        model::{AgenticStatus, Commitment, Status, TaskStatus, TimeScope, Verdict},
    },
};

use super::{
    super::model::{Channel, Content, PushEvent, SETTLED, WITHDRAWN},
    commitments,
    key::{FactKey, TaskNews},
    subject,
};

/// The record of a Task's news as told, the Task neither begun nor closed.
pub const TOLD: &str = "";
/// The record of news told of a Task already begun: beginning it did not answer it.
pub const BEGUN: &str = "begun";
/// The record of news whose fact ended with the Task neither begun nor closed: the notification
/// may still be showing, and the fact holding again is news.
pub const LAPSED: &str = "lapsed";
/// [`LAPSED`], the Task still begun as it was when told.
pub const LAPSED_BEGUN: &str = "lapsed_begun";
/// The record of "New task" that was never shown, its Task told as Overdue instead. It counts as
/// told, and is never withdrawn.
pub const COVERED: &str = "covered";
/// The record of a capacity lock the user cleared, whose withdrawal is still to be taken. It
/// counts as told clear.
pub const WITHDRAWING: &str = "withdrawing";

/// How a Task stands to its own news.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Still asking: To Do, Started, On Agent, Review.
    Open,
    /// The user is on it: In Progress or Doing.
    Begun,
    /// Done, archived, skipped or deleted.
    Closed,
}

/// The standing of a Task, from its status and whether it is archived; `None` is a Task the board
/// no longer holds.
pub fn standing(task: Option<(Status, bool)>) -> Standing {
    match task {
        None | Some((_, true)) => Standing::Closed,
        Some((status, false)) => match status {
            Status::Ordinary(TaskStatus::Done) | Status::Agentic(AgenticStatus::Done) => {
                Standing::Closed
            }
            Status::Ordinary(TaskStatus::InProgress) | Status::Agentic(AgenticStatus::Doing) => {
                Standing::Begun
            }
            _ => Standing::Open,
        },
    }
}

/// The standing of the Task `id` on `load`. One that reads In Progress only from its sub-items was
/// not set, so it is still [`Standing::Open`].
pub fn standing_on(load: &MindmapLoad, id: &NodeId) -> Standing {
    let task = load.tasks.iter().find(|task| task.id == *id);
    let read = standing(task.map(|task| {
        let archived = subject::is_archived(&load.lifecycles, "task", &task.id);
        (task.status, archived)
    }));
    let derived = task.is_some_and(|task| task.compound) || load.derived_in_progress.contains(id);
    if derived && read == Standing::Begun {
        return Standing::Open;
    }
    read
}

/// Whether a Commitment's asked-for window has ended, and how it stands to its question: closed
/// once it has a verdict or is archived, skipped or deleted (`None`). One whose window has not
/// ended has, to its record, no question left: it is asked anew when it does.
pub fn commitment_standing(
    commitment: Option<&Commitment>,
    lifecycle: Option<&ItemLifecycle>,
    inherited: Option<&TimeScope>,
    now: NaiveDateTime,
) -> (bool, Standing) {
    let Some(commitment) = commitment else {
        return (false, Standing::Closed);
    };
    let ended = commitments::due_since(commitment, inherited).is_some_and(|since| since <= now);
    let closed = lifecycle.is_some_and(|lifecycle| {
        lifecycle.archival == Archival::Archived
            || lifecycle.verdict.unwrap_or(commitment.verdict) != Verdict::Unresolved
    });
    let standing = if closed {
        Standing::Closed
    } else {
        Standing::Open
    };
    (ended, standing)
}

/// [`commitment_standing`] of the Commitment `id` on `load`.
pub fn commitment_on(load: &MindmapLoad, id: &NodeId, now: NaiveDateTime) -> (bool, Standing) {
    let commitment = load.commitments.iter().find(|one| one.id == *id);
    let lifecycle = load
        .lifecycles
        .iter()
        .find(|one| one.node_type == "commitment" && one.node_id == *id);
    let inherited = load
        .facts
        .get(&format!("commitment-{id}"))
        .and_then(|facts| facts.inherited_time_scope.as_ref());
    commitment_standing(commitment, lifecycle, inherited, now)
}

/// Whether the record under `key` says how it stands, so that [`review`] decides what becomes of
/// it, not whether its fact holds.
pub fn is_reviewed(key: &str) -> bool {
    matches!(FactKey::parse(key), Some(FactKey::Commitment(_))) || is_task_news(key)
}

/// Whether `key` records a Task's news: it became Overdue, or was generated.
pub fn is_task_news(key: &str) -> bool {
    news_of(key).is_some()
}

/// The Task whose news `key` records.
pub fn news_of(key: &str) -> Option<NodeId> {
    match FactKey::parse(key)? {
        FactKey::Task(id, TaskNews::Overdue | TaskNews::Generated) => Some(id),
        _ => None,
    }
}

/// Whether the record `value` no longer counts as told: its fact ended.
pub fn is_lapsed(value: &str) -> bool {
    value == LAPSED || value == LAPSED_BEGUN
}

/// Marks each of `facts` that is news of a Task already begun, so that its record says so.
pub fn mark_begun(facts: &mut [PushEvent], load: &MindmapLoad) {
    for fact in facts {
        let Some(id) = news_of(&fact.key) else {
            continue;
        };
        if standing_on(load, &id) == Standing::Begun {
            fact.value = BEGUN.to_owned();
        }
    }
}

/// What a look does with one record of a Task's news.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    /// Nothing.
    Keep,
    /// Records this value instead.
    Mark(&'static str),
    /// Drops the record; there is nothing to take down.
    Forget,
    /// Takes the notification down, and then keeps the record as settled, or forgets it.
    Withdraw {
        /// Whether the fact still holds, so the record stays.
        keep: bool,
    },
}

/// What becomes of the record `value`, its item standing so. `holds` is whether the reason it was
/// told for is still there: a Task's fact, a Commitment's ended window.
pub fn review(value: &str, holds: bool, standing: Standing) -> Review {
    // Holding again is news: the look sends it, which replaces what may be showing.
    if holds && is_lapsed(value) && standing != Standing::Closed {
        return Review::Keep;
    }
    if value == SETTLED {
        return match standing {
            _ if !holds => Review::Forget,
            Standing::Open => Review::Mark(TOLD),
            Standing::Begun | Standing::Closed => Review::Keep,
        };
    }
    // **Ask later** stands until its time or a verdict.
    if holds && standing == Standing::Open && commitments::is_put_off(value) {
        return Review::Keep;
    }
    match standing {
        Standing::Closed => Review::Withdraw { keep: holds },
        Standing::Begun if value == TOLD || value == LAPSED => Review::Withdraw { keep: holds },
        Standing::Begun if holds || value == LAPSED_BEGUN => Review::Keep,
        Standing::Begun => Review::Mark(LAPSED_BEGUN),
        Standing::Open if !holds && value == LAPSED => Review::Keep,
        Standing::Open if !holds => Review::Mark(LAPSED),
        Standing::Open if value == TOLD => Review::Keep,
        Standing::Open => Review::Mark(TOLD),
    }
}

/// [`review`] of a record of a Task's `news`. Overdue news goes once its Task is no longer
/// Overdue, however that came about; a "New task" never shown stays told until the Task is closed.
pub fn review_task(news: TaskNews, value: &str, holds: bool, standing: Standing) -> Review {
    if value == COVERED {
        return match standing {
            Standing::Closed if !holds => Review::Forget,
            _ => Review::Keep,
        };
    }
    if news == TaskNews::Overdue && !holds && value != SETTLED {
        return Review::Withdraw { keep: false };
    }
    review(value, holds, standing)
}

/// The message that takes down the notification `key` names; `None` for a key nothing has. `keep`
/// leaves the record behind, as settled, once the push service has the message.
pub fn withdrawal(key: &str, keep: bool) -> Option<PushEvent> {
    let channel = match FactKey::parse(key)? {
        FactKey::Question(_) => Channel::AgentQuestion,
        FactKey::Task(_, TaskNews::Overdue) => Channel::TaskOverdue,
        FactKey::Task(_, TaskNews::Generated) => Channel::TaskGenerated,
        FactKey::Task(_, TaskNews::Progress) => Channel::TaskProgress,
        FactKey::Commitment(_) => Channel::CommitmentDue,
        FactKey::Capacity => Channel::CapacityLocked,
    };
    Some(PushEvent {
        key: key.to_owned(),
        value: if keep { SETTLED } else { WITHDRAWN }.to_owned(),
        channel,
        task: None,
        title: None,
        content: Content::default(),
    })
}

#[cfg(test)]
mod tests;
