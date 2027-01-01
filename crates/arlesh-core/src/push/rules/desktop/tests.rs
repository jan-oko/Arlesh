//! The desktop follows change events and says what to show.

use super::*;
use crate::board::ChangeOrigin;
use crate::mindmap::{model::MindmapLoad, rules::changes::diff};
use crate::nodes::id::tid;
use crate::nodes::id::tkey;
use crate::push::rules::commitments::tests::{board, commitment, day, live};
use crate::push::rules::tests::{asking, check, lifecycle, todo};
use crate::tasks::lifecycle::Archival;
use crate::tasks::model::{Status, TaskStatus};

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
        .catch_up(
            &serde_json::to_value(board).unwrap(),
            &Switches::default(),
            noon(),
        )
        .unwrap();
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
        .catch_up(
            &serde_json::to_value(board).unwrap(),
            &Switches::default(),
            at(when),
        )
        .unwrap();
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

    let again_at = notifier
        .put_off(&key, at("2026-12-30T12:00:00"), None)
        .unwrap();
    assert_eq!(again_at, at("2026-12-30T13:00:00"));
    assert!(notifier
        .tick(&switches, at("2026-12-30T12:59:00"))
        .is_empty());
    assert_eq!(
        keys(notifier.tick(&switches, at("2026-12-30T13:00:00"))),
        [asked_about()]
    );
    assert!(
        notifier.memory().reminders.is_empty(),
        "told, so nothing is owed"
    );

    notifier
        .put_off(&key, at("2026-12-30T13:00:00"), None)
        .unwrap();
    assert_eq!(notifier.cancel_put_off(&key), UndoOutcome::Undone);
    assert_eq!(notifier.cancel_put_off(&key), UndoOutcome::Already);
    assert!(notifier
        .tick(&switches, at("2026-12-30T15:00:00"))
        .is_empty());
}

#[test]
fn ask_later_on_a_commitment_that_is_not_waiting_says_what_it_is() {
    let mut broken = commitment(Some(day(29)));
    broken.verdict = Verdict::Broken;
    let judged = board(broken, Archival::Live, Verdict::Broken);
    let mut notifier = started_at(&judged, "2026-12-30T12:00:00");

    assert_eq!(
        notifier.put_off(&asked_about(), at("2026-12-30T12:00:00"), None),
        Err(Gone::Judged {
            verdict: Verdict::Broken
        })
    );
    assert_eq!(
        notifier.put_off("commitment:999", at("2026-12-30T12:00:00"), None),
        Err(Gone::NotThere)
    );
}

/// A new run remembering `memory`, started at `when` on `board`, and what it asks.
fn restarted(memory: Memory, board: &MindmapLoad, when: &str) -> (DesktopNotifier, Vec<String>) {
    let mut notifier = DesktopNotifier::resuming(memory);
    let json = serde_json::to_value(board).unwrap();
    let switches = Switches::default();
    let first = notifier.load(&json, EPOCH, 1, &switches, at(when)).unwrap();
    assert!(first.is_empty(), "nothing before catching up");
    let asked = keys(notifier.catch_up(&json, &switches, at(when)).unwrap());
    (notifier, asked)
}

/// What a run that was last looking at `when`, with nothing waiting, kept.
fn closed_at(when: &str) -> Memory {
    Memory {
        commitments_seen_until: Some(at(when)),
        ..Memory::default()
    }
}

#[test]
fn a_window_that_ended_while_the_app_was_closed_is_asked_about_at_the_start() {
    let (_, asked) = restarted(
        closed_at("2026-12-29T23:00:00"),
        &committed(),
        "2026-12-30T12:00:00",
    );

    assert_eq!(asked, [asked_about()]);
}

#[test]
fn a_new_device_and_an_older_window_raise_nothing() {
    let (_, new_device) = restarted(Memory::default(), &committed(), "2026-12-30T12:00:00");
    let (_, older) = restarted(
        closed_at("2026-12-30T07:00:00"),
        &committed(),
        "2026-12-30T12:00:00",
    );

    assert!(new_device.is_empty());
    assert!(older.is_empty());
}

