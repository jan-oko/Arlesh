//! A press the server only confirms is derived and published once (ADR 0017, decision 15): for
//! each kind of press, the prediction's board is the only one. Where the server says otherwise, the
//! board is derived again.

use std::{sync::atomic::Ordering, time::Duration};

use arlesh_core::{
    nodes::id::NodeId,
    tasks::rules::gestures::{StatusStep, VerdictPress},
};
use chrono::Timelike;
use serde_json::{json, Value};

use super::{
    stage_tests::{quiet, rig_with_habit, rig_with_task, step},
    tests::{first_project, task, Rig},
};
use crate::{
    commitments::CommitmentsPort, expectations::WaitsPort, flows::FlowsPort,
    gestures::GesturesPort, node_gestures::NodeGesturesPort, tasks::TasksPort, undo::UndoPort,
};

fn request<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).expect("a request")
}

/// The Arlesh Day and Part of Day the server's clock is in. A press that straddles a change of it
/// is stamped with the server's own time, and is then rightly derived twice.
fn window() -> (chrono::NaiveDate, u32) {
    let now = arlesh_core::clock::now();
    let part = [2, 6, 12, 15, 18, 22]
        .into_iter()
        .filter(|from| now.hour() >= *from)
        .count();
    (
        arlesh_core::tasks::waits::day_of(now),
        u32::try_from(part).expect("a part"),
    )
}

/// The number of the newest publication.
async fn newest(rig: &Rig) -> u64 {
    rig.local()
        .await
        .publisher()
        .head()
        .map_or(0, |head| head.seq)
}

/// How many boards writes have been published as after publication `since`. A board the publisher's
/// minute tick asked for is not counted: a tick's derive under way as a press lands publishes the
/// press too, whatever the server then says.
async fn published_since(rig: &Rig, since: u64) -> usize {
    let local = rig.local().await;
    let events = local.publisher().after(since, Duration::ZERO).await;
    events
        .iter()
        .filter(|event| !event.data.contains("\"origin\":\"time\""))
        .count()
}

/// Makes `press` with the server held, and answers how many boards it was published as: the
/// prediction's, and another when the server's rows were not the predicted ones. The server is
/// let through more than a second later, so any clock of its own would show.
macro_rules! published_by {
    ($rig:expr, $press:expr) => {{
        quiet(&$rig).await;
        let before = newest(&$rig).await;
        $rig.gate.hold();
        $press.await.expect("a press");
        quiet(&$rig).await;
        tokio::time::sleep(Duration::from_millis(1100)).await;
        $rig.gate.release();
        $rig.converge().await;
        quiet(&$rig).await;
        published_since(&$rig, before).await
    }};
}

/// [`published_by`] is one.
macro_rules! once {
    ($rig:expr, $what:expr, $press:expr) => {{
        let started = window();
        let published = published_by!($rig, $press);
        if started == window() {
            assert_eq!(published, 1, "{} is derived once", $what);
        }
        assert!($rig.dropped.lock().expect("lock").is_empty(), "{}", $what);
        no_ring(&$rig, $what).await;
    }};
}

/// Every node the windows were told is unfinished is covered by a board already published.
async fn no_ring(rig: &Rig, what: &str) {
    let told = rig.pendings.lock().expect("lock").last().cloned();
    let Some(told) = told else { return };
    let published = rig
        .local()
        .await
        .publisher()
        .head()
        .expect("a board")
        .revision;
    for node in told.nodes {
        assert!(
            node.until.is_some_and(|until| until <= published),
            "{what}: the ring on {} stays",
            node.id
        );
    }
}

#[tokio::test]
async fn every_press_on_a_stored_node_is_derived_once() {
    let (rig, made) = rig_with_task().await;
    let project = NodeId::from(first_project(&rig).await);
    let under =
        |title: &str| json!({"parent_type": "project", "parent_id": project, "title": title});
    let r = &rig.replica;
    let goal = r
        .create_goal(request(under("Goal")))
        .await
        .expect("a goal")
        .id;
    let wait = r
        .create_expectation(request(under("Wait")))
        .await
        .expect("a wait")
        .id;
    let today = arlesh_core::tasks::waits::day_of(arlesh_core::clock::now());
    let day = json!({"kind": "day", "date": today});
    let mut scoped = under("Promise");
    scoped["time_scope"] = json!({"start_id": day, "end_id": day});
    let promise = r
        .create_commitment(request(scoped))
        .await
        .expect("a commitment")
        .id;
    let mut every = under("Checked");
    every["check_every"] = json!({"n": 1, "kind": "day"});
    every["check_starting"] = json!("2026-01-01T09:00:00");
    let checked = r
        .create_expectation(request(every))
        .await
        .expect("a checked wait")
        .id
        .stored()
        .expect("stored");
    let mut spawning = task("Ask", "project", project.clone());
    spawning.asynchronous = Some(true);
    let spawning = r.create_task(spawning).await.expect("a task").id;
    rig.converge().await;

    let status = |status: &str| request(json!({"status": {"kind": "ordinary", "status": status}}));
    let archived = || json!({"archival": "archived"});
    once!(
        rig,
        "a Task status",
        r.step_task_status(made.id.clone(), StatusStep::Advance, None)
    );
    once!(
        rig,
        "a Task done",
        r.step_task_status(made.id.clone(), StatusStep::Advance, None)
    );
    once!(
        rig,
        "a Commitment kept",
        r.press_commitment_verdict(promise.clone(), VerdictPress::Cycle)
    );
    once!(
        rig,
        "a Commitment broken",
        r.press_commitment_verdict(promise.clone(), VerdictPress::Cycle)
    );
    once!(
        rig,
        "a verdict cleared",
        r.press_commitment_verdict(promise.clone(), VerdictPress::Cycle)
    );
    once!(
        rig,
        "a Goal status",
        r.update_goal(goal.clone(), request(json!({"status": "achieved"})), None)
    );
    once!(
        rig,
        "a wait released",
        r.update_expectation(wait.clone(), request(json!({"status": "released"})))
    );
    once!(rig, "a wait checked", r.complete_expectation_check(checked));
    once!(
        rig,
        "an Asynchronous Task done",
        r.update_task(spawning.clone(), status("done"), None)
    );
    once!(
        rig,
        "a Task archived",
        r.update_task(made.id.clone(), request(archived()), None)
    );
    once!(
        rig,
        "a Goal archived",
        r.update_goal(goal.clone(), request(archived()), None)
    );
    once!(
        rig,
        "a Commitment archived",
        r.update_commitment(promise.clone(), request(archived()))
    );
    once!(
        rig,
        "a wait archived",
        r.update_expectation(wait.clone(), request(archived()))
    );
    once!(
        rig,
        "a create",
        r.create_task(task("New", "project", project.clone()))
    );
}

