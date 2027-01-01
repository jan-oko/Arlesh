//! A Task generated and Overdue in the same look is one piece of news: only Overdue is told, and
//! the Task counts as told it is new.

use std::collections::HashSet;

use crate::nodes::id::NodeId;

use super::{
    super::model::{PushEvent, SentEntry, WITH_NEW, WITH_NEW_BEGUN},
    key::{FactKey, TaskNews},
    settled,
};

fn task_of(key: &str, wanted: TaskNews) -> Option<NodeId> {
    match FactKey::parse(key)? {
        FactKey::Task(id, news) if news == wanted => Some(id),
        _ => None,
    }
}

/// Drops from `events` the "New task" of each Task that is Overdue among them too, and marks its
/// Overdue event as standing for both ([`WITH_NEW`]).
pub fn fold(events: &mut Vec<PushEvent>) {
    let new: HashSet<NodeId> = events
        .iter()
        .filter_map(|event| task_of(&event.key, TaskNews::Generated))
        .collect();
    let mut both = HashSet::new();
    for event in events.iter_mut() {
        let Some(id) = task_of(&event.key, TaskNews::Overdue).filter(|id| new.contains(id)) else {
            continue;
        };
        let begun = event.value == settled::BEGUN;
        event.value = if begun { WITH_NEW_BEGUN } else { WITH_NEW }.to_owned();
        both.insert(id);
    }
    events.retain(|event| {
        task_of(&event.key, TaskNews::Generated).is_none_or(|id| !both.contains(&id))
    });
}

/// The records to keep of `entries`: one standing for both is the Overdue record, and a "New task"
/// one that was never shown ([`settled::COVERED`]).
pub fn unfold(entries: Vec<SentEntry>) -> Vec<SentEntry> {
    let mut records = Vec::with_capacity(entries.len());
    for entry in entries {
        let value = match entry.value.as_str() {
            WITH_NEW => settled::TOLD,
            WITH_NEW_BEGUN => settled::BEGUN,
            _ => {
                records.push(entry);
                continue;
            }
        };
        if let Some(id) = task_of(&entry.key, TaskNews::Overdue) {
            records.push(SentEntry {
                key: format!("generated:{id}"),
                value: settled::COVERED.to_owned(),
            });
        }
        records.push(SentEntry {
            value: value.to_owned(),
            ..entry
        });
    }
    records
}
