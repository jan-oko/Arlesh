//! The three stages of a press (ADR 0017): the node first, then the board derived on the device,
//! then the server's answer.

use std::time::Duration;

use arlesh_core::{
    mindmap::publisher::Stall,
    nodes::id::NodeId,
    tasks::model::{CreateExpectationRequest, Status, Task, TaskStatus, UpdateTaskRequest},
};
use serde_json::{json, Value};

use super::{
    paint::ItemPaint,
    tests::{first_project, session, task, Rig},
};
use crate::{expectations::WaitsPort, gestures::GesturesPort, tasks::TasksPort};
use arlesh_core::tasks::rules::gestures::StatusStep;

/// A rig that only settles on the event for a write, holding the scripted board and one new Task.
async fn rig_with_task() -> (Rig, Task) {
    let rig = Rig::start_patient().await;
    session(&rig.server).await;
    rig.converge().await;
    let project = NodeId::from(first_project(&rig).await);
    let made = rig
        .replica
        .create_task(task("Stepped", "project", project))
        .await
        .expect("a task");
    rig.converge().await;
    quiet(&rig).await;
    (rig, made)
}

/// Waits until every counted write is published and nothing more follows. A lull alone is not
/// enough: on a loaded machine one derive can outlast it.
async fn quiet(rig: &Rig) {
    let local = rig.local().await;
    let mut seen = publications(rig);
    loop {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let publisher = local.publisher();
        let caught_up = publisher
            .head()
            .is_some_and(|head| head.revision >= publisher.fence().revision);
        if caught_up && publications(rig) == seen {
            return;
        }
        seen = publications(rig);
    }
}

fn publications(rig: &Rig) -> usize {
    rig.published.lock().expect("lock").len()
}

fn items(rig: &Rig) -> Vec<ItemPaint> {
    rig.items.lock().expect("lock").clone()
}

/// Presses the status key, answering within `limit`.
async fn step(rig: &Rig, id: &NodeId) {
    tokio::time::timeout(
        Duration::from_secs(3),
        rig.replica
            .step_task_status(id.clone(), StatusStep::Advance, None),
    )
    .await
    .expect("the press is not held up")
    .expect("a step");
}

fn painted_status(item: &ItemPaint) -> Value {
    item.items[0].fields["status"].clone()
}

/// The status painted over `id` by an item after the first `before`, if one was.
fn status_painted_over(rig: &Rig, id: &NodeId, before: usize) -> Option<Value> {
    let id = id.to_string();
    items(rig)[before..]
        .iter()
        .flat_map(|item| &item.items)
        .rfind(|node| node.id == id)
        .and_then(|node| node.fields.get("status").cloned())
}

fn ordinary(status: &str) -> Value {
    json!({"kind": "ordinary", "status": status})
}

async fn stall(rig: &Rig, read: bool, derive: bool) {
    rig.local().await.publisher().stall(Stall { read, derive });
}

#[tokio::test]
async fn the_node_arrives_while_the_derive_is_held() {
    let (rig, made) = rig_with_task().await;
    let before = publications(&rig);
    rig.gate.hold();
    stall(&rig, false, true).await;

    step(&rig, &made.id).await;

    let painted = items(&rig);
    let last = painted.last().expect("the node");
    assert_eq!(painted_status(last), ordinary("in_progress"));
    assert_eq!(publications(&rig), before, "no board yet");
    stall(&rig, false, false).await;
    rig.gate.release();
    quiet(&rig).await;
    let press = rig.replica.press_timings().pop().expect("the press's log");
    assert!(press.item.is_some(), "the time to the item is logged");
}

#[tokio::test]
async fn a_second_press_during_a_held_derive_paints_too() {
    let (rig, made) = rig_with_task().await;
    rig.gate.hold();
    stall(&rig, false, true).await;
    let painted = items(&rig).len();

    step(&rig, &made.id).await;
    step(&rig, &made.id).await;

    let now = items(&rig);
    assert_eq!(
        now[painted..]
            .iter()
            .map(painted_status)
            .collect::<Vec<_>>(),
        vec![ordinary("in_progress"), ordinary("done")],
        "each press steps from what the one before showed"
    );
    assert!(now[painted + 1].revision > now[painted].revision);
    stall(&rig, false, false).await;
    rig.gate.release();
}

