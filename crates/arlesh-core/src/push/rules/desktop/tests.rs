//! The desktop follows change events and says what to show.

use super::*;
use crate::board::ChangeOrigin;
use crate::mindmap::{model::MindmapLoad, rules::changes::diff};
use crate::nodes::id::tid;
use crate::nodes::id::tkey;
use crate::push::rules::commitments::tests::{board, commitment, day, live};
use crate::push::rules::tests::{asking, lifecycle, todo};
use crate::tasks::lifecycle::Archival;

const EPOCH: &str = "run-1";

fn at(text: &str) -> NaiveDateTime {
    text.parse().unwrap()
}

fn noon() -> NaiveDateTime {
    at("2026-12-30T12:00:00")
}

fn quiet() -> MindmapLoad {
    MindmapLoad {
        tasks: vec![todo(1), todo(2)],
        lifecycles: vec![
            lifecycle(1, false, Archival::Live),
            lifecycle(2, false, Archival::Live),
        ],
        ..MindmapLoad::default()
    }
}

fn asked(mut load: MindmapLoad) -> MindmapLoad {
    load.facts.insert(tkey("task", 1), asking(7));
    load
}

fn overdue(mut load: MindmapLoad) -> MindmapLoad {
    load.lifecycles[1] = lifecycle(2, true, Archival::Live);
    load
}

fn changes(before: &MindmapLoad, after: &MindmapLoad) -> Value {
    serde_json::from_str(&diff(before, after).unwrap().to_json().unwrap()).unwrap()
}

fn started(board: &MindmapLoad) -> DesktopNotifier {
    let mut notifier = DesktopNotifier::new();
    let shown = notifier
        .load(
            &serde_json::to_value(board).unwrap(),
            EPOCH,
            1,
            &Switches::default(),
            noon(),
        )
        .unwrap();
    assert!(shown.is_empty(), "the first board is already told");
    notifier
}

fn event<'a>(seq: u64, changes: &'a Value) -> Change<'a> {
    Change {
        epoch: EPOCH,
        seq: Some(seq),
        changes: Some(changes),
        reload: false,
        origin: Some(ChangeOrigin::Agent),
        now: noon(),
    }
}