#[test]
fn one_that_ended_in_the_night_waits_for_the_morning_after_a_start_at_night() {
    let (mut notifier, asked) = restarted(
        closed_at("2026-12-29T23:00:00"),
        &committed(),
        "2026-12-30T03:00:00",
    );
    assert!(asked.is_empty());

    let morning = notifier.tick(&Switches::default(), at("2026-12-30T06:00:00"));

    assert_eq!(keys(morning), [asked_about()]);
}

#[test]
fn one_asked_about_and_still_waiting_is_asked_once_at_each_start() {
    let mut first = started_at(&committed(), "2026-12-30T05:00:00");
    first.tick(&Switches::default(), at("2026-12-30T06:00:00"));

    let (mut second, asked) = restarted(first.memory(), &committed(), "2026-12-31T09:00:00");
    assert_eq!(asked, [asked_about()]);
    assert!(second
        .tick(&Switches::default(), at("2026-12-31T09:01:00"))
        .is_empty());
    let (_, again) = restarted(second.memory(), &committed(), "2027-01-02T09:00:00");

    assert_eq!(again, [asked_about()]);
}

#[test]
fn what_is_kept_changes_only_when_what_waits_does() {
    let mut notifier = started_at(&committed(), "2026-12-30T05:00:00");
    let switches = Switches::default();
    let quiet = notifier.memory();

    notifier.tick(&switches, at("2026-12-30T05:30:00"));
    assert_eq!(notifier.memory(), quiet);
    notifier.tick(&switches, at("2026-12-30T06:00:00"));
    let asked = notifier.memory();
    notifier.tick(&switches, at("2026-12-30T07:00:00"));

    assert_eq!(asked.asked, [asked_about()]);
    assert_eq!(
        asked.commitments_seen_until,
        Some(at("2026-12-30T06:00:00"))
    );
    assert_eq!(notifier.memory(), asked);
}

#[test]
fn an_ask_later_that_came_due_while_closed_is_asked_at_the_start_and_one_to_come_waits() {
    let mut first = started_at(&committed(), "2026-12-30T12:00:00");
    first
        .put_off(&asked_about(), at("2026-12-30T12:00:00"), None)
        .unwrap();

    let (mut early, not_yet) = restarted(first.memory(), &committed(), "2026-12-30T12:30:00");
    let later = early.tick(&Switches::default(), at("2026-12-30T13:00:00"));
    let (_, due) = restarted(first.memory(), &committed(), "2026-12-30T15:00:00");

    assert!(not_yet.is_empty());
    assert_eq!(keys(later), [asked_about()]);
    assert_eq!(due, [asked_about()]);
}

#[test]
fn one_judged_on_the_server_is_not_asked_about_though_the_cached_board_still_waits() {
    let mut judged = commitment(Some(day(29)));
    judged.verdict = Verdict::Kept;
    let server = board(judged, Archival::Live, Verdict::Kept);
    let mut notifier = DesktopNotifier::resuming(closed_at("2026-12-29T23:00:00"));
    let switches = Switches::default();
    let when = at("2026-12-30T12:00:00");
    let cached = serde_json::to_value(committed()).unwrap();
    notifier.load(&cached, EPOCH, 1, &switches, when).unwrap();
    assert!(
        notifier.tick(&switches, when).is_empty(),
        "nothing is asked off a board not caught up"
    );

    let asked = notifier
        .catch_up(&serde_json::to_value(server).unwrap(), &switches, when)
        .unwrap();

    assert!(asked.is_empty());
    assert!(notifier.tick(&switches, when).is_empty());
}

/// A board with a Commitment for each of `days`, numbered from 1 in that order.
fn several(days: &[u32]) -> MindmapLoad {
    let mut load = MindmapLoad::default();
    for (number, date) in (1..).zip(days) {
        let mut one = commitment(Some(day(*date)));
        one.id = tid(number).into();
        let mut lived = live(one.clone());
        load.commitments.push(one);
        load.lifecycles.append(&mut lived.lifecycles);
    }
    load
}

