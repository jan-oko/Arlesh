//! The three stages of a press (ADR 0017): the node first, then the board derived on the device,
//! then the server's answer.

use std::time::Duration;

use arlesh_core::{
    flows::model::{CreateFlowItemRequest, CreateFlowRequest},
    mindmap::publisher::{Publication, Stall},
    nodes::id::NodeId,
    tasks::{
        model::{CreateExpectationRequest, Status, Task, TaskStatus, UpdateTaskRequest},
        rules::gestures::VerdictPress,
    },
};
use serde_json::{json, Value};

use arlesh_core::nodes::gestures::{steps::StepEntry, GestureName};

use super::{
    paint::ItemPaint,
    tests::{first_project, session, task, Rig},
};
use crate::{
    commitments::CommitmentsPort, expectations::WaitsPort, flows::FlowsPort,
    gestures::GesturesPort, node_gestures::NodeGesturesPort, tasks::TasksPort, undo::UndoPort,
};
use arlesh_core::tasks::rules::gestures::StatusStep;

/// A rig that only settles on the event for a write, holding the scripted board and one new Task.
pub(super) async fn rig_with_task() -> (Rig, Task) {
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
pub(super) async fn quiet(rig: &Rig) {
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
pub(super) async fn step(rig: &Rig, id: &NodeId) {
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
async fn a_press_is_made_while_a_read_is_under_way() {
    let (rig, made) = rig_with_task().await;
    rig.gate.hold();
    stall(&rig, true, false).await;
    // A turn that is inside its read.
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
async fn a_press_does_not_wait_behind_a_server_event_for_a_read_under_way() {
    let (rig, made) = rig_with_task().await;
    stall(&rig, true, false).await;
    // A turn that is inside its read.
    rig.local()
        .await
        .record_write(arlesh_core::board::WriteOrigin::User);
    tokio::time::sleep(Duration::from_millis(200)).await;
    // Another client's write: the actor applies its rows before it takes the press.
    let project = NodeId::from(first_project(&rig).await);
    rig.server
        .bracketed
        .create_task(task("Elsewhere", "project", project))
        .await
        .expect("another client's task");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let painted = items(&rig).len();

    step(&rig, &made.id).await;

    assert_eq!(items(&rig).len(), painted + 1);
    stall(&rig, false, false).await;
}

/// A board read under way must not come to hold the database, however often presses have already
/// come in ahead of it: the fourth press is as quick as the first.
#[tokio::test]
async fn a_press_never_waits_for_a_board_read_however_many_came_before_it() {
    let (rig, made) = rig_with_task().await;
    rig.gate.hold();
    stall(&rig, true, false).await;
    rig.local()
        .await
        .record_write(arlesh_core::board::WriteOrigin::User);
    let painted = items(&rig).len();

    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        step(&rig, &made.id).await;
    }

    assert_eq!(items(&rig).len(), painted + 4);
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

/// A rig holding a daily Habit with one Commitment item and one Task item, and the ids of today's
/// occurrences of the two.
pub(super) async fn rig_with_habit() -> (Rig, NodeId, NodeId) {
    let (rig, _) = rig_with_task().await;
    let project = first_project(&rig).await;
    let flow = rig
        .replica
        .create_flow(CreateFlowRequest {
            title: "Nights".into(),
            parent_type: "domain".into(),
            parent_id: project,
            ..Default::default()
        })
        .await
        .expect("a flow")
        .id;
    let item = |title: &str| CreateFlowItemRequest {
        flow_id: flow,
        title: title.into(),
        parent_type: "flow".into(),
        parent_id: flow,
        ..Default::default()
    };
    rig.replica
        .create_flow_commitment(item("Asleep by midnight"))
        .await
        .expect("a Commitment item");
    rig.replica
        .create_flow_task(item("Lights off"))
        .await
        .expect("a Task item");
    // The Arlesh Day turns over at 02:00, so before then the calendar date is one the Habit has
    // not reached yet.
    let today = arlesh_core::tasks::waits::day_of(arlesh_core::clock::now());
    let recurrence = serde_json::from_value(json!({
        "start_scope_id": {"kind": "day", "date": today},
        "gap_n": 1, "gap_kind": "day", "clock": "interval"
    }))
    .expect("a recurrence");
    rig.replica
        .set_flow_recurrence(flow, recurrence)
        .await
        .expect("a Habit");
    rig.converge().await;
    quiet(&rig).await;
    let board = board(&rig).await;
    let commitment = board
        .load
        .commitments
        .iter()
        .find(|node| node.title == "Asleep by midnight" && node.id.stored().is_none())
        .expect("the Commitment's occurrence")
        .id
        .clone();
    let task = board
        .load
        .tasks
        .iter()
        .find(|node| node.title == "Lights off" && node.id.stored().is_none())
        .expect("the Task's occurrence")
        .id
        .clone();
    (rig, commitment, task)
}

pub(super) async fn board(rig: &Rig) -> std::sync::Arc<Publication> {
    let publication = rig.local().await.publisher().latest();
    publication.expect("a published board")
}

/// The fields the board serves for the Commitment or Task `id`.
pub(super) async fn served(rig: &Rig, id: &NodeId) -> Value {
    let load = &board(rig).await.load;
    let commitment = load.commitments.iter().find(|node| &node.id == id);
    let task = load.tasks.iter().find(|node| &node.id == id);
    match (commitment, task) {
        (Some(node), _) => serde_json::to_value(node),
        (None, Some(node)) => serde_json::to_value(node),
        (None, None) => panic!("{id} is not on the board"),
    }
    .expect("a node")
}

async fn overlays(rig: &Rig, table: &str) -> usize {
    let rows = rig.replica_rows().await;
    rows.iter().filter(|row| row.table == table).count()
}

/// The one node the press after the first `before` items painted, once its board is published: what
/// was painted must be what that board serves.
async fn painted_as_served(
    rig: &Rig,
    id: &NodeId,
    before: usize,
) -> serde_json::Map<String, Value> {
    let now = items(rig);
    assert_eq!(now.len(), before + 1, "the press shows its node at once");
    let node = now[before].items[0].clone();
    assert_eq!(node.id, id.to_string());
    quiet(rig).await;
    let board = served(rig, id).await;
    for (name, value) in &node.fields {
        assert_eq!(&board[name], value, "{name} as the board serves it");
    }
    node.fields
}

pub(super) async fn cycle(rig: &Rig, id: &NodeId) {
    rig.replica
        .press_commitment_verdict(id.clone(), VerdictPress::Cycle)
        .await
        .expect("a press");
}

#[tokio::test]
async fn every_press_of_the_verdict_cycle_shows_at_once_even_the_one_that_clears_it() {
    let (rig, commitment, _) = rig_with_habit().await;
    rig.gate.hold();

    for verdict in ["kept", "broken", "unresolved"] {
        let before = items(&rig).len();
        cycle(&rig, &commitment).await;
        let fields = painted_as_served(&rig, &commitment, before).await;
        assert_eq!(
            fields.keys().collect::<Vec<_>>(),
            vec!["verdict"],
            "no key of the overlay is painted as a field"
        );
        assert_eq!(fields["verdict"], json!(verdict));
    }

    assert_eq!(overlays(&rig, "commitment_overlays").await, 0);
    rig.gate.release();
    rig.converge().await;
    quiet(&rig).await;
    assert_eq!(
        served(&rig, &commitment).await["verdict"],
        json!("unresolved")
    );
}

#[tokio::test]
async fn a_task_occurrence_put_back_to_do_shows_the_status_the_board_will() {
    let (rig, _, task) = rig_with_habit().await;
    rig.gate.hold();

    for status in ["in_progress", "done", "todo"] {
        let before = items(&rig).len();
        step(&rig, &task).await;
        let fields = painted_as_served(&rig, &task, before).await;
        assert_eq!(fields["status"], ordinary(status));
        assert!(!fields.contains_key("origin"), "an overlay's key");
    }

    assert_eq!(overlays(&rig, "task_overlays").await, 0);
    rig.gate.release();
}

#[tokio::test]
async fn undoing_an_unsent_clear_shows_the_verdict_again_and_paints_nothing() {
    let (rig, commitment, _) = rig_with_habit().await;
    rig.gate.hold();
    for _ in 0..3 {
        cycle(&rig, &commitment).await;
        quiet(&rig).await;
    }
    let before = items(&rig).len();

    rig.replica.undo().await.expect("an undo");
    quiet(&rig).await;

    assert_eq!(items(&rig).len(), before);
    assert_eq!(served(&rig, &commitment).await["verdict"], json!("broken"));
    rig.gate.release();
}

/// The value painted over `id` in the field `name` by an item after the first `before`.
fn painted_over(rig: &Rig, id: &str, name: &str, before: usize) -> Option<Value> {
    items(rig)[before..]
        .iter()
        .flat_map(|item| &item.items)
        .rfind(|node| node.id == id)
        .and_then(|node| node.fields.get(name).cloned())
}

/// The presses that change a stored node's own status or archive, each of which the window draws
/// from the painted row.
#[tokio::test]
async fn a_release_an_archive_and_a_goal_status_show_at_once() {
    let (rig, made) = rig_with_task().await;
    let project = NodeId::from(first_project(&rig).await);
    let under = json!({"parent_type": "project", "parent_id": project, "title": "Under"});
    let goal = rig
        .replica
        .create_goal(serde_json::from_value(under.clone()).expect("a goal"))
        .await
        .expect("a goal")
        .id;
    let promise = rig
        .replica
        .create_commitment(
            serde_json::from_value(json!({
                "parent_type": "project", "parent_id": project, "title": "Promise",
                "time_scope": {
                    "start_id": {"kind": "day", "date": "2026-12-01"},
                    "end_id": {"kind": "day", "date": "2026-12-01"}
                }
            }))
            .expect("a request"),
        )
        .await
        .expect("a commitment")
        .id;
    let wait = rig
        .replica
        .create_expectation(serde_json::from_value(under).expect("a wait"))
        .await
        .expect("a wait")
        .id;
    rig.converge().await;
    quiet(&rig).await;
    rig.gate.hold();

    let request = |value: Value| serde_json::from_value(value).expect("a request");
    let before = items(&rig).len();
    rig.replica
        .update_goal(
            goal.clone(),
            serde_json::from_value(json!({"status": "achieved"})).expect("a request"),
            None,
        )
        .await
        .expect("a goal status");
    assert_eq!(
        painted_over(&rig, &goal.to_string(), "status", before),
        Some(json!("achieved"))
    );
    rig.replica
        .update_task(
            made.id.clone(),
            request(json!({"archival": "archived"})),
            None,
        )
        .await
        .expect("a task archive");
    assert_eq!(
        painted_over(&rig, &made.id.to_string(), "archival", before),
        Some(json!("archived"))
    );
    rig.replica
        .update_commitment(
            promise.clone(),
            serde_json::from_value(json!({"archival": "archived"})).expect("a request"),
        )
        .await
        .expect("a commitment archive");
    assert_eq!(
        painted_over(&rig, &promise.to_string(), "archival", before),
        Some(json!("archived"))
    );
    for (name, value) in [("status", "released"), ("archival", "archived")] {
        rig.replica
            .update_expectation(
                wait.clone(),
                serde_json::from_value(json!({ (name): value })).expect("a request"),
            )
            .await
            .expect("a wait's press");
        assert_eq!(
            painted_over(&rig, &wait.to_string(), name, before),
            Some(json!(value))
        );
    }
    rig.gate.release();
}

/// The steps of a cut pasted under `target`: each of `ids` moved there, in order.
fn paste_under(ids: &[&NodeId], target: arlesh_core::nodes::id::RowId) -> Vec<StepEntry> {
    ids.iter()
        .enumerate()
        .map(|(position, id)| {
            serde_json::from_value(json!({
                "op": "move", "kind": "task", "id": id,
                "parent_kind": "project", "parent": target, "position": position,
            }))
            .expect("a step")
        })
        .collect()
}

#[tokio::test]
async fn a_pasted_cut_is_shown_under_its_target_and_marked_unfinished() {
    let (rig, made) = rig_with_task().await;
    let project = first_project(&rig).await;
    let before = items(&rig).len();
    rig.gate.hold();

    rig.replica
        .run_gesture(GestureName::Paste, paste_under(&[&made.id], project))
        .await
        .expect("a paste");

    let shown = &items(&rig)[before];
    assert_eq!(shown.items[0].id, made.id.to_string());
    assert_eq!(shown.items[0].fields["parent_id"], json!(project));
    assert_eq!(shown.items[0].fields["parent_type"], "project");
    assert_eq!(shown.items[0].fields["position"], 0);
    assert!(!shown.withdrawn);
    let told = rig.pendings.lock().expect("lock").last().cloned();
    assert!(told
        .expect("a telling")
        .nodes
        .iter()
        .any(|node| node.id == made.id.to_string()));
    rig.gate.release();
}

/// The item is shown before the write is made, so a write that is then refused has something to
/// take back.
#[tokio::test]
async fn a_refused_paste_takes_back_what_it_showed() {
    let (rig, made) = rig_with_task().await;
    let project = first_project(&rig).await;
    let before = items(&rig).len();
    let missing = NodeId::from(arlesh_core::nodes::id::nil_row_id());

    rig.replica
        .run_gesture(
            GestureName::Paste,
            paste_under(&[&made.id, &missing], project),
        )
        .await
        .expect_err("no such Task");
    // The caller hears the refusal as the write fails, which may be before the window does.
    quiet(&rig).await;

    let shown = items(&rig)[before..].to_vec();
    assert_eq!(shown.len(), 2);
    assert!(!shown[0].withdrawn);
    assert!(shown[1].withdrawn);
    assert_eq!(shown[1].revision, shown[0].revision);
    assert_eq!(shown[1].items[0].id, made.id.to_string());
}

/// The steps of a copy pasted under `target`: each of `ids` copied there, in order.
fn copy_under(ids: &[&NodeId], target: arlesh_core::nodes::id::RowId) -> Vec<StepEntry> {
    ids.iter()
        .enumerate()
        .map(|(position, id)| {
            serde_json::from_value(json!({
                "op": "duplicate", "kind": "task", "id": id,
                "parent_kind": "project", "parent_id": target, "position": position,
            }))
            .expect("a step")
        })
        .collect()
}

/// A rig holding one Task with one sub-task, both on the published board.
async fn rig_with_subtree() -> (Rig, Task, Task) {
    let (rig, made) = rig_with_task().await;
    let child = rig
        .replica
        .create_task(task("Beneath", "task", made.id.clone()))
        .await
        .expect("a sub-task");
    rig.converge().await;
    quiet(&rig).await;
    (rig, made, child)
}

/// The ids of the Tasks an item adds to the board.
fn added_tasks(item: &ItemPaint) -> Vec<String> {
    item.added
        .get("tasks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|task| task["id"].as_str().map(str::to_owned))
        .collect()
}

/// The ids of the Tasks on the Replica's latest board titled `title`.
async fn titled(rig: &Rig, title: &str) -> Vec<String> {
    let publication = rig.local().await.publisher().latest().expect("a board");
    publication
        .load
        .tasks
        .iter()
        .filter(|task| task.title == title)
        .map(|task| task.id.to_string())
        .collect()
}

#[tokio::test]
async fn a_pasted_copy_is_shown_with_what_is_beneath_it_under_the_ids_it_gets() {
    let (rig, made, child) = rig_with_subtree().await;
    let project = first_project(&rig).await;
    let before = items(&rig).len();
    rig.gate.hold();

    rig.replica
        .run_gesture(GestureName::Paste, copy_under(&[&made.id], project))
        .await
        .expect("a paste");

    let shown = items(&rig)[before].clone();
    let copies = added_tasks(&shown);
    assert_eq!(copies.len(), 2);
    let tasks = shown.added["tasks"].as_array().expect("tasks");
    let copy_of = |title: &str| {
        tasks
            .iter()
            .find(|task| task["title"] == title)
            .expect("a copy")
    };
    let root = copy_of("Stepped");
    assert_eq!(root["parent_id"], json!(project));
    assert_eq!(root["position"], 0);
    assert_eq!(copy_of("Beneath")["parent_id"], root["id"]);
    assert!(!copies.contains(&made.id.to_string()) && !copies.contains(&child.id.to_string()));
    let told = rig.pendings.lock().expect("lock").last().cloned();
    let marked: Vec<String> = told
        .expect("a telling")
        .nodes
        .iter()
        .map(|node| node.id.clone())
        .collect();
    assert!(marked.contains(&root["id"].as_str().expect("an id").to_owned()));

    // The write, and the server's, make the nodes under the very ids shown.
    rig.gate.release();
    rig.converge().await;
    quiet(&rig).await;
    for title in ["Stepped", "Beneath"] {
        assert_eq!(
            titled(&rig, title).await.len(),
            2,
            "no duplicate of {title}"
        );
    }
    for id in copies {
        let held = [titled(&rig, "Stepped").await, titled(&rig, "Beneath").await].concat();
        assert!(held.contains(&id), "{id} is the node the server made");
    }
}

#[tokio::test]
async fn one_copy_pasted_twice_makes_two_sets_and_one_undo_takes_one_back() {
    let (rig, made, _) = rig_with_subtree().await;
    let project = first_project(&rig).await;
    let before = items(&rig).len();

    for _ in 0..2 {
        rig.replica
            .run_gesture(GestureName::Paste, copy_under(&[&made.id], project))
            .await
            .expect("a paste");
    }
    rig.converge().await;
    quiet(&rig).await;

    let adds: Vec<Vec<String>> = items(&rig)[before..]
        .iter()
        .filter(|item| !item.added.is_empty())
        .map(added_tasks)
        .collect();
    assert_eq!(adds.len(), 2);
    assert!(adds[0].iter().all(|id| !adds[1].contains(id)));
    assert_eq!(titled(&rig, "Beneath").await.len(), 3);

    rig.replica.undo().await.expect("an undo");
    rig.converge().await;
    quiet(&rig).await;

    assert_eq!(titled(&rig, "Stepped").await.len(), 2);
    assert_eq!(titled(&rig, "Beneath").await.len(), 2);
}

#[tokio::test]
async fn a_refused_paste_of_a_copy_takes_back_what_it_showed() {
    let (rig, made, _) = rig_with_subtree().await;
    let project = first_project(&rig).await;
    let before = items(&rig).len();
    let missing = NodeId::from(arlesh_core::nodes::id::nil_row_id());

    rig.replica
        .run_gesture(
            GestureName::Paste,
            copy_under(&[&made.id, &missing], project),
        )
        .await
        .expect_err("no such Task");
    // The caller hears the refusal as the write fails, which may be before the window does.
    quiet(&rig).await;

    let shown = items(&rig)[before..].to_vec();
    assert_eq!(shown.len(), 2);
    assert!(!shown[0].withdrawn);
    assert!(shown[1].withdrawn);
    assert_eq!(shown[1].revision, shown[0].revision);
    assert_eq!(added_tasks(&shown[1]), added_tasks(&shown[0]));
    assert_eq!(titled(&rig, "Stepped").await.len(), 1);
}