fn by(origin: ChangeOrigin, change: Change<'_>) -> Change<'_> {
    Change {
        origin: Some(origin),
        ..change
    }
}

fn shown(intake: Intake) -> Vec<String> {
    match intake {
        Intake::Show(events) => events.into_iter().map(|event| event.key).collect(),
        Intake::Resync => panic!("expected notifications, got a resync"),
    }
}

#[test]
fn starting_with_a_question_already_open_tells_nothing_and_a_new_one_tells_once() {
    let before = asked(quiet());
    let mut notifier = started(&before);
    let mut after = before.clone();
    after.facts.insert(tkey("task", 2), asking(8));
    let delta = changes(&before, &after);

    let first = notifier.follow(&event(2, &delta), &Switches::default());
    assert_eq!(shown(first), [format!("question:{}", tid(8))]);

    let again = notifier.follow(&event(2, &delta), &Switches::default());
    assert!(shown(again).is_empty(), "a replayed event tells nothing");
}

#[test]
fn a_task_going_overdue_is_told_by_a_tick_that_carries_no_write() {
    let before = quiet();
    let mut notifier = started(&before);
    let delta = changes(&before, &overdue(quiet()));

    let intake = notifier.follow(&event(2, &delta), &Switches::default());

    assert_eq!(shown(intake), [format!("overdue:{}", tid(2))]);
}

#[test]
fn a_switched_off_event_is_not_shown_and_not_owed_when_switched_on_again() {
    let before = quiet();
    let mut notifier = started(&before);
    let off = Switches::with_off([Channel::AgentQuestion]);
    let delta = changes(&before, &asked(quiet()));

    assert!(shown(notifier.follow(&event(2, &delta), &off)).is_empty());

    let nothing = serde_json::json!({});
    let later = notifier.follow(&event(3, &nothing), &Switches::default());
    assert!(shown(later).is_empty());
}

#[test]
fn the_users_own_write_does_not_notify_what_it_made_true() {
    let before = quiet();
    let mut notifier = started(&before);
    let delta = changes(&before, &overdue(quiet()));

    let intake = notifier.follow(
        &by(ChangeOrigin::User, event(2, &delta)),
        &Switches::default(),
    );

    assert!(shown(intake).is_empty());
}

#[test]
fn the_users_own_write_notifies_neither_a_question_nor_the_capacity_lock() {
    let before = quiet();
    let mut notifier = started(&before);
    let switches = Switches::default();
    let asked = changes(&before, &asked(quiet()));
    let locked = serde_json::json!({ "block_reasons": { "set": [[&tkey("task", 1), [{
        "owner_type": "task", "owner_id": tid(1), "reason": "Agents at capacity",
        "position": 0, "derived": "agent_capacity" }]]], "del": [] } });

    let question = notifier.follow(&by(ChangeOrigin::User, event(2, &asked)), &switches);
    let lock = notifier.follow(&by(ChangeOrigin::User, event(3, &locked)), &switches);

    assert!(shown(question).is_empty(), "ctrl+z reopening a question");
    assert!(shown(lock).is_empty(), "locking an account by hand");
}

#[test]
fn what_the_user_did_is_not_owed_to_them_later() {
    let before = quiet();
    let mut notifier = started(&before);
    let switches = Switches::default();
    let asked_by_user = changes(&before, &asked(quiet()));
    notifier.follow(&by(ChangeOrigin::User, event(2, &asked_by_user)), &switches);

    let nothing = serde_json::json!({});
    let later = notifier.follow(&event(3, &nothing), &switches);

    assert!(shown(later).is_empty());
}

#[test]
fn the_same_change_by_an_agent_or_by_time_notifies() {
    let before = quiet();
    let switches = Switches::default();
    let asked = changes(&before, &asked(quiet()));

    for origin in [Some(ChangeOrigin::Agent), Some(ChangeOrigin::Time), None] {
        let mut notifier = started(&before);
        let change = Change {
            origin,
            ..event(2, &asked)
        };
        assert_eq!(
            shown(notifier.follow(&change, &switches)),
            [format!("question:{}", tid(7))],
            "{origin:?}"
        );
    }
}

#[test]
fn a_gap_a_new_run_or_a_reload_asks_for_the_whole_board() {
    let before = quiet();
    let mut notifier = started(&before);
    let delta = changes(&before, &asked(quiet()));
    let switches = Switches::default();

    assert_eq!(
        notifier.follow(&event(5, &delta), &switches),
        Intake::Resync
    );
    let other_run = Change {
        epoch: "run-2",
        ..event(2, &delta)
    };
    assert_eq!(notifier.follow(&other_run, &switches), Intake::Resync);
    let reload = Change {
        reload: true,
        changes: None,
        ..event(2, &delta)
    };
    assert_eq!(notifier.follow(&reload, &switches), Intake::Resync);
}

#[test]
fn before_the_first_board_there_is_nothing_to_follow() {
    let mut notifier = DesktopNotifier::new();
    let delta = serde_json::json!({});
    assert_eq!(
        notifier.follow(&event(2, &delta), &Switches::default()),
        Intake::Resync
    );
}

#[test]
fn a_board_loaded_after_a_gap_tells_what_is_new_on_it() {
    let before = asked(quiet());
    let mut notifier = started(&before);
    let mut now = overdue(before);
    now.facts.insert(tkey("task", 2), asking(9));

    let shown = notifier
        .load(
            &serde_json::to_value(&now).unwrap(),
            EPOCH,
            9,
            &Switches::default(),
            noon(),
        )
        .unwrap();

    let keys: Vec<&str> = shown.iter().map(|event| event.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            format!("overdue:{}", tid(2)),
            format!("question:{}", tid(9))
        ]
    );
}

#[test]
fn the_capacity_lock_is_told_when_set_and_when_cleared() {
    let before = quiet();
    let mut notifier = started(&before);
    let locked = serde_json::json!({ "block_reasons": { "set": [[&tkey("task", 1), [{
        "owner_type": "task", "owner_id": tid(1), "reason": "Agents at capacity",
        "position": 0, "derived": "agent_capacity" }]]], "del": [] } });
    let lifted = serde_json::json!({ "block_reasons": { "set": [], "del": [tkey("task", 1)] } });
    let switches = Switches::default();

    let set = notifier.follow(&event(2, &locked), &switches);
    let cleared = notifier.follow(&event(3, &lifted), &switches);

    assert_eq!(shown(set), ["capacity"]);
    assert_eq!(shown(cleared), ["capacity"]);
}

/// A board with one Commitment whose day is the 29th, so it asks at 06:00 on the 30th.
fn committed() -> MindmapLoad {
    live(commitment(Some(day(29))))
}

fn keys(events: Vec<PushEvent>) -> Vec<String> {
    events.into_iter().map(|event| event.key).collect()
}

