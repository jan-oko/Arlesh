//! What the windows are told of unfinished nodes, through a whole press.

use std::{collections::BTreeSet, sync::atomic::Ordering, time::Duration};

use arlesh_core::{
    nodes::id::NodeId,
    tasks::{model::Task, rules::gestures::StatusStep},
};

use super::{
    pending::PendingNodes,
    tests::{first_project, session, task, Rig},
};
use crate::{gestures::GesturesPort, tasks::TasksPort};

async fn rig() -> (Rig, Task, NodeId) {
    let rig = Rig::start_patient().await;
    session(&rig.server).await;
    rig.converge().await;
    let project = NodeId::from(first_project(&rig).await);
    let made = rig
        .replica
        .create_task(task("Marked", "project", project.clone()))
        .await
        .expect("a task");
    settled(&rig).await;
    (rig, made, project)
}

fn last(rig: &Rig) -> PendingNodes {
    rig.pendings
        .lock()
        .expect("lock")
        .last()
        .cloned()
        .unwrap_or_default()
}

/// The nodes still queued.
fn queued(told: &PendingNodes) -> BTreeSet<String> {
    told.nodes
        .iter()
        .filter(|node| node.until.is_none())
        .map(|node| node.id.clone())
        .collect()
}

fn set(ids: &[&NodeId]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

async fn until(what: &str, mut ready: impl FnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while !ready() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what}"));
}

/// Waits until nothing is queued.
async fn settled(rig: &Rig) {
    until("the queue drains", || queued(&last(rig)).is_empty()).await;
    rig.converge().await;
}

async fn step(rig: &Rig, id: &NodeId) {
    rig.replica
        .step_task_status(id.clone(), StatusStep::Advance, None)
        .await
        .expect("a step");
}

/// Asserts `id` finished at a revision the board is then published for.
async fn finished(rig: &Rig, id: &NodeId) {
    until("the node finishes", || {
        last(rig)
            .nodes
            .iter()
            .all(|node| node.id != id.to_string() || node.until.is_some())
    })
    .await;
    let shown = last(rig)
        .nodes
        .into_iter()
        .find(|node| node.id == id.to_string())
        .and_then(|node| node.until);
    if let Some(revision) = shown {
        let local = rig.local().await;
        until("its board is published", || {
            local
                .publisher()
                .head()
                .is_some_and(|head| head.revision >= revision)
        })
        .await;
    }
}

#[tokio::test]
async fn a_press_is_pending_until_the_server_answer_is_taken_in() {
    let (rig, made, _) = rig().await;
    rig.gate.hold();

    step(&rig, &made.id).await;

    until("told", || queued(&last(&rig)) == set(&[&made.id])).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(queued(&last(&rig)), set(&[&made.id]), "the server is held");
    rig.gate.release();
    finished(&rig, &made.id).await;
}

#[tokio::test]
async fn two_presses_stay_pending_until_the_last_and_mark_only_their_node() {
    let (rig, made, project) = rig().await;
    rig.gate.hold();

    step(&rig, &made.id).await;
    step(&rig, &made.id).await;

    until("told", || queued(&last(&rig)) == set(&[&made.id])).await;
    let other = rig
        .replica
        .create_task(task("Other", "project", project.clone()))
        .await
        .expect("a task");
    until("both", || {
        queued(&last(&rig)) == set(&[&made.id, &other.id])
    })
    .await;
    rig.gate.release();
    finished(&rig, &made.id).await;
    finished(&rig, &other.id).await;
}

#[tokio::test]
async fn a_refused_write_finishes_with_its_rollback() {
    let (rig, made, _) = rig().await;
    rig.gate.hold();
    step(&rig, &made.id).await;
    until("told", || !queued(&last(&rig)).is_empty()).await;
    rig.server
        .sql(&format!("DELETE FROM tasks WHERE id = '{}'", made.id))
        .await;

    rig.gate.release();

    finished(&rig, &made.id).await;
    until("the notice", || {
        !rig.dropped.lock().expect("lock").is_empty()
    })
    .await;
}

#[tokio::test]
async fn a_lost_connection_leaves_nothing_queued() {
    let (rig, made, _) = rig().await;
    rig.gate.unreachable.store(true, Ordering::SeqCst);

    step(&rig, &made.id).await;

    until("told", || !rig.pendings.lock().expect("lock").is_empty()).await;
    finished(&rig, &made.id).await;
}

#[tokio::test]
async fn going_to_the_background_leaves_nothing_queued() {
    let (rig, made, _) = rig().await;
    rig.gate.hold();
    step(&rig, &made.id).await;
    until("told", || !queued(&last(&rig)).is_empty()).await;

    rig.replica.suspend();

    finished(&rig, &made.id).await;
    rig.gate.release();
}

#[tokio::test]
async fn what_the_windows_were_last_told_can_be_asked_for() {
    let (rig, made, _) = rig().await;
    rig.gate.hold();
    step(&rig, &made.id).await;
    until("told", || !queued(&last(&rig)).is_empty()).await;

    assert_eq!(rig.replica.pending(), last(&rig));
    rig.gate.release();
}
