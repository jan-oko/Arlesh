//! When a Commitment asks, and asks again.

use super::*;
use crate::scopes::key::ScopeKey;
use crate::{
    mindmap::model::NodeFacts,
    nodes::{id::tid, origin::Origin},
    tasks::{
        lifecycle::{ItemLifecycle, Timing},
        model::{CommitmentArchival, TimeScope},
    },
};

pub(in crate::push::rules) fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(2026, 12, day)
        .and_then(|date| date.and_hms_opt(hour, minute, 0))
        .unwrap_or_default()
}

pub(in crate::push::rules) fn day(day: u32) -> TimeScope {
    TimeScope::single(ScopeKey::Day {
        date: at(day, 0, 0).date(),
    })
}

pub(in crate::push::rules) fn commitment(time_scope: Option<TimeScope>) -> Commitment {
    Commitment {
        id: tid(3).into(),
        title: "Sleep by midnight".into(),
        parent_type: "project".into(),
        parent_id: tid(1).into(),
        verdict: Verdict::Unresolved,
        time_scope,
        verdict_window: None,
        tag_ids: Vec::new(),
        position: 1,
        is_private: false,
        archival: CommitmentArchival::Live,
        origin: Origin::Manual,
    }
}

pub(in crate::push::rules) fn board(
    commitment: Commitment,
    archival: Archival,
    verdict: Verdict,
) -> MindmapLoad {
    MindmapLoad {
        lifecycles: vec![ItemLifecycle {
            node_type: "commitment".into(),
            node_id: commitment.id.clone(),
            timing: Timing::Lapsed,
            resolution: None,
            overdue: false,
            verdict: Some(verdict),
            archival,
            archival_conflict: false,
            plan_timing: None,
        }],
        commitments: vec![commitment],
        ..MindmapLoad::default()
    }
}

pub(in crate::push::rules) fn live(commitment: Commitment) -> MindmapLoad {
    board(commitment, Archival::Live, Verdict::Unresolved)
}

#[test]
fn a_window_asks_as_it_ends_and_one_ending_in_the_night_in_the_morning() {
    assert_eq!(ask_at(at(30, 14, 0)), at(30, 14, 0));
    assert_eq!(ask_at(at(30, 6, 0)), at(30, 6, 0));
    assert_eq!(ask_at(at(30, 5, 59)), at(30, 6, 0));
    assert_eq!(ask_at(at(30, 2, 0)), at(30, 6, 0));
    assert_eq!(ask_at(at(30, 0, 0)), at(30, 6, 0));
    assert_eq!(ask_at(at(29, 23, 59)), at(29, 23, 59));
}

#[test]
fn a_days_commitment_asks_at_six_the_next_morning() {
    let load = live(commitment(Some(day(29))));

    assert!(waiting(&load, at(30, 5, 59)).is_empty());
    let asked = waiting(&load, at(30, 6, 0));

    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].since, at(30, 6, 0));
    assert_eq!(asked[0].event.key, format!("commitment:{}", tid(3)));
    assert_eq!(asked[0].event.task, Some(format!("commitment-{}", tid(3))));
}

#[test]
fn one_without_a_window_of_its_own_takes_the_one_above_and_one_with_none_never_asks() {
    let mut load = live(commitment(None));
    assert!(waiting(&load, at(31, 12, 0)).is_empty());

    load.facts.insert(
        format!("commitment-{}", tid(3)),
        NodeFacts {
            inherited_time_scope: Some(day(29)),
            ..NodeFacts::default()
        },
    );

    assert_eq!(waiting(&load, at(31, 12, 0)).len(), 1);
}

#[test]
fn a_judged_or_archived_one_is_not_asked_about() {
    let judged = board(commitment(Some(day(29))), Archival::Live, Verdict::Kept);
    let archived = board(
        commitment(Some(day(29))),
        Archival::Archived,
        Verdict::Unresolved,
    );

    assert!(waiting(&judged, at(31, 12, 0)).is_empty());
    assert!(waiting(&archived, at(31, 12, 0)).is_empty());
}

#[test]
fn a_fact_put_off_counts_as_told_until_its_time() {
    let again = asks_again(at(30, 22, 5), None);
    let sent = vec![SentEntry {
        key: "commitment:3".into(),
        value: put_off(again),
    }];

    assert_eq!(again, at(30, 23, 5));
    assert_eq!(still_told(&sent, at(30, 23, 4)), sent);
    assert!(still_told(&sent, at(30, 23, 5)).is_empty());
}

#[test]
fn only_what_came_due_since_the_last_look_was_made_by_time() {
    let asked = waiting(&live(commitment(Some(day(29)))), at(30, 9, 0));
    let event = asked[0].event.clone();
    let reminded = vec![SentEntry {
        key: event.key.clone(),
        value: put_off(at(30, 8, 30)),
    }];

    assert!(made_by_time(&event, &asked, &[], at(30, 5, 59)));
    assert!(!made_by_time(&event, &asked, &[], at(30, 6, 0)));
    assert!(made_by_time(&event, &asked, &reminded, at(30, 8, 0)));
}
