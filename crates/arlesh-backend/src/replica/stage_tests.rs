//! The three stages of a press (ADR 0017): the node first, then the board derived on the device,
//! then the server's answer.

use std::time::{Duration, Instant};

use arlesh_core::{
    mindmap::publisher::Stall,
    nodes::id::NodeId,
    tasks::model::{Task, UpdateTaskRequest},
};
use serde_json::{json, Value};

use super::{
    paint::ItemPaint,
    tests::{first_project, session, task, Rig},
};
use crate::{gestures::GesturesPort, tasks::TasksPort};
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

/// Waits until nothing more is published.
async fn quiet(rig: &Rig) {
    let mut seen = publications(rig);
    loop {
        tokio::time::sleep(Duration::from_millis(400)).await;
        if publications(rig) == seen {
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

#[tokio::test]
async fn a_status_the_board_derives_is_not_painted() {
    let (rig, parent) = rig_with_task().await;
    rig.replica
        .create_task(task("Child", "task", parent.id.clone()))
        .await
        .expect("a child");
    rig.converge().await;
    quiet(&rig).await;
    let painted = items(&rig).len();
    let started = Instant::now();

    step(&rig, &parent.id).await;

    assert!(
        items(&rig)[painted..]
            .iter()
            .flat_map(|item| &item.items)
            .all(|node| !node.fields.contains_key("status")),
        "after {:?}",
        started.elapsed()
    );
    rig.converge().await;
}
