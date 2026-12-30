//! The Tasks in progress a phone mirrors, one notification each, for as long as they are. See
//! `docs/spec/notifications.md`, *Tasks in progress*.

use crate::{
    mindmap::model::MindmapLoad,
    tasks::model::{AgenticStatus, Status, Task, TaskStatus},
};

use super::{
    super::model::{Channel, Content, PushEvent, WITHDRAWN},
    subject,
};

/// How the key of a Task in progress starts.
const KEY_PREFIX: &str = "progress:";

/// Whether `key` records a Task in progress.
pub fn is_progress(key: &str) -> bool {
    key.starts_with(KEY_PREFIX)
}

/// The Tasks of `load` that are being worked on and read Live: In Progress, or an Agentic one
/// Doing. One that reads so only from its sub-items was not set, and is left out.
pub fn in_progress(load: &MindmapLoad) -> Vec<PushEvent> {
    load.tasks
        .iter()
        .filter(|task| worked_on(task) && !task.compound)
        .filter(|task| !load.derived_in_progress.contains(&task.id))
        .filter(|task| !subject::is_archived(&load.lifecycles, "task", &task.id))
        .map(|task| PushEvent {
            key: format!("{KEY_PREFIX}{}", task.id),
            value: String::new(),
            channel: Channel::TaskProgress,
            task: Some(format!("task-{}", task.id)),
            title: Some(task.title.clone()),
            content: Content::default(),
        })
        .collect()
}

fn worked_on(task: &Task) -> bool {
    matches!(
        task.status,
        Status::Ordinary(TaskStatus::InProgress) | Status::Agentic(AgenticStatus::Doing)
    )
}

/// The message that takes down the notification `key` names.
pub fn withdrawal(key: &str) -> PushEvent {
    PushEvent {
        key: key.to_owned(),
        value: WITHDRAWN.to_owned(),
        channel: Channel::TaskProgress,
        task: None,
        title: None,
        content: Content::default(),
    }
}

#[cfg(test)]
mod tests;
