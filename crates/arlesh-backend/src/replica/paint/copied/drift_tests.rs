//! Holds [`copied`] to the real copy: a rich subtree is pasted, and the rows told ahead are
//! compared, whole, with the rows the derived board holds after the write.

use std::collections::BTreeMap;

use arlesh_core::{
    database::session::{Db, SessionFactory, Transactional},
    domains::model::{CreateDomainRequest, DomainSubtype},
    flows::model::{
        CreateFlowItemRequest, CreateFlowRequest, FlowCycleInput, FlowItemType, InstanceType,
        StartFlowRequest,
    },
    infos::model::CreateInfoRequest,
    mindmap,
    nodes::{gestures, id::NodeId, new_id::with_seed},
    replication::replica,
    scopes::key::ScopeKey,
    tasks::model::{
        AgenticBrief, AgenticStatus, CommitmentArchival, CreateCommitmentRequest,
        CreateExpectationRequest, CreateGoalRequest, CreateTaskRequest, Dependency,
        ExpectationStatus, GoalId, GoalStatus, Status, TaskAgentic, TaskArchival, TaskId,
        UpdateCommitmentRequest, UpdateExpectationRequest, UpdateGoalRequest, UpdateTaskRequest,
        Verdict,
    },
};
use serde_json::json;

use super::*;

/// Fields a predicted row may differ from the real one in, by collection, and why.
const ALLOWED: &[(&str, &str, &str)] = &[
    (
        "flow_cycles",
        "id",
        "the row's own id is minted by the write, not from its seed",
    ),
    (
        "flow_dependencies",
        "id",
        "the row's own id is minted by the write, not from its seed",
    ),
    (
        "facts",
        "plan_source_short_id",
        "a short id is unique on the whole board",
    ),
];

/// Collections a paste adds to that are not told ahead, and why.
const LEFT_TO_THE_BOARD: &[(&str, &str)] = &[
    (
        "habits",
        "a Flow's progress is worked out from the new Flow's own history",
    ),
    ("short_ids", "a short id is unique on the whole board"),
];

/// Whether `row` is about a derived node (a wait's check Task), which comes with the derived board.
fn is_derived(row: &str) -> bool {
    let value: Value = serde_json::from_str(row).expect("a row");
    // A map entry is `[key, value]`, the key being `{kind}-{id}`.
    let id = match value[0].as_str() {
        Some(key) => key.split_once('-').map(|(_, id)| id),
        None => value["id"].as_str().or_else(|| value["node_id"].as_str()),
    };
    id.and_then(|id| id.parse::<NodeId>().ok())
        .is_some_and(|id| id.is_derived())
}

fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

async fn load(factory: &SessionFactory) -> MindmapLoad {
    let mut db = factory.begin().await.expect("a session");
    mindmap::current(&mut db, now()).await.expect("a board")
}

