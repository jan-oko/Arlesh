//! The Tasks in progress a phone mirrors, one notification each, for as long as they are. See
//! `docs/spec/notifications.md`, *Tasks in progress*.

use std::collections::{HashMap, HashSet};

use crate::{
    mindmap::model::MindmapLoad,
    nodes::id::NodeId,
    tasks::model::{AgenticStatus, Status, Task, TaskStatus},
};

use super::{
    super::model::{Channel, Content, PushEvent, SentEntry, UNHEARD, WITHDRAWN},
    actions::{self, Subject},
    subject,
};

/// How the key of a Task in progress starts.
const KEY_PREFIX: &str = "progress:";

/// Whether `key` records a Task in progress.
pub fn is_progress(key: &str) -> bool {
    key.starts_with(KEY_PREFIX)
}

/// The Tasks of `load` that are being worked on and read Live: In Progress, or an Agentic one
/// Doing. Left out: one that reads so only from its sub-items, which was not set; one with a
/// sub-task being worked on, which has the notification; and one with no button to press.
pub fn in_progress(load: &MindmapLoad) -> Vec<PushEvent> {
    let live: Vec<&Task> = load
        .tasks
        .iter()
        .filter(|task| worked_on(task))
        .filter(|task| !subject::is_archived(&load.lifecycles, "task", &task.id))
        .collect();
    let above = above(load, &live);
    live.into_iter()
        .filter(|task| !task.compound && !above.contains(&task.id))
        .filter(|task| !load.derived_in_progress.contains(&task.id))
        .filter(|task| {
            let subject = Subject::Progress(subject::task_state(load, task));
            !actions::offer(&subject).actions.is_empty()
        })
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

/// Every Task that has one of `working` somewhere beneath it.
fn above(load: &MindmapLoad, working: &[&Task]) -> HashSet<NodeId> {
    let tasks: HashMap<&NodeId, &Task> = load.tasks.iter().map(|task| (&task.id, task)).collect();
    let mut above = HashSet::new();
    for task in working {
        let mut current: &Task = task;
        while current.parent_type == "task" && above.insert(current.parent_id.clone()) {
            match tasks.get(&current.parent_id) {
                Some(parent) => current = parent,
                None => break,
            }
        }
    }
    above
}

fn worked_on(task: &Task) -> bool {
    matches!(
        task.status,
        Status::Ordinary(TaskStatus::InProgress) | Status::Agentic(AgenticStatus::Doing)
    )
}

/// The records to forget for a phone that lost its notifications, so the next look sends them
/// again: of the Tasks `working` now, those in `sent` that are not in `kept`, the ones it still
/// shows or the user swiped away. A record left [`UNHEARD`] stays, as does one of a Task no longer
/// in progress, which the look withdraws.
pub fn lost(sent: &[SentEntry], working: &[PushEvent], kept: &[String]) -> Vec<String> {
    let working: HashSet<&str> = working.iter().map(|event| event.key.as_str()).collect();
    let kept: HashSet<&str> = kept.iter().map(String::as_str).collect();
    sent.iter()
        .filter(|entry| entry.value != UNHEARD)
        .map(|entry| &entry.key)
        .filter(|key| working.contains(key.as_str()) && !kept.contains(key.as_str()))
        .cloned()
        .collect()
}

/// The records of `sent` marked [`UNHEARD`]: those of Tasks in progress.
pub fn unheard(sent: &[SentEntry]) -> Vec<SentEntry> {
    sent.iter()
        .filter(|entry| is_progress(&entry.key))
        .map(|entry| SentEntry {
            key: entry.key.clone(),
            value: UNHEARD.to_owned(),
        })
        .collect()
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
