//! What a notification's buttons read off a derived board.

use crate::{
    mindmap::model::MindmapLoad,
    nodes::{id::NodeId, origin::Origin},
    tasks::{
        lifecycle::{Archival, ItemLifecycle},
        model::{AgenticBrief, Expectation, Task},
    },
};

use super::{
    actions::{HandLock, Subject, TaskState},
    key::{FactKey, TaskNews},
};

/// What the buttons of `task`'s notification read of it, on the board `load` it is a row of.
pub fn task_state(load: &MindmapLoad, task: &Task) -> TaskState {
    let facts = load.facts.get(&format!("task-{}", task.id));
    let blocked_by_reason = load
        .block_reasons
        .iter()
        .any(|reason| reason.owner_type == "task" && reason.owner_id == task.id);
    TaskState {
        status: task.status,
        compound: task.compound,
        sub_items: facts.and_then(|facts| facts.sub_items).unwrap_or_default(),
        blocked: blocked_by_reason
            || facts.is_some_and(|facts| !facts.dependency_blocks.is_empty()),
        has_spec: task
            .agentic_brief
            .as_ref()
            .is_some_and(AgenticBrief::has_spec),
        occurrence: matches!(task.origin, Origin::Habit(_)),
    }
}

/// Whether the board reads the `kind` node `id` as archived.
pub fn is_archived(lifecycles: &[ItemLifecycle], kind: &str, id: &NodeId) -> bool {
    lifecycles.iter().any(|lifecycle| {
        lifecycle.node_type == kind
            && lifecycle.node_id == *id
            && lifecycle.archival == Archival::Archived
    })
}

/// The subject of a Task's notification.
pub fn task_subject(news: TaskNews, state: TaskState) -> Subject {
    match news {
        TaskNews::Overdue => Subject::Overdue(state),
        TaskNews::Generated => Subject::Generated(state),
        TaskNews::Progress => Subject::Progress(state),
    }
}

/// The subject of an agent's wait's notification.
pub fn wait_subject(wait: &Expectation) -> Subject {
    match wait.review {
        Some(_) => Subject::Review,
        None => Subject::Question,
    }
}

/// What the notification `key` names is about on `load`, with `locks` the hand locks holding the
/// capacity lock; `None` when the board no longer holds it.
pub fn subject_of(load: &MindmapLoad, key: &FactKey, locks: &[HandLock]) -> Option<Subject> {
    match key {
        FactKey::Question(id) => load
            .expectations
            .iter()
            .find(|wait| wait.id == *id)
            .map(wait_subject),
        FactKey::Task(id, news) => load
            .tasks
            .iter()
            .find(|task| task.id == *id)
            .map(|task| task_subject(*news, task_state(load, task))),
        FactKey::Commitment(id) => load
            .commitments
            .iter()
            .find(|commitment| commitment.id == *id)
            .map(|commitment| Subject::Commitment(commitment.verdict)),
        FactKey::Capacity => Some(Subject::Capacity(locks.to_vec())),
    }
}
