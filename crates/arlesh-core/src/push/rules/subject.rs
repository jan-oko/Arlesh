//! What a notification's buttons read off a derived board.

use crate::{
    mindmap::model::MindmapLoad,
    nodes::{id::NodeId, origin::Origin},
    tasks::{
        lifecycle::{Archival, ItemLifecycle},
        model::{AgenticBrief, Task},
    },
};

use super::actions::TaskState;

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