async fn domain(db: &mut Db<Transactional>, subtype: DomainSubtype, parent: RowId) -> RowId {
    db.domains()
        .create(CreateDomainRequest {
            id: None,
            title: "Domain".into(),
            description: Some("About".into()),
            subtype,
            parent_id: Some(parent),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .expect("a domain")
        .id
}

fn task(parent_type: &str, parent_id: NodeId) -> CreateTaskRequest {
    CreateTaskRequest {
        title: "Task".into(),
        parent_type: parent_type.into(),
        parent_id,
        ..Default::default()
    }
}

/// Fills `project` with every kind of node, each carrying what can be said about it, and with
/// statuses, verdicts and archived states that are not the defaults.
async fn fill(db: &mut Db<Transactional>, project: RowId, outside: RowId) {
    let tag = domain(db, DomainSubtype::Tag, outside).await;
    domain(db, DomainSubtype::Project, project).await;
    let week = ScopeKey::day(now().date());
    let scope = arlesh_core::tasks::model::TimeScope {
        start_id: week,
        end_id: week,
        duration: None,
    };

    let goal = arlesh_core::tasks::create_goal(
        db,
        CreateGoalRequest {
            title: "Goal".into(),
            parent_type: "project".into(),
            parent_id: project.into(),
            time_scope: Some(scope.clone()),
            ..Default::default()
        },
    )
    .await
    .expect("a goal");
    let goal_id = GoalId(goal.id.require_stored().expect("stored"));
    db.goals().add_tag(goal_id, tag).await.expect("a tag");
    db.block_reasons()
        .set("goal", goal_id.0, &["Stuck".to_owned()])
        .await
        .expect("a reason");
    arlesh_core::tasks::update_goal(
        db,
        goal_id,
        UpdateGoalRequest {
            status: Some(GoalStatus::Achieved),
            is_private: Some(true),
            ..Default::default()
        },
    )
    .await
    .expect("a done goal");

    let before = arlesh_core::tasks::create_task(db, task("project", outside.into()))
        .await
        .expect("a task outside");
    let full = arlesh_core::tasks::create_task(
        db,
        CreateTaskRequest {
            time_scope: Some(scope.clone()),
            plan: Some(scope.clone()),
            agentic: Some(TaskAgentic::Yes),
            agentic_brief: Some(AgenticBrief {
                spec: "Spec".into(),
                notes: "Notes".into(),
                ..Default::default()
            }),
            asynchronous: Some(true),
            ..task("goal", goal.id.clone())
        },
    )
    .await
    .expect("a task");
    let full_id = TaskId(full.id.require_stored().expect("stored"));
    db.tasks().add_tag(full_id, tag).await.expect("a tag");
    db.block_reasons()
        .set("task", full_id.0, &["One".to_owned(), "Two".to_owned()])
        .await
        .expect("reasons");
    arlesh_core::tasks::add_task_dependency(
        db,
        full_id,
        Dependency::Task {
            id: before.id.clone(),
        },
    )
    .await
    .expect("a dependency");

    for (status, archival) in [
        (Some(Status::Agentic(AgenticStatus::Done)), None),
        (None, Some(TaskArchival::Archived)),
        (None, Some(TaskArchival::Backlog)),
    ] {
        let made = arlesh_core::tasks::create_task(db, task("task", full.id.clone()))
            .await
            .expect("a sub-task");
        arlesh_core::tasks::update_task(
            db,
            TaskId(made.id.require_stored().expect("stored")),
            UpdateTaskRequest {
                status,
                archival,
                ..Default::default()
            },
        )
        .await
        .expect("a status");
    }

    for (verdict, archival) in [
        (Some(Verdict::Kept), None),
        (Some(Verdict::Broken), Some(CommitmentArchival::Archived)),
    ] {
        let made = arlesh_core::tasks::commitments::create_commitment(
            db,
            CreateCommitmentRequest {
                title: "Commitment".into(),
                parent_type: "task".into(),
                parent_id: full.id.clone(),
                time_scope: Some(scope.clone()),
                ..Default::default()
            },
        )
        .await
        .expect("a commitment");
        let id = made.id.require_stored().expect("stored");
        db.commitments()
            .add_tag(arlesh_core::tasks::model::CommitmentId(id), tag)
            .await
            .expect("a tag");
        arlesh_core::tasks::commitments::update_commitment(
            db,
            arlesh_core::tasks::model::CommitmentId(id),
            UpdateCommitmentRequest {
                verdict,
                archival,
                ..Default::default()
            },
        )
        .await
        .expect("a verdict");
    }

    for status in [ExpectationStatus::Pending, ExpectationStatus::Released] {
        let made = arlesh_core::tasks::expectations::create_expectation(
            db,
            CreateExpectationRequest {
                title: "Wait".into(),
                parent_type: "task".into(),
                parent_id: full.id.clone(),
                check_every: Some(arlesh_core::tasks::model::DurationSpec {
                    n: 1,
                    kind: "day".into(),
                }),
                ..Default::default()
            },
        )
        .await
        .expect("a wait");
        let id =
            arlesh_core::tasks::model::ExpectationId(made.id.require_stored().expect("stored"));
        db.expectations().add_tag(id, tag).await.expect("a tag");
        arlesh_core::tasks::expectations::update_expectation(
            db,
            id,
            UpdateExpectationRequest {
                status: Some(status),
                ..Default::default()
            },
        )
        .await
        .expect("a status");
    }

    db.infos()
        .create(CreateInfoRequest {
            id: None,
            body: "Info".into(),
            details: Some("More".into()),
            parent_type: "task".into(),
            parent_id: full_id.0.into(),
            position: 0,
        })
        .await
        .expect("an info");

    flow(db, project, InstanceType::Goal).await;
    flow(db, project, InstanceType::Commitment).await;
}

/// A Flow under `project` with template items of every kind it holds, cycles, a dependency and a
/// started instance.
async fn flow(db: &mut Db<Transactional>, project: RowId, instance_type: InstanceType) {
    let made = db
        .flows()
        .create(CreateFlowRequest {
            title: "Flow".into(),
            instance_type: Some(instance_type),
            parent_type: "project".into(),
            parent_id: project,
            flow_duration_n: Some(1),
            flow_duration_kind: Some("week".into()),
            ..Default::default()
        })
        .await
        .expect("a flow");
    let item = |title: &str| CreateFlowItemRequest {
        id: None,
        flow_id: made.id,
        title: title.into(),
        parent_type: "flow".into(),
        parent_id: made.id,
    };
    let holds_goals = instance_type != InstanceType::Commitment;
    if holds_goals {
        db.flows()
            .create_goal(item("Goal item"))
            .await
            .expect("a goal item");
        let first = db
            .flows()
            .create_task(item("First"))
            .await
            .expect("an item");
        let second = db
            .flows()
            .create_task(item("Second"))
            .await
            .expect("an item");
        db.flows()
            .add_dependency(
                made.id,
                FlowItemType::FlowTask,
                second.id,
                FlowItemType::FlowTask,
                first.id,
            )
            .await
            .expect("a dependency");
        db.flows()
            .set_cycles(
                made.id,
                FlowItemType::FlowTask,
                first.id,
                &[FlowCycleInput {
                    scope_kind: Some("day".into()),
                    scope_index: Some(2),
                    plan_kind: None,
                    plan_start: None,
                    plan_end: None,
                }],
            )
            .await
            .expect("cycles");
    }
    db.flows()
        .create_commitment_item(item("Commitment item"))
        .await
        .expect("a commitment item");
    db.flows()
        .create_expectation_item(item("Wait item"))
        .await
        .expect("a wait item");
    arlesh_core::flows::start(
        db,
        arlesh_core::flows::model::FlowId(made.id),
        StartFlowRequest {
            title: "Started".into(),
            target_type: "project".into(),
            target_id: project,
            anchor_date: now().date(),
        },
    )
    .await
    .expect("an instance");
}

/// `value` without any short id. One is the shortest suffix of a full id that no other node on the
/// board shares, so pasting random ids can lengthen another node's: neither the paste nor what is
/// told ahead of it decides it.
fn without_short_ids(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            map.remove("short_id");
            for held in map.values_mut() {
                *held = without_short_ids(held.take());
            }
        }
        Value::Array(items) => {
            for held in items {
                *held = without_short_ids(held.take());
            }
        }
        _ => {}
    }
    value
}