#[tokio::test]
async fn a_press_takes_the_database_from_a_read_under_way() {
    let (rig, made) = rig_with_task().await;
    rig.gate.hold();
    stall(&rig, true, false).await;
    // A turn that is inside its read, holding the Replica's one connection.
    rig.local()
        .await
        .record_write(arlesh_core::board::WriteOrigin::User);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let painted = items(&rig).len();

    step(&rig, &made.id).await;

    assert_eq!(items(&rig).len(), painted + 1);
    stall(&rig, false, false).await;
    rig.gate.release();
}

#[tokio::test]
async fn a_refusal_publishes_past_the_node_it_takes_back_and_says_so_once() {
    let (rig, made) = rig_with_task().await;
    rig.gate.hold();
    step(&rig, &made.id).await;
    let painted = items(&rig).pop().expect("the node");
    rig.server
        .bracketed
        .delete_task(made.id.clone())
        .await
        .expect("another client's delete");

    rig.gate.release();
    rig.converge().await;
    quiet(&rig).await;

    assert_eq!(rig.dropped.lock().expect("lock").len(), 1);
    let head = rig.local().await.publisher().head().expect("a publication");
    assert!(
        head.revision >= painted.revision,
        "the layer over the board is covered, so it goes"
    );
}

#[tokio::test]
async fn a_confirmation_that_changes_nothing_derives_nothing() {
    let (rig, made) = rig_with_task().await;
    let before = publications(&rig);
    rig.gate.hold();
    step(&rig, &made.id).await;
    quiet(&rig).await;
    assert_eq!(publications(&rig), before + 1, "the prediction's board");

    rig.gate.release();
    rig.converge().await;
    quiet(&rig).await;

    assert_eq!(publications(&rig), before + 1);
    assert!(rig.dropped.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn a_confirmation_that_differs_derives_again() {
    let (rig, made) = rig_with_task().await;
    let before = publications(&rig);
    rig.gate.hold();
    step(&rig, &made.id).await;
    quiet(&rig).await;
    rig.server
        .bracketed
        .update_task(
            made.id.clone(),
            UpdateTaskRequest {
                title: Some("Renamed elsewhere".into()),
                ..Default::default()
            },
            None,
        )
        .await
        .expect("another client's rename");

    rig.gate.release();
    rig.converge().await;
    quiet(&rig).await;

    assert!(publications(&rig) >= before + 2);
}

async fn child(rig: &Rig, parent: &NodeId, status: TaskStatus) -> Task {
    let made = rig
        .replica
        .create_task(task("Child", "task", parent.clone()))
        .await
        .expect("a child");
    rig.replica
        .update_task(made.id.clone(), restatus(status), None)
        .await
        .expect("its status")
}

fn restatus(status: TaskStatus) -> UpdateTaskRequest {
    UpdateTaskRequest {
        status: Some(Status::Ordinary(status)),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_parent_is_painted_with_what_the_board_will_show() {
    let (rig, parent) = rig_with_task().await;
    child(&rig, &parent.id, TaskStatus::InProgress).await;
    rig.converge().await;
    quiet(&rig).await;
    rig.gate.hold();
    stall(&rig, false, true).await;
    let before = items(&rig).len();

    rig.replica
        .update_task(parent.id.clone(), restatus(TaskStatus::Started), None)
        .await
        .expect("a press");

    assert_eq!(
        status_painted_over(&rig, &parent.id, before),
        Some(ordinary("in_progress")),
        "the row holds Started, and the sub-item raises it"
    );
    stall(&rig, false, false).await;
    rig.gate.release();
}

#[tokio::test]
async fn a_task_with_a_wait_beneath_is_painted() {
    let (rig, made) = rig_with_task().await;
    rig.replica
        .create_expectation(CreateExpectationRequest {
            title: "A reply".into(),
            parent_type: "task".into(),
            parent_id: made.id.clone(),
            ..Default::default()
        })
        .await
        .expect("a wait");
    rig.converge().await;
    quiet(&rig).await;
    rig.gate.hold();
    stall(&rig, false, true).await;
    let before = items(&rig).len();

    step(&rig, &made.id).await;

    assert_eq!(
        status_painted_over(&rig, &made.id, before),
        Some(ordinary("in_progress"))
    );
    stall(&rig, false, false).await;
    rig.gate.release();
}