#[test]
fn many_missed_are_asked_about_latest_first_and_the_rest_counted() {
    let seen = || closed_at("2026-12-01T00:00:00");
    let when = "2026-12-30T12:00:00";

    let (_, four) = restarted(seen(), &several(&[10, 11, 12, 13]), when);
    let (notifier, six) = restarted(seen(), &several(&[10, 11, 12, 13, 14, 15]), when);

    assert_eq!(four.len(), 4);
    let key = |number| format!("commitment:{}", tid(number));
    assert_eq!(
        six,
        [key(6), key(5), key(4), commitments::MISSED_KEY.to_owned()]
    );
    assert_eq!(notifier.memory().asked.len(), 6);
}

#[test]
fn ask_later_waits_the_devices_snooze_time() {
    let mut notifier = started_at(&committed(), "2026-12-30T12:00:00");

    let again_at = notifier.put_off(&asked_about(), at("2026-12-30T12:00:00"), Some(5));

    assert_eq!(again_at, Ok(at("2026-12-30T12:05:00")));
}

#[test]
fn a_wait_that_closes_is_named_once_whoever_closed_it() {
    let before = quiet();
    let open = asked(quiet());
    let mut notifier = started(&before);
    let switches = Switches::default();
    let raised = changes(&before, &open);
    notifier.follow(&event(2, &raised), &switches);
    assert!(notifier.take_withdrawn().is_empty());

    let closed = changes(&open, &before);
    notifier.follow(&by(ChangeOrigin::User, event(3, &closed)), &switches);

    assert_eq!(notifier.take_withdrawn(), [format!("question:{}", tid(7))]);
    assert!(notifier.take_withdrawn().is_empty());
}

/// The quiet board with Task 2 generated and Overdue, at `status`.
fn overdue_at(status: TaskStatus) -> MindmapLoad {
    let mut load = overdue(quiet());
    load.tasks[1].status = Status::Ordinary(status);
    load
}

fn news_of_task_two() -> [String; 2] {
    [
        format!("overdue:{}", tid(2)),
        format!("generated:{}", tid(2)),
    ]
}

#[test]
fn a_task_set_in_progress_or_done_or_deleted_takes_its_news_down_and_is_not_told_again() {
    let mut deleted = overdue_at(TaskStatus::Todo);
    deleted.tasks.pop();
    deleted.lifecycles.pop();
    let moved = [
        overdue_at(TaskStatus::InProgress),
        overdue_at(TaskStatus::Done),
        deleted,
    ];
    for after in moved {
        let before = overdue_at(TaskStatus::Todo);
        let mut notifier = started(&before);
        let switches = Switches::default();

        let forth = changes(&before, &after);
        notifier.follow(&event(2, &forth), &switches);
        assert_eq!(notifier.take_withdrawn(), news_of_task_two());

        let back = changes(&after, &before);
        let intake = notifier.follow(&event(3, &back), &switches);
        assert!(shown(intake).is_empty(), "undoing announces nothing");
        assert!(notifier.take_withdrawn().is_empty());
    }
}

#[test]
fn starting_a_task_leaves_its_news_up() {
    let before = overdue_at(TaskStatus::Todo);
    let mut notifier = started(&before);
    let started_task = changes(&before, &overdue_at(TaskStatus::Started));

    notifier.follow(&event(2, &started_task), &Switches::default());

    assert!(notifier.take_withdrawn().is_empty());
}

#[test]
fn a_task_in_progress_only_from_its_sub_items_keeps_its_news_up() {
    let before = overdue_at(TaskStatus::Todo);
    let mut compound = overdue_at(TaskStatus::InProgress);
    compound.tasks[1].compound = true;
    let mut notifier = started(&before);

    notifier.follow(
        &event(2, &changes(&before, &compound)),
        &Switches::default(),
    );

    assert!(notifier.take_withdrawn().is_empty());
}

