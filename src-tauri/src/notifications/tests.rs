use super::*;
use crate::backend::revision::BoardRevision;
use arlesh_core::nodes::id::{tid, tkey};
use arlesh_core::{scopes::key::ScopeKey, tasks::model::TimeScope};

use std::sync::atomic::AtomicUsize;

#[derive(Default)]
struct Recorder {
    shown: Mutex<Vec<Notice>>,
    calls: AtomicUsize,
    withdrawn: Mutex<Vec<String>>,
}

impl Deliver for Recorder {
    fn withdraw(&self, key: &str) {
        lock(&self.withdrawn).push(key.to_owned());
    }

    fn show(&self, notice: &Notice) {
        self.calls.fetch_add(1, Ordering::Relaxed);
        lock(&self.shown).push(notice.clone());
    }
}

fn app_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "arlesh-notifications-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn board(tasks: &str, facts: &str) -> CurrentBoard {
    let load = format!(r#"{{"tasks":{tasks},"lifecycles":[],"facts":{facts}}}"#);
    CurrentBoard {
        load: serde_json::value::RawValue::from_string(load).unwrap(),
        revision: Some(BoardRevision {
            epoch: "run".into(),
            revision: 1,
        }),
        seq: Some(1),
        now: None,
        hash: None,
    }
}

fn task_json(id: i64, title: &str) -> String {
    serde_json::json!({
        "id": tid(id), "title": title, "parent_type": "project", "parent_id": tid(1),
        "status": { "kind": "agentic", "status": "on_agent" },
        "asynchronous": false, "compound": false, "archival": "live",
        "tag_ids": [], "position": id, "is_private": false
    })
    .to_string()
}

fn question_event(seq: u64, task: i64) -> BoardChange {
    question_event_by(seq, task, "agent")
}

fn question_event_by(seq: u64, task: i64, origin: &str) -> BoardChange {
    questions_event(seq, task, &[99], origin)
}

/// The event of a Task whose open questions are now `waits`, in position order.
fn questions_event(seq: u64, task: i64, waits: &[i64], origin: &str) -> BoardChange {
    let key = tkey("task", task);
    let first = tid(waits[0]);
    let all: Vec<String> = waits.iter().map(|wait| tid(*wait).to_string()).collect();
    let all = serde_json::to_string(&all).unwrap();
    let changes = format!(
        r#"{{"facts":{{"set":[["{key}",{{"open_question":"{first}","open_questions":{all}}}]],"del":[]}}}}"#
    );
    BoardChange::parse(&format!(
        r#"{{"epoch":"run","seq":{seq},"revision":{seq},"origin":"{origin}","changes":{changes}}}"#
    ))
    .unwrap()
}

fn service(name: &str) -> (Notifications, Arc<Recorder>) {
    let recorder = Arc::new(Recorder::default());
    let service = Notifications::new(&app_dir(name), recorder.clone());
    service.load(&board(&format!("[{}]", task_json(1, "Fix it")), "{}"));
    (service, recorder)
}

#[test]
fn an_agents_question_shows_one_notification_with_the_phones_words() {
    let (service, recorder) = service("question");

    assert_eq!(service.on_change(&question_event(2, 1)), Followed::Done);

    let shown = lock(&recorder.shown);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].text, "An agent is waiting for your answer: Fix it");
    assert_eq!(shown[0].task.as_deref(), Some(tkey("task", 1).as_str()));
}

#[test]
fn a_second_question_on_a_task_already_asking_shows_its_own_notification() {
    let (service, recorder) = service("second");
    service.on_change(&question_event(2, 1));

    service.on_change(&questions_event(3, 1, &[99, 100], "agent"));

    let shown = lock(&recorder.shown);
    let waits: Vec<_> = shown.iter().map(|notice| notice.wait.clone()).collect();
    assert_eq!(
        waits,
        [Some(tid(99).to_string()), Some(tid(100).to_string())]
    );
}

#[test]
fn the_same_event_arriving_twice_shows_once() {
    let (service, recorder) = service("twice");

    service.on_change(&question_event(2, 1));
    service.on_change(&question_event(2, 1));

    assert_eq!(recorder.calls.load(Ordering::Relaxed), 1);
}

#[test]
fn a_switch_turned_off_is_kept_across_a_restart_and_silences_its_event() {
    let dir = app_dir("switch");
    let recorder = Arc::new(Recorder::default());
    let first = Notifications::new(&dir, recorder.clone());
    first.set_enabled(Channel::AgentQuestion, false).unwrap();

    let restarted = Notifications::new(&dir, recorder.clone());
    restarted.load(&board(&format!("[{}]", task_json(1, "Fix it")), "{}"));
    restarted.on_change(&question_event(2, 1));

    assert_eq!(recorder.calls.load(Ordering::Relaxed), 0);
    let question = restarted
        .switches()
        .into_iter()
        .find(|switch| switch.channel == Channel::AgentQuestion)
        .unwrap();
    assert!(!question.enabled);
    assert!(restarted.switches().iter().filter(|s| s.enabled).count() == 5);
}