fn asked_about() -> String {
    format!("commitment:{}", tid(3))
}

fn started_at(board: &MindmapLoad, when: &str) -> DesktopNotifier {
    let mut notifier = DesktopNotifier::new();
    let shown = notifier
        .load(
            &serde_json::to_value(board).unwrap(),
            EPOCH,
            1,
            &Switches::default(),
            at(when),
        )
        .unwrap();
    assert!(shown.is_empty());
    notifier
}

#[test]
fn a_commitment_is_asked_about_once_when_its_window_ends_with_no_write() {
    let mut notifier = started_at(&committed(), "2026-12-30T01:00:00");
    let switches = Switches::default();

    let early = notifier.tick(&switches, at("2026-12-30T05:59:00"));
    let due = notifier.tick(&switches, at("2026-12-30T06:00:00"));
    let again = notifier.tick(&switches, at("2026-12-30T06:01:00"));

    assert!(early.is_empty());
    assert_eq!(keys(due), [asked_about()]);
    assert!(again.is_empty());
}

#[test]
fn one_already_waiting_when_the_app_starts_is_not_asked_about() {
    let mut notifier = started_at(&committed(), "2026-12-30T12:00:00");

    assert!(notifier
        .tick(&Switches::default(), at("2026-12-30T12:01:00"))
        .is_empty());
}

#[test]
fn a_window_that_ended_beside_the_users_own_write_is_still_asked_about() {
    let mut notifier = started_at(&committed(), "2026-12-30T05:59:00");
    let delta = serde_json::json!({});
    let change = Change {
        now: at("2026-12-30T06:00:00"),
        ..by(ChangeOrigin::User, event(2, &delta))
    };

    let intake = notifier.follow(&change, &Switches::default());

    assert_eq!(shown(intake), [asked_about()]);
}

#[test]
fn a_commitment_switched_off_is_not_shown() {
    let mut notifier = started_at(&committed(), "2026-12-30T01:00:00");
    let off = Switches::with_off([Channel::CommitmentDue]);

    assert!(notifier.tick(&off, at("2026-12-30T06:00:00")).is_empty());
}

#[test]
fn ask_later_asks_again_an_hour_on_unless_it_is_undone() {
    let mut notifier = started_at(&committed(), "2026-12-30T12:00:00");
    let switches = Switches::default();
    let key = asked_about();

    let again_at = notifier.put_off(&key, at("2026-12-30T12:00:00")).unwrap();
    assert_eq!(again_at, at("2026-12-30T13:00:00"));
    assert!(notifier
        .tick(&switches, at("2026-12-30T12:59:00"))
        .is_empty());
    assert_eq!(
        keys(notifier.tick(&switches, at("2026-12-30T13:00:00"))),
        [asked_about()]
    );
    assert!(notifier.put_offs().is_empty(), "told, so nothing is owed");

    notifier.put_off(&key, at("2026-12-30T13:00:00")).unwrap();
    assert_eq!(notifier.cancel_put_off(&key), UndoOutcome::Undone);
    assert_eq!(notifier.cancel_put_off(&key), UndoOutcome::Already);
    assert!(notifier
        .tick(&switches, at("2026-12-30T15:00:00"))
        .is_empty());
}

#[test]
fn a_reminder_owed_survives_a_restart() {
    let mut first = started_at(&committed(), "2026-12-30T12:00:00");
    first
        .put_off(&asked_about(), at("2026-12-30T12:00:00"))
        .unwrap();
    let mut next = DesktopNotifier::with_put_offs(first.put_offs());
    next.load(
        &serde_json::to_value(committed()).unwrap(),
        EPOCH,
        1,
        &Switches::default(),
        at("2026-12-30T12:30:00"),
    )
    .unwrap();

    let due = next.tick(&Switches::default(), at("2026-12-30T13:00:00"));

    assert_eq!(keys(due), [asked_about()]);
}

#[test]
fn ask_later_on_a_commitment_that_is_not_waiting_says_what_it_is() {
    let mut broken = commitment(Some(day(29)));
    broken.verdict = Verdict::Broken;
    let judged = board(broken, Archival::Live, Verdict::Broken);
    let mut notifier = started_at(&judged, "2026-12-30T12:00:00");

    assert_eq!(
        notifier.put_off(&asked_about(), at("2026-12-30T12:00:00")),
        Err(Gone::Judged {
            verdict: Verdict::Broken
        })
    );
    assert_eq!(
        notifier.put_off("commitment:999", at("2026-12-30T12:00:00")),
        Err(Gone::NotThere)
    );
}