/// The quiet board with Task 1 blocked by the capacity lock.
fn locked_board() -> MindmapLoad {
    let mut load = quiet();
    load.block_reasons = vec![serde_json::from_value(serde_json::json!({
        "owner_type": "task", "owner_id": tid(1), "reason": "Agents at capacity",
        "position": 0, "derived": "agent_capacity" }))
    .unwrap()];
    load
}

fn judged_board(verdict: Verdict) -> MindmapLoad {
    board(commitment(Some(day(29))), Archival::Live, verdict)
}

/// A notifier that has asked about the Commitment as its window ended.
fn asking_about_it() -> DesktopNotifier {
    let mut notifier = started_at(&committed(), "2026-12-30T01:00:00");
    let due = notifier.tick(&Switches::default(), at("2026-12-30T06:00:00"));
    assert_eq!(keys(due), [asked_about()]);
    notifier
}

#[test]
fn a_verdict_given_elsewhere_takes_the_question_down_once_and_clearing_it_asks_nothing() {
    for after in [
        judged_board(Verdict::Kept),
        board(
            commitment(Some(day(29))),
            Archival::Archived,
            Verdict::Unresolved,
        ),
        MindmapLoad::default(),
    ] {
        let mut notifier = asking_about_it();
        let switches = Switches::default();
        let forth = changes(&committed(), &after);

        notifier.follow(&by(ChangeOrigin::User, event(2, &forth)), &switches);

        assert_eq!(notifier.take_withdrawn(), [asked_about()]);
        assert!(notifier.tick(&switches, noon()).is_empty());
        assert!(notifier.take_withdrawn().is_empty());
        let back = changes(&after, &committed());
        let intake = notifier.follow(&event(3, &back), &switches);
        // A deleted one brought back by an agent is news; a verdict taken back is not.
        if !after.commitments.is_empty() {
            assert!(shown(intake).is_empty());
        }
    }
}

#[test]
fn a_put_off_commitment_that_gets_a_verdict_does_not_come_back() {
    let mut notifier = asking_about_it();
    let switches = Switches::default();
    notifier
        .put_off(&asked_about(), at("2026-12-30T06:00:00"), Some(60))
        .unwrap();
    notifier.tick(&switches, at("2026-12-30T06:01:00"));

    let forth = changes(&committed(), &judged_board(Verdict::Broken));
    notifier.follow(&event(2, &forth), &switches);

    assert!(notifier.tick(&switches, noon()).is_empty());
    assert!(notifier.memory().reminders.is_empty());
}

#[test]
fn a_put_off_commitment_still_waiting_is_asked_again() {
    let mut notifier = asking_about_it();
    let switches = Switches::default();
    notifier
        .put_off(&asked_about(), at("2026-12-30T06:00:00"), Some(60))
        .unwrap();

    assert!(notifier
        .tick(&switches, at("2026-12-30T06:30:00"))
        .is_empty());
    let due = notifier.tick(&switches, at("2026-12-30T07:01:00"));

    assert_eq!(keys(due), [asked_about()]);
}

#[test]
fn the_count_of_missed_commitments_goes_when_none_it_counted_still_waits() {
    let missed = several(&[21, 22, 23, 24, 25]);
    let mut notifier = DesktopNotifier::resuming(closed_at("2026-12-01T00:00:00"));
    let switches = Switches::default();
    let json = serde_json::to_value(&missed).unwrap();
    notifier.load(&json, EPOCH, 1, &switches, noon()).unwrap();
    let asked = notifier.catch_up(&json, &switches, noon()).unwrap();
    assert!(keys(asked).contains(&commitments::MISSED_KEY.to_owned()));

    let mut judged = missed.clone();
    for lifecycle in &mut judged.lifecycles {
        lifecycle.verdict = Some(Verdict::Kept);
    }
    notifier.follow(&event(2, &changes(&missed, &judged)), &switches);

    assert!(notifier
        .take_withdrawn()
        .contains(&commitments::MISSED_KEY.to_owned()));
}