#[test]
fn a_board_already_asking_at_startup_tells_nothing() {
    let recorder = Arc::new(Recorder::default());
    let service = Notifications::new(&app_dir("startup"), recorder.clone());

    service.load(&board(
        &format!("[{}]", task_json(1, "Fix it")),
        &format!(
            r#"{{"{}":{{"open_question":"{wait}","open_questions":["{wait}"]}}}}"#,
            tkey("task", 1),
            wait = tid(5)
        ),
    ));

    assert_eq!(recorder.calls.load(Ordering::Relaxed), 0);
}

#[test]
fn an_event_before_any_board_asks_for_one() {
    let recorder = Arc::new(Recorder::default());
    let service = Notifications::new(&app_dir("early"), recorder);

    assert_eq!(
        service.on_change(&question_event(2, 1)),
        Followed::NeedsBoard
    );
}

#[test]
fn the_capacity_lock_has_words_without_a_task() {
    let event = PushEvent {
        key: "capacity".into(),
        value: "locked".into(),
        channel: Channel::CapacityLocked,
        task: None,
        title: None,
        content: Default::default(),
    };
    assert_eq!(notice_for(&event).text, "Agent capacity lock set");
}

fn notice(channel: Channel, task: Option<&str>) -> Notice {
    Notice {
        channel,
        title: "Arlesh".into(),
        text: String::new(),
        task: task.map(str::to_owned),
        wait: Some("w-1".to_owned()),
        event: PushEvent {
            key: "question:w-1".into(),
            value: String::new(),
            channel,
            task: task.map(str::to_owned),
            title: None,
            content: Default::default(),
        },
    }
}

#[test]
fn a_clicked_question_opens_the_review_list_at_its_task() {
    let question = notice(Channel::AgentQuestion, Some("task-12"));
    assert_eq!(
        question.review_target(),
        Some(ReviewTarget {
            task: "task-12",
            wait: Some("w-1")
        })
    );
}

#[test]
fn a_question_naming_no_task_has_nothing_to_open() {
    assert_eq!(notice(Channel::AgentQuestion, None).review_target(), None);
}

#[test]
fn the_other_notices_open_nothing_on_a_click() {
    for channel in [
        Channel::TaskOverdue,
        Channel::TaskGenerated,
        Channel::CapacityLocked,
        Channel::CapacityCleared,
    ] {
        assert_eq!(notice(channel, Some("task-12")).review_target(), None);
    }
}

#[test]
fn a_question_notice_knows_its_wait_from_the_fact_key() {
    let event = PushEvent {
        key: "question:0190-aaaa".into(),
        value: String::new(),
        channel: Channel::AgentQuestion,
        task: Some("task-12".into()),
        title: Some("Ship?".into()),
        content: Default::default(),
    };
    assert_eq!(notice_for(&event).wait.as_deref(), Some("0190-aaaa"));
}

#[test]
fn only_a_question_notice_carries_a_wait() {
    let event = PushEvent {
        key: "overdue:12".into(),
        value: String::new(),
        channel: Channel::TaskOverdue,
        task: Some("task-12".into()),
        title: Some("Ship".into()),
        content: Default::default(),
    };
    assert_eq!(notice_for(&event).wait, None);
}

#[test]
fn a_question_the_user_reopened_themselves_shows_nothing() {
    let (service, recorder) = service("own");

    assert_eq!(
        service.on_change(&question_event_by(2, 1, "user")),
        Followed::Done
    );

    assert_eq!(recorder.calls.load(Ordering::Relaxed), 0);
}

#[test]
fn an_event_from_a_host_that_names_no_origin_still_notifies() {
    let (service, recorder) = service("anonymous");
    let changes = question_event(2, 1).changes.unwrap();
    let event = BoardChange::parse(&format!(
        r#"{{"epoch":"run","seq":2,"revision":2,"changes":{}}}"#,
        changes.get()
    ))
    .unwrap();

    service.on_change(&event);

    assert_eq!(recorder.calls.load(Ordering::Relaxed), 1);
}

/// A deliverer that blocks on a runtime of its own, as `notify-rust` does on Linux: showing from
/// a thread that drives async tasks panics. A notice titled `fail` panics wherever it is shown.
struct Blocking(std::sync::mpsc::Sender<String>);

impl Deliver for Blocking {
    fn show(&self, notice: &Notice) {
        assert_ne!(notice.text, "fail", "this notice cannot be shown");
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {});
        let _ = self.0.send(notice.text.clone());
    }
}