#[tokio::test]
async fn every_press_on_a_habit_occurrence_is_derived_once() {
    let (rig, commitment, occurrence) = rig_with_habit().await;
    let flow_id = rig.replica.list_flows().await.expect("flows")[0].id;
    let item = |title: &str| {
        request(
            json!({"flow_id": flow_id, "title": title, "parent_type": "flow", "parent_id": flow_id}),
        )
    };
    let r = &rig.replica;
    r.create_flow_goal(item("Rested"))
        .await
        .expect("a Goal item");
    r.create_flow_expectation(item("Alarm"))
        .await
        .expect("a wait item");
    rig.converge().await;
    quiet(&rig).await;
    let load = rig.local().await.publisher().latest().expect("a board");
    let named = |title: &str| {
        let goals = load.load.goals.iter().map(|node| (&node.title, &node.id));
        let waits = load
            .load
            .expectations
            .iter()
            .map(|node| (&node.title, &node.id));
        goals
            .chain(waits)
            .find(|(found, id)| *found == title && id.stored().is_none())
            .map(|(_, id)| id.clone())
            .expect("an occurrence")
    };
    let (goal, wait) = (named("Rested"), named("Alarm"));

    for what in ["begun", "done", "put back to do"] {
        once!(
            rig,
            what,
            r.step_task_status(occurrence.clone(), StatusStep::Advance, None)
        );
    }
    for what in ["kept", "broken", "cleared"] {
        once!(
            rig,
            what,
            r.press_commitment_verdict(commitment.clone(), VerdictPress::Cycle)
        );
    }
    once!(
        rig,
        "a Goal achieved",
        r.update_goal(goal.clone(), request(json!({"status": "achieved"})), None)
    );
    once!(
        rig,
        "a Goal archived",
        r.update_goal(goal.clone(), request(json!({"archival": "archived"})), None)
    );
    once!(
        rig,
        "a wait released",
        r.update_expectation(wait.clone(), request(json!({"status": "released"})))
    );
    once!(
        rig,
        "a wait archived",
        r.update_expectation(wait.clone(), request(json!({"archival": "archived"})))
    );
    once!(
        rig,
        "a Task deleted",
        r.delete_nodes(vec![request(json!({"kind": "task", "id": occurrence}))])
    );
}

#[tokio::test]
async fn an_undo_of_a_confirmed_press_is_derived_once_and_takes_it_back() {
    let (rig, made) = rig_with_task().await;
    once!(
        rig,
        "the press",
        rig.replica
            .step_task_status(made.id.clone(), StatusStep::Advance, None)
    );
    let before = newest(&rig).await;

    rig.replica.undo().await.expect("an undo");
    rig.converge().await;
    quiet(&rig).await;

    assert_eq!(published_since(&rig, before).await, 1);
    let board = rig.local().await.publisher().latest().expect("a board");
    let task = board.load.tasks.iter().find(|task| task.id == made.id);
    let status = serde_json::to_value(task.map(|task| &task.status)).expect("a status");
    assert_eq!(status["status"], json!("todo"));
}

#[tokio::test]
async fn a_server_that_ignores_the_seed_is_derived_again_and_its_rows_kept() {
    let (rig, commitment, _) = rig_with_habit().await;
    rig.gate.unseeded.store(true, Ordering::SeqCst);

    let published = published_by!(
        rig,
        rig.replica
            .press_commitment_verdict(commitment.clone(), VerdictPress::Cycle)
    );

    assert_eq!(published, 2);
    assert_eq!(rig.replica_rows().await, rig.server.rows().await);
    assert!(rig.dropped.lock().expect("lock").is_empty());
    no_ring(&rig, "an older server").await;
}

#[tokio::test]
async fn another_clients_change_arriving_with_the_confirmation_is_published() {
    let (rig, made) = rig_with_task().await;
    quiet(&rig).await;
    let before = newest(&rig).await;
    rig.gate.hold();
    step(&rig, &made.id).await;
    quiet(&rig).await;
    let project = NodeId::from(first_project(&rig).await);
    rig.server
        .bracketed
        .create_task(task("Elsewhere", "project", project))
        .await
        .expect("another client's task");

    rig.gate.release();
    rig.converge().await;
    quiet(&rig).await;

    assert_eq!(published_since(&rig, before).await, 2);
    let board = rig.local().await.publisher().latest().expect("a board");
    assert!(board
        .load
        .tasks
        .iter()
        .any(|task| task.title == "Elsewhere"));
}
