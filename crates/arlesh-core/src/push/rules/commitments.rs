//! When a Commitment asks for its verdict, and when it asks again. See
//! `docs/spec/notifications.md`, *Commitments*.

use chrono::{NaiveDateTime, NaiveTime, TimeDelta};

use crate::{
    mindmap::model::MindmapLoad,
    tasks::{
        lifecycle::Archival,
        model::{Commitment, Verdict},
    },
};

use super::{
    super::model::{Channel, Content, PushEvent, SentEntry},
    snooze,
};

/// The hour a window that ends in the night waits for: one ending from midnight up to it asks
/// then.
const MORNING_HOUR: u32 = 6;

/// How a record of the fact reads while it waits to be asked about again.
const LATER: &str = "later:";

const INSTANT: &str = "%Y-%m-%dT%H:%M:%S";

/// A Commitment that is waiting for its verdict: what to tell of it, and since when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The notification.
    pub event: PushEvent,
    /// When it came due to be asked about.
    pub since: NaiveDateTime,
}

/// When a Commitment whose window ends at `window_end` asks: as it ends, or at six in the morning
/// for one that ends in the night.
pub fn ask_at(window_end: NaiveDateTime) -> NaiveDateTime {
    match NaiveTime::from_hms_opt(MORNING_HOUR, 0, 0) {
        Some(morning) if window_end.time() < morning => window_end.date().and_time(morning),
        _ => window_end,
    }
}

/// The Commitments of `load` that ask for a verdict at `now`: Unresolved, reading Live, and past
/// the moment their window makes them ask. One with no window never does.
pub fn waiting(load: &MindmapLoad, now: NaiveDateTime) -> Vec<Waiting> {
    load.commitments
        .iter()
        .filter(|commitment| asks(load, commitment))
        .filter_map(|commitment| {
            let inherited = load
                .facts
                .get(&format!("commitment-{}", commitment.id))
                .and_then(|facts| facts.inherited_time_scope.as_ref());
            let window = commitment.time_scope.as_ref().or(inherited)?;
            let since = ask_at(window.window().1);
            (since <= now).then(|| Waiting {
                event: event(commitment),
                since,
            })
        })
        .collect()
}

/// Whether `commitment` could still be asked about: it has no verdict and reads Live.
fn asks(load: &MindmapLoad, commitment: &Commitment) -> bool {
    load.lifecycles
        .iter()
        .find(|lifecycle| lifecycle.node_type == "commitment" && lifecycle.node_id == commitment.id)
        .is_some_and(|lifecycle| {
            lifecycle.archival == Archival::Live
                && lifecycle.verdict.unwrap_or(commitment.verdict) == Verdict::Unresolved
        })
}

fn event(commitment: &Commitment) -> PushEvent {
    PushEvent {
        key: format!("commitment:{}", commitment.id),
        value: String::new(),
        channel: Channel::CommitmentDue,
        task: Some(format!("commitment-{}", commitment.id)),
        title: Some(commitment.title.clone()),
        content: Content::default(),
    }
}

/// When a press of **Ask later** at `now` asks again, on a device whose snooze time is `minutes`.
pub fn asks_again(now: NaiveDateTime, minutes: Option<i64>) -> NaiveDateTime {
    now + TimeDelta::minutes(snooze::minutes(minutes))
}

/// The record of a fact put off until `at`.
pub fn put_off(at: NaiveDateTime) -> String {
    format!("{LATER}{}", at.format(INSTANT))
}

/// Whether the record `value` is one **Ask later** put off.
pub fn is_put_off(value: &str) -> bool {
    again_at(value).is_some()
}

/// When the record `value` asks again, if it is one that was put off.
fn again_at(value: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(value.strip_prefix(LATER)?, INSTANT).ok()
}

/// What of `sent` still counts as told at `now`: all but the facts whose time to be asked about
/// again has come.
pub fn still_told(sent: &[SentEntry], now: NaiveDateTime) -> Vec<SentEntry> {
    sent.iter()
        .filter(|entry| again_at(&entry.value).is_none_or(|at| at > now))
        .cloned()
        .collect()
}

/// Whether it was time that made `event` owed after `looked_at`, and not whatever was written
/// since: its Commitment came due after that, or its reminder did.
pub fn made_by_time(
    event: &PushEvent,
    waiting: &[Waiting],
    sent: &[SentEntry],
    looked_at: NaiveDateTime,
) -> bool {
    let came_due = waiting
        .iter()
        .any(|one| one.event.key == event.key && one.since > looked_at);
    let reminded = sent
        .iter()
        .filter(|entry| entry.key == event.key)
        .filter_map(|entry| again_at(&entry.value))
        .any(|at| at > looked_at);
    event.channel == Channel::CommitmentDue && (came_due || reminded)
}

#[cfg(test)]
mod tests;
