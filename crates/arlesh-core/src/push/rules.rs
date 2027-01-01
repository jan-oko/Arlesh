//! What a phone is told, and when: the pure half of push notifications.
//!
//! [`observe`] reads the facts a notification could tell of off a derived board, and [`plan`]
//! compares them with what a device was already told. The server looks again whenever the board
//! changes and whenever time may have moved it (a part of day begins, a day starts), and each look
//! is these two functions: nothing here reads a clock or a database.

use std::collections::{HashMap, HashSet};

use crate::mindmap::model::MindmapLoad;

use super::model::{
    Channel, Content, Observed, Plan, PushEvent, SentEntry, CAPACITY_KEY, SUPPORTS_KEY,
};

pub mod actions;
pub mod commitments;
pub mod desktop;
pub mod key;
pub mod message;
pub mod news;
pub mod progress;
pub mod settled;
pub mod snooze;
pub mod subject;
pub mod view;

pub use view::BoardView;

/// The record of a capacity lock the device was told is set.
pub const LOCKED: &str = "locked";
const CLEAR: &str = "clear";

/// The facts of `load` a notification could tell of, in key order. `at_capacity` is whether the
/// agent capacity lock is set, which the server reads off its agents and a desktop off the board.
pub fn observe(load: &MindmapLoad, at_capacity: bool) -> Observed {
    BoardView::from_load(load).observed(at_capacity)
}

/// What a device that was told `sent` is to be told now.
pub fn plan(observed: &Observed, sent: &[SentEntry]) -> Plan {
    let told: HashMap<&str, &str> = sent
        .iter()
        .map(|entry| (entry.key.as_str(), entry.value.as_str()))
        .collect();
    let holding: HashSet<&str> = observed
        .facts
        .iter()
        .map(|fact| fact.key.as_str())
        .collect();

    let mut send: Vec<PushEvent> = observed
        .facts
        .iter()
        .filter(|fact| !told.contains_key(fact.key.as_str()))
        .cloned()
        .collect();
    if let Some(change) = lock_change(observed, &told) {
        send.push(change);
    }
    let forget = sent
        .iter()
        .filter(|entry| {
            ![CAPACITY_KEY, SUPPORTS_KEY].contains(&entry.key.as_str())
                && !holding.contains(entry.key.as_str())
        })
        .map(|entry| entry.key.clone())
        .collect();
    Plan { send, forget }
}

/// What a device is taken to have been told once `events` are shown, or are as good as shown.
pub fn told(events: &[PushEvent]) -> Vec<SentEntry> {
    events
        .iter()
        .map(|event| SentEntry {
            key: event.key.clone(),
            value: event.value.clone(),
        })
        .collect()
}

/// The lock's change since the device was told, if it changed. A device never told of the lock
/// counts as told it was clear.
fn lock_change(observed: &Observed, told: &HashMap<&str, &str>) -> Option<PushEvent> {
    let now = if observed.capacity_locked {
        LOCKED
    } else {
        CLEAR
    };
    // Told of no lock, or of one the user has since cleared, counts as told it was clear.
    let before = match told.get(CAPACITY_KEY) {
        Some(&LOCKED) => LOCKED,
        _ => CLEAR,
    };
    (before != now).then(|| PushEvent {
        key: CAPACITY_KEY.to_owned(),
        value: now.to_owned(),
        channel: if observed.capacity_locked {
            Channel::CapacityLocked
        } else {
            Channel::CapacityCleared
        },
        task: None,
        title: None,
        content: Content::default(),
    })
}

/// What a device that starts being notified now is taken to have been told: everything already
/// true, so it hears only of what happens after.
pub fn baseline(observed: &Observed) -> Vec<SentEntry> {
    let mut entries: Vec<SentEntry> = observed
        .facts
        .iter()
        .map(|fact| SentEntry {
            key: fact.key.clone(),
            value: fact.value.clone(),
        })
        .collect();
    entries.push(SentEntry {
        key: CAPACITY_KEY.to_owned(),
        value: if observed.capacity_locked {
            LOCKED
        } else {
            CLEAR
        }
        .to_owned(),
    });
    entries
}

#[cfg(test)]
mod tests;