#[test]
fn the_lock_goes_when_the_user_unlocks_or_its_end_is_not_to_be_shown() {
    let free = quiet();
    let locked = locked_board();
    for (origin, switches) in [
        (ChangeOrigin::User, Switches::default()),
        (
            ChangeOrigin::Time,
            Switches::with_off([Channel::CapacityCleared]),
        ),
    ] {
        let mut notifier = started(&free);
        notifier.follow(&event(2, &changes(&free, &locked)), &switches);
        assert!(notifier.take_withdrawn().is_empty());

        let forth = changes(&locked, &free);
        let intake = notifier.follow(&by(origin, event(3, &forth)), &switches);

        assert!(shown(intake).is_empty());
        assert_eq!(
            notifier.take_withdrawn(),
            [crate::push::model::CAPACITY_KEY]
        );
    }
}

#[test]
fn a_lock_that_ends_by_itself_is_replaced_by_the_news_of_it() {
    let free = quiet();
    let locked = locked_board();
    let mut notifier = started(&free);
    let switches = Switches::default();
    notifier.follow(&event(2, &changes(&free, &locked)), &switches);

    let forth = changes(&locked, &free);
    let intake = notifier.follow(&by(ChangeOrigin::Time, event(3, &forth)), &switches);

    assert_eq!(shown(intake), [crate::push::model::CAPACITY_KEY]);
    assert!(notifier.take_withdrawn().is_empty());
}

/// The quiet board with Task 2 generated.
fn generated() -> MindmapLoad {
    let mut load = quiet();
    load.tasks[1] = check(2);
    load
}

fn generated_overdue() -> MindmapLoad {
    overdue(generated())
}

/// A notifier that has seen a board with no Task 2, and the change that brings it in.
fn born(after: &MindmapLoad) -> (DesktopNotifier, Value) {
    let mut before = quiet();
    before.tasks.pop();
    before.lifecycles.pop();
    (started(&before), changes(&before, after))
}

#[test]
fn a_task_born_overdue_is_told_as_overdue_only_and_never_as_new() {
    let (mut notifier, delta) = born(&generated_overdue());
    let switches = Switches::default();

    let first = notifier.follow(&event(2, &delta), &switches);
    assert_eq!(shown(first), [format!("overdue:{}", tid(2))]);

    let moved = changes(&generated_overdue(), &generated());
    let second = notifier.follow(&event(3, &moved), &switches);
    assert!(shown(second).is_empty(), "no late New task");
    assert_eq!(notifier.take_withdrawn(), [format!("overdue:{}", tid(2))]);

    let again = changes(&generated(), &generated_overdue());
    let third = notifier.follow(&event(4, &again), &switches);
    assert_eq!(shown(third), [format!("overdue:{}", tid(2))]);
}

#[test]
fn with_overdue_switched_off_a_task_born_overdue_is_told_as_new() {
    let (mut notifier, delta) = born(&generated_overdue());
    let off = Switches::with_off([Channel::TaskOverdue]);

    let intake = notifier.follow(&event(2, &delta), &off);

    assert_eq!(shown(intake), [format!("generated:{}", tid(2))]);
}

#[test]
fn a_new_task_not_overdue_is_told_and_overdue_later_is_told_too() {
    let (mut notifier, delta) = born(&generated());
    let switches = Switches::default();

    let first = notifier.follow(&event(2, &delta), &switches);
    assert_eq!(shown(first), [format!("generated:{}", tid(2))]);

    let late = changes(&generated(), &generated_overdue());
    let second = notifier.follow(&event(3, &late), &switches);
    assert_eq!(shown(second), [format!("overdue:{}", tid(2))]);

    let back = changes(&generated_overdue(), &generated());
    notifier.follow(&event(4, &back), &switches);
    assert_eq!(notifier.take_withdrawn(), [format!("overdue:{}", tid(2))]);
}

#[test]
fn a_plan_alone_takes_no_overdue_news_down() {
    let before = overdue(quiet());
    let mut notifier = started(&before);
    let mut planned = before.clone();
    planned.tasks[1].title = "renamed".into();

    notifier.follow(&event(2, &changes(&before, &planned)), &Switches::default());

    assert!(notifier.take_withdrawn().is_empty());
}