fn own_thread() -> (OwnThread, std::sync::mpsc::Receiver<String>) {
    let (sender, shown) = std::sync::mpsc::channel();
    (OwnThread::spawn(Blocking(sender)).unwrap(), shown)
}

fn next(shown: &std::sync::mpsc::Receiver<String>) -> String {
    shown
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("a notice was shown")
}

fn said(text: &str) -> Notice {
    Notice {
        text: text.to_owned(),
        ..notice(Channel::AgentQuestion, None)
    }
}

#[tokio::test]
async fn a_notice_raised_on_the_async_runtime_is_shown_without_a_panic() {
    let (deliver, shown) = own_thread();
    let service = Notifications::new(&app_dir("async"), Arc::new(deliver));
    service.load(&board(&format!("[{}]", task_json(1, "Fix it")), "{}"));

    service.on_change(&question_event(2, 1));

    assert_eq!(next(&shown), "An agent is waiting for your answer: Fix it");
}

#[tokio::test]
async fn notices_keep_their_order_and_one_that_cannot_be_shown_stops_none() {
    let (deliver, shown) = own_thread();

    for text in ["first", "fail", "second", "third"] {
        deliver.show(&said(text));
    }

    assert_eq!(
        [next(&shown), next(&shown), next(&shown)],
        ["first", "second", "third"]
    );
}

#[test]
fn how_long_a_result_stays_is_three_seconds_until_said_and_kept_within_bounds() {
    let dir = app_dir("stays");
    let service = Notifications::new(&dir, Arc::new(Recorder::default()));
    assert_eq!(service.result_seconds(), 3);

    service.set_result_seconds(90).unwrap();

    let restarted = Notifications::new(&dir, Arc::new(Recorder::default()));
    assert_eq!(restarted.result_seconds(), 30);
    restarted.set_result_seconds(0).unwrap();
    assert_eq!(restarted.result_seconds(), 1);
}

#[test]
fn a_reminder_put_off_is_written_down_and_undone_again() {
    let dir = app_dir("reminder");
    let _ = std::fs::remove_file(dir.join(SETTINGS_FILE));
    std::fs::write(
        dir.join(SETTINGS_FILE),
        r#"{"commitments_seen_until":"2025-12-31T00:00:00"}"#,
    )
    .unwrap();
    let recorder = Arc::new(Recorder::default());
    let service = Notifications::new(&dir, recorder.clone());
    let commitment = serde_json::json!({
        "id": tid(3), "title": "Sleep", "parent_type": "project", "parent_id": tid(1),
        "verdict": "unresolved", "time_scope": null, "tag_ids": [], "position": 1,
        "is_private": false
    });
    // A window long over, inherited from above.
    let window = serde_json::to_value(TimeScope::single(ScopeKey::Day {
        date: chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
    }))
    .unwrap();
    let load = serde_json::json!({
        "commitments": [commitment],
        "lifecycles": [{
            "node_type": "commitment", "node_id": tid(3), "timing": "lapsed",
            "resolution": null, "overdue": false, "verdict": "unresolved",
            "archival": "live", "archival_conflict": false, "plan_timing": null
        }],
        "facts": { tkey("commitment", 3): { "inherited_time_scope": window } },
    });
    let commitments = CurrentBoard {
        load: serde_json::value::RawValue::from_string(load.to_string()).unwrap(),
        ..board("[]", "{}")
    };
    service.load(&commitments);
    service.catch_up(&commitments);
    let key = format!("commitment:{}", tid(3));

    service.put_off(&key).unwrap();

    let written = || std::fs::read_to_string(dir.join(SETTINGS_FILE)).unwrap();
    assert!(written().contains("later:"), "{}", written());
    assert_eq!(service.cancel_put_off(&key), UndoOutcome::Undone);
    assert!(!written().contains("later:"), "{}", written());
    // The window ended while the app was closed, so it was asked about at the start, and that is
    // written down for the next one.
    assert_eq!(recorder.shown.lock().unwrap().len(), 1);
    assert!(written().contains(&key), "{}", written());
}

#[test]
fn the_snooze_time_is_an_hour_until_the_device_says_and_is_kept_within_its_bounds() {
    let dir = app_dir("snooze");
    let _ = std::fs::remove_file(dir.join(SETTINGS_FILE));
    let service = Notifications::new(&dir, Arc::new(Recorder::default()));
    assert_eq!(service.snooze_minutes(), 60);

    service.set_snooze_minutes(1).unwrap();
    assert_eq!(service.snooze_minutes(), 5);
    service.set_snooze_minutes(90).unwrap();

    let restarted = Notifications::new(&dir, Arc::new(Recorder::default()));
    assert_eq!(restarted.snooze_minutes(), 90);
}
