//! The stuck warning through whole writes: one that never finishes, one that spins on the SQLite
//! worker, one the server never answers, and the ordinary ones that show nothing.

use std::{
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

use arlesh_core::{
    nodes::{
        gestures::{steps::StepEntry, GestureName},
        id::NodeId,
    },
    replication::replica,
    tasks::{model::Task, rules::gestures::StatusStep},
};

use super::{
    queue,
    rig::ServerRig,
    stuck::StuckReport,
    sync::Timings,
    tests::{fast, first_project, session, task, Rig},
};
use crate::{gestures::GesturesPort, node_gestures::NodeGesturesPort, tasks::TasksPort};

/// Long enough that a write is never stuck by being slow on a loaded machine.
const LIMIT: Duration = Duration::from_millis(600);

async fn rig() -> (Rig, Task, NodeId) {
    rig_stuck_after(LIMIT).await
}

async fn rig_stuck_after(stuck_after: Duration) -> (Rig, Task, NodeId) {
    let timings = Timings {
        stuck_after,
        settle_wait: Duration::from_secs(60),
        ahead_limit: Duration::from_secs(60),
        ..fast()
    };
    let rig = Rig::over(
        ServerRig::start().await,
        |_| Vec::new(),
        None,
        false,
        timings,
    )
    .await;
    session(&rig.server).await;
    rig.converge().await;
    let project = NodeId::from(first_project(&rig).await);
    let made = rig
        .replica
        .create_task(task("Book the venue", "project", project.clone()))
        .await
        .expect("a task");
    rig.converge().await;
    (rig, made, project)
}

fn last(rig: &Rig) -> StuckReport {
    rig.stucks
        .lock()
        .expect("lock")
        .last()
        .cloned()
        .unwrap_or_default()
}

fn names(report: &StuckReport) -> Vec<&str> {
    report.changes.iter().map(|c| c.name.as_str()).collect()
}

async fn until(what: &str, mut ready: impl FnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(60), async {
        while !ready() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what}"));
}

/// Asks for a task without waiting for the answer.
fn create(rig: &Rig, title: &str, project: &NodeId) {
    let replica = Arc::clone(&rig.replica);
    let request = task(title, "project", project.clone());
    tokio::spawn(async move { replica.create_task(request).await });
}

fn step(rig: &Rig, id: &NodeId) {
    let replica = Arc::clone(&rig.replica);
    let id = id.clone();
    tokio::spawn(async move {
        replica
            .step_task_status(id, StatusStep::Advance, None)
            .await
    });
}

#[tokio::test]
async fn a_write_that_never_finishes_brings_up_the_warning_with_what_waits() {
    let (rig, made, project) = rig().await;

    create(&rig, "!stuck", &project);
    step(&rig, &made.id);

    until("warned", || last(&rig).changes.len() == 2).await;
    let report = last(&rig);
    assert_eq!(names(&report), ["create_task", "step_task_status"]);
    assert_eq!(report.changes[0].title.as_deref(), Some("!stuck"));
    assert_eq!(report.changes[1].node, Some(made.id.to_string()));
    assert!(report.changes[0].stuck_secs.is_some());
    assert!(report.changes.iter().all(|change| !change.maybe_saved));
    assert_eq!(rig.replica.stuck().changes.len(), 2, "a window opened now");
    assert_eq!(rig.replica.stuck_loss(), Some((2, 0)));
}

#[tokio::test]
async fn saving_the_board_on_the_way_out_does_not_wait_for_a_stuck_write() {
    let (rig, _, project) = rig().await;
    create(&rig, "!stuck", &project);
    until("warned", || !last(&rig).changes.is_empty()).await;

    let asked = Instant::now();
    rig.replica.save_board().await;

    assert!(asked.elapsed() < Duration::from_secs(20));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_spinning_on_the_sqlite_worker_is_noticed_and_clears_when_it_ends() {
    let (rig, _, _) = rig().await;
    let factory = rig.local().await.factory().clone();
    let spin: queue::LocalFn = Arc::new(move |_| {
        let factory = factory.clone();
        Box::pin(async move {
            replica::execute_for_tests(
                &factory,
                "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < \
                 2000000) SELECT count(*) FROM n",
            )
            .await
            .expect("the statement runs");
            Ok(queue::Ran::of((), |()| {}))
        })
    });
    rig.replica
        .enqueue(
            "update_task",
            queue::Op {
                name: "update_task",
                local: Some(spin),
                remote: Arc::new(|_| {
                    Box::pin(async {
                        Ok((Box::new(|| {}) as queue::Deliver, queue::material(&())))
                    })
                }),
                fail: None,
                args: serde_json::json!(["node"]),
                submitted: std::time::Instant::now(),
                undo: None,
                redo: false,
                entry: Default::default(),
            },
        )
        .expect("queued");

    until("warned", || !last(&rig).changes.is_empty()).await;
    assert_eq!(names(&last(&rig)), ["update_task"]);

    until("cleared", || last(&rig).changes.is_empty()).await;
    until("saved", || last(&rig).saved == Some(1)).await;
}

#[tokio::test]
async fn a_change_the_server_never_answers_may_already_be_saved() {
    let (rig, made, project) = rig().await;
    rig.gate.hold();

    step(&rig, &made.id);
    until("warned", || !last(&rig).changes.is_empty()).await;
    create(&rig, "Behind", &project);
    until("both", || last(&rig).changes.len() == 2).await;

    let report = last(&rig);
    assert!(report.changes[0].maybe_saved);
    assert!(!report.changes[1].maybe_saved);
    assert_eq!(rig.replica.stuck_loss(), Some((1, 1)));

    rig.gate.release();
    until("saved", || last(&rig).saved == Some(2)).await;
    assert!(last(&rig).changes.is_empty());
}

#[tokio::test]
async fn a_stuck_change_the_connection_loses_is_not_called_saved() {
    let (rig, made, _) = rig().await;
    rig.gate.unreachable.store(true, Ordering::SeqCst);
    rig.gate.hold();
    // A loaded machine may have been slow enough to warn while the rig was set up.
    let before = rig.stucks.lock().expect("lock").len();
    step(&rig, &made.id);
    until("warned", || !last(&rig).changes.is_empty()).await;

    rig.gate.release();

    until("cleared", || last(&rig).changes.is_empty()).await;
    tokio::time::sleep(LIMIT).await;
    assert!(rig
        .stucks
        .lock()
        .expect("lock")
        .iter()
        .skip(before)
        .all(|report| report.saved.is_none()));
}

#[tokio::test]
async fn a_paste_is_listed_as_one_and_cleared_when_saved() {
    let (rig, made, _) = rig().await;
    let project = first_project(&rig).await;
    for op in ["duplicate", "move"] {
        let target = if op == "move" { "parent" } else { "parent_id" };
        let mut step = serde_json::json!({
            "op": op, "kind": "task", "id": made.id,
            "parent_kind": "project", "position": 0,
        });
        step[target] = serde_json::json!(project);
        let steps: Vec<StepEntry> = vec![serde_json::from_value(step).expect("a step")];
        let before = rig.stucks.lock().expect("lock").len();
        rig.gate.hold();
        let replica = Arc::clone(&rig.replica);
        tokio::spawn(async move { replica.run_gesture(GestureName::Paste, steps).await });

        until("warned", || !last(&rig).changes.is_empty()).await;
        assert_eq!(names(&last(&rig)), ["paste"]);
        assert_eq!(last(&rig).changes[0].count, 1);

        rig.gate.release();
        until("saved", || {
            let told = rig.stucks.lock().expect("lock");
            told.iter()
                .skip(before)
                .any(|report| report.saved == Some(1))
        })
        .await;
        assert!(last(&rig).changes.is_empty());
        rig.converge().await;
    }
}

#[tokio::test]
async fn ordinary_writes_show_nothing() {
    // Far past anything a write takes here, however loaded the machine: when a warning comes is
    // the ledger's own tests' to say.
    let (rig, made, project) = rig_stuck_after(Duration::from_secs(30)).await;

    for _ in 0..3 {
        step(&rig, &made.id);
        create(&rig, "Quick", &project);
    }
    rig.converge().await;

    assert!(rig.stucks.lock().expect("lock").is_empty());
    assert_eq!(rig.replica.stuck_loss(), None);
}