/// The rows of each collection of `board`, a map entry counting as `[key, value]`.
fn rows_of(board: &Value) -> BTreeMap<&str, Vec<String>> {
    Collection::ALL
        .into_iter()
        .map(|collection| {
            let name = collection.as_str();
            let rows = match &board[name] {
                Value::Array(rows) => rows.iter().map(Value::to_string).collect(),
                Value::Object(map) => map
                    .iter()
                    .map(|(key, value)| json!([key, value]).to_string())
                    .collect(),
                _ => Vec::new(),
            };
            (name, rows)
        })
        .collect()
}

/// `rows` without what [`ALLOWED`] lets differ, in one order.
fn comparable(collection: &str, rows: &[String]) -> Vec<String> {
    let mut out: Vec<String> = rows
        .iter()
        .map(|row| {
            let mut value: Value = serde_json::from_str(row).expect("a row");
            for (_, field, _) in ALLOWED.iter().filter(|(of, ..)| *of == collection) {
                let object = match value.is_array() {
                    true => value[1].as_object_mut(),
                    false => value.as_object_mut(),
                };
                if let Some(object) = object {
                    object.remove(*field);
                }
            }
            value.to_string()
        })
        .collect();
    out.sort();
    out
}

/// Where the filled Project is pasted.
#[derive(Clone, Copy)]
enum Onto {
    AnotherProject,
    Itself,
    /// With a second Project pasted first, into the filled one, which is then pasted into itself.
    ItselfAfterAnother,
}

