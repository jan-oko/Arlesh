//! What a notification's tag names.

use crate::nodes::id::NodeId;

use super::super::model::CAPACITY_KEY;

/// The fact a notification tells of, as its key and tag name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactKey {
    /// An agent's open question or review, by its wait.
    Question(NodeId),
    /// A Task's news.
    Task(NodeId, TaskNews),
    /// A Commitment waiting for its verdict.
    Commitment(NodeId),
    /// The capacity lock.
    Capacity,
}

/// Which of the two things a Task's notification told of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskNews {
    /// It became Overdue.
    Overdue,
    /// It was generated.
    Generated,
    /// It is in progress.
    Progress,
}

impl FactKey {
    /// The fact `key` names, or `None` for a key no notification has.
    pub fn parse(key: &str) -> Option<Self> {
        if key == CAPACITY_KEY {
            return Some(Self::Capacity);
        }
        let (kind, id) = key.split_once(':')?;
        let id: NodeId = id.parse().ok()?;
        match kind {
            "question" => Some(Self::Question(id)),
            "overdue" => Some(Self::Task(id, TaskNews::Overdue)),
            "generated" => Some(Self::Task(id, TaskNews::Generated)),
            "progress" => Some(Self::Task(id, TaskNews::Progress)),
            "commitment" => Some(Self::Commitment(id)),
            _ => None,
        }
    }
}
