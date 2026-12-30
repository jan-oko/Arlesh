//! When a notification no longer asks anything of the user, so it is taken down. See
//! `docs/spec/notifications.md`, *Withdrawal*.
//!
//! A wait's notification and a Task in progress's go when their fact stops holding, and the record
//! is forgotten. A Task's news (Overdue, newly generated) goes when the Task is begun or closed,
//! which need not end the fact: a Task In Progress may still be Overdue. Its record therefore says
//! how it stands, and [`review`] is its whole life.

use crate::{
    mindmap::model::MindmapLoad,
    nodes::id::NodeId,
    tasks::model::{AgenticStatus, Status, TaskStatus},
};

use super::{
    super::model::{Channel, Content, PushEvent, SETTLED, WITHDRAWN},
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

/// What becomes of the record `value`, whose fact `holds` or not, its Task standing so.
pub fn review(value: &str, holds: bool, standing: Standing) -> Review {
    // Holding again is news: the look sends it, which replaces what may be showing.
    if holds && is_lapsed(value) {
        return Review::Keep;
    }
    if value == SETTLED {
        return match standing {
            _ if !holds => Review::Forget,
            Standing::Open => Review::Mark(TOLD),
            Standing::Begun | Standing::Closed => Review::Keep,
        };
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

/// The message that takes down the notification `key` names, for a kind that is withdrawn. `keep`
/// leaves the record behind, as settled, once the push service has the message.
pub fn withdrawal(key: &str, keep: bool) -> Option<PushEvent> {
    let channel = match FactKey::parse(key)? {
        FactKey::Question(_) => Channel::AgentQuestion,
        FactKey::Task(_, TaskNews::Overdue) => Channel::TaskOverdue,
        FactKey::Task(_, TaskNews::Generated) => Channel::TaskGenerated,
        FactKey::Task(_, TaskNews::Progress) => Channel::TaskProgress,
        FactKey::Commitment(_) | FactKey::Capacity => return None,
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