#[tokio::test]
async fn what_is_told_ahead_is_what_the_write_makes() {
    assert_told_as_made(Onto::AnotherProject).await;
}

/// A copy pasted into what it copies is told, and made, from the subtree as it stood.
#[tokio::test]
async fn several_copies_landing_in_one_of_them_are_told_as_they_are_made() {
    assert_told_as_made(Onto::ItselfAfterAnother).await;
}

#[tokio::test]
async fn what_is_told_ahead_of_a_paste_onto_itself_is_what_the_write_makes() {
    assert_told_as_made(Onto::Itself).await;
}

async fn assert_told_as_made(onto: Onto) {
    let factory = replica::open_memory().await.expect("a database");
    let (project, target, outside) = {
        let mut db = factory.begin().await.expect("a session");
        let aspect = db
            .domains()
            .list(Some(DomainSubtype::Aspect))
            .await
            .expect("aspects")[0]
            .id;
        let project = domain(&mut db, DomainSubtype::Project, aspect).await;
        let target = domain(&mut db, DomainSubtype::Project, aspect).await;
        let outside = domain(&mut db, DomainSubtype::Project, aspect).await;
        fill(&mut db, project, outside).await;
        db.commit().await.expect("committed");
        match onto {
            Onto::AnotherProject => (project, target, outside),
            Onto::Itself | Onto::ItselfAfterAnother => (project, project, outside),
        }
    };
    let before = load(&factory).await;
    let pasted = |id: RowId, position: i64| {
        json!({
            "op": "duplicate", "kind": "project", "id": id,
            "parent_kind": "project", "parent_id": target, "position": position,
        })
    };
    let steps = Value::Array(match onto {
        Onto::ItselfAfterAnother => vec![pasted(outside, 2), pasted(project, 3)],
        Onto::AnotherProject | Onto::Itself => vec![pasted(project, 3)],
    });
    let seed: RowId = "01890000-0000-7000-8000-0000000000aa"
        .parse()
        .expect("a seed");

    let told = copied(&json!(["paste", steps]), seed, &before).expect("copies");
    {
        let mut db = factory.begin().await.expect("a session");
        let steps = serde_json::from_value(steps).expect("steps");
        let paste = with_seed(
            seed,
            gestures::run(&mut db, GestureName::Paste, steps, now()),
        );
        tokio::time::timeout(std::time::Duration::from_secs(20), paste)
            .await
            .expect("the paste ends")
            .expect("a paste");
        db.commit().await.expect("committed");
    }
    let after = load(&factory).await;

    let before = without_short_ids(serde_json::to_value(&before).expect("a board"));
    let after = without_short_ids(serde_json::to_value(&after).expect("a board"));
    let (old, new) = (rows_of(&before), rows_of(&after));
    let predicted = without_short_ids(Value::Object(told.added));
    let predicted = rows_of(&predicted);
    let mut differences = Vec::new();
    for (collection, rows) in &new {
        let mut left = old[collection].clone();
        let made: Vec<String> = rows
            .iter()
            .filter(|row| match left.iter().position(|old| old == *row) {
                Some(at) => {
                    left.swap_remove(at);
                    false
                }
                None => true,
            })
            .filter(|row| !is_derived(row))
            .cloned()
            .collect();
        if LEFT_TO_THE_BOARD.iter().any(|(left, _)| left == collection) {
            continue;
        }
        let made = comparable(collection, &made);
        // A collection the fixture never reaches would hold nothing to anything.
        if !matches!(
            Collection::from_name(collection).map(part),
            Some(Part::Nothing)
        ) && made.is_empty()
        {
            differences.push(format!("== {collection}: the fixture copies nothing of it"));
        }
        let predicted = comparable(collection, &predicted[collection]);
        let missing: Vec<&String> = made.iter().filter(|row| !predicted.contains(row)).collect();
        let extra: Vec<&String> = predicted.iter().filter(|row| !made.contains(row)).collect();
        if !missing.is_empty() || !extra.is_empty() {
            differences.push(format!(
                "== {collection}\n made: {missing:#?}\n told: {extra:#?}"
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
