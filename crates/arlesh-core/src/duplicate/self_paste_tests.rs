//! A copy pasted onto itself or into what it copies: it takes the subtree as it stood before the
//! paste, once. Every paste runs under a timeout, since the fault these guard against is a walk
//! that never ends.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{json, Value};

use crate::{
    database::{
        open::{open, OpenMode},
        session::{Db, SessionFactory, Transactional},
    },
    domains::model::{CreateDomainRequest, DomainSubtype},
    flows::model::{
        CreateFlowItemRequest, CreateFlowRequest, FlowCycleInput, FlowItemType, InstanceType,
    },
    nodes::{gestures::steps, id::RowId},
    tasks::model::CreateTaskRequest,
};

static NEXT_DIRECTORY: AtomicU32 = AtomicU32::new(0);

async fn session() -> (SessionFactory, Db<Transactional>) {
    let directory = std::env::temp_dir().join(format!(
        "arlesh-self-paste-test-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    let factory = open(
        &directory.join("arlesh.db"),
        OpenMode::Write {
            client: "test".parse().expect("a client"),
            force: false,
        },
    )
    .await
    .expect("a database");
    let db = factory.begin().await.expect("a session");
    (factory, db)
}

async fn project(db: &mut Db<Transactional>, title: &str, parent: Option<RowId>) -> RowId {
    let parent = match parent {
        Some(parent) => parent,
        None => {
            db.domains()
                .list(Some(DomainSubtype::Aspect))
                .await
                .expect("aspects")[0]
                .id
        }
    };
    db.domains()
        .create(CreateDomainRequest {
            id: None,
            title: title.to_owned(),
            description: None,
            subtype: DomainSubtype::Project,
            parent_id: Some(parent),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .expect("a project")
        .id
}

async fn task(
    db: &mut Db<Transactional>,
    title: &str,
    parent_type: &str,
    parent_id: RowId,
) -> RowId {
    crate::tasks::create_task(
        db,
        CreateTaskRequest {
            title: title.to_owned(),
            parent_type: parent_type.to_owned(),
            parent_id: parent_id.into(),
            ..Default::default()
        },
    )
    .await
    .expect("a task")
    .id
    .require_stored()
    .expect("stored")
}

/// `A > a1 > a2` and `B`, under a Project.
struct Tree {
    project: RowId,
    a: RowId,
    a1: RowId,
    a2: RowId,
    b: RowId,
}

async fn tree(db: &mut Db<Transactional>) -> Tree {
    let project = project(db, "P", None).await;
    let a = task(db, "A", "project", project).await;
    let a1 = task(db, "a1", "task", a).await;
    let a2 = task(db, "a2", "task", a1).await;
    let b = task(db, "B", "project", project).await;
    Tree {
        project,
        a,
        a1,
        a2,
        b,
    }
}

fn duplicate(kind: &str, id: RowId, parent_kind: &str, parent_id: RowId) -> Value {
    json!({
        "op": "duplicate", "kind": kind, "id": id,
        "parent_kind": parent_kind, "parent_id": parent_id, "position": 1,
    })
}

/// Runs the paste gesture `steps`, answering each step's new id.
async fn paste(db: &mut Db<Transactional>, pasted: Vec<Value>) -> Vec<RowId> {
    let pasted = serde_json::from_value(Value::Array(pasted)).expect("steps");
    let now = chrono::Local::now().naive_local();
    tokio::time::timeout(Duration::from_secs(10), steps::run(db, pasted, now))
        .await
        .expect("the paste ends")
        .expect("pasted")
        .iter()
        .map(|answer| {
            serde_json::from_value::<String>(answer["id"].clone())
                .expect("an id")
                .parse()
                .expect("a row id")
        })
        .collect()
}

/// What hangs under the Task `id`, as nested titles: `a1(a2)`.
async fn shape(db: &mut Db<Transactional>, parent_type: &str, id: RowId) -> String {
    let mut held = Vec::new();
    for child in db
        .tasks()
        .child_ids(parent_type, id)
        .await
        .expect("children")
    {
        let title = db
            .tasks()
            .get(crate::tasks::model::TaskId(child))
            .await
            .expect("a task")
            .title;
        let beneath = Box::pin(shape(db, "task", child)).await;
        held.push(match beneath.is_empty() {
            true => title,
            false => format!("{title}({beneath})"),
        });
    }
    held.sort();
    held.join(" ")
}

#[tokio::test]
async fn a_task_pasted_onto_itself_holds_one_copy_of_what_it_held() {
    let (_factory, mut db) = session().await;
    let tree = tree(&mut db).await;

    paste(&mut db, vec![duplicate("task", tree.a, "task", tree.a)]).await;

    assert_eq!(shape(&mut db, "task", tree.a).await, "A(a1(a2)) a1(a2)");
}

#[tokio::test]
async fn a_task_pasted_onto_its_grandchild_is_copied_as_it_stood() {
    let (_factory, mut db) = session().await;
    let tree = tree(&mut db).await;

    paste(&mut db, vec![duplicate("task", tree.a, "task", tree.a2)]).await;

    assert_eq!(shape(&mut db, "task", tree.a).await, "a1(a2(A(a1(a2))))");
}

#[tokio::test]
async fn several_nodes_pasted_into_one_of_them_are_each_copied_as_they_stood() {
    let (_factory, mut db) = session().await;
    let tree = tree(&mut db).await;

    // B lands inside A first, so A's walk would meet B's copy.
    paste(
        &mut db,
        vec![
            duplicate("task", tree.b, "task", tree.a1),
            duplicate("task", tree.a, "task", tree.a1),
        ],
    )
    .await;

    assert_eq!(shape(&mut db, "task", tree.a).await, "a1(A(a1(a2)) B a2)");
}

#[tokio::test]
async fn a_copy_made_by_an_earlier_gesture_is_copied_like_any_node() {
    let (_factory, mut db) = session().await;
    let tree = tree(&mut db).await;
    paste(&mut db, vec![duplicate("task", tree.a2, "task", tree.a2)]).await;

    paste(&mut db, vec![duplicate("task", tree.a1, "task", tree.b)]).await;

    assert_eq!(shape(&mut db, "task", tree.b).await, "a1(a2(a2))");
}

#[tokio::test]
async fn a_project_pasted_into_itself_holds_one_copy_of_what_it_held() {
    let (_factory, mut db) = session().await;
    let tree = tree(&mut db).await;
    let inner = project(&mut db, "Inner", Some(tree.project)).await;

    let made = paste(
        &mut db,
        vec![duplicate("project", tree.project, "project", inner)],
    )
    .await;

    assert_eq!(shape(&mut db, "project", made[0]).await, "A(a1(a2)) B");
    let copied_inner = db
        .domains()
        .child_ids(crate::domains::model::DomainId(made[0]))
        .await
        .expect("domains");
    assert_eq!(copied_inner.len(), 1);
    assert!(db
        .domains()
        .child_ids(crate::domains::model::DomainId(copied_inner[0]))
        .await
        .expect("domains")
        .is_empty());
}

/// A Task Flow under `project` holding the items `step > under`, `under` waiting on `step` and
/// carrying a cycle pair.
async fn flow(db: &mut Db<Transactional>, project: RowId) -> (RowId, RowId, RowId) {
    let made = db
        .flows()
        .create(CreateFlowRequest {
            title: "Flow".to_owned(),
            instance_type: Some(InstanceType::Task),
            parent_type: "project".to_owned(),
            parent_id: project,
            flow_duration_n: Some(1),
            flow_duration_kind: Some("week".to_owned()),
            ..Default::default()
        })
        .await
        .expect("a flow");
    let item = |title: &str, parent_type: &str, parent_id: RowId| CreateFlowItemRequest {
        id: None,
        flow_id: made.id,
        title: title.to_owned(),
        parent_type: parent_type.to_owned(),
        parent_id,
    };
    let step = db
        .flows()
        .create_task(item("step", "flow", made.id))
        .await
        .expect("an item");
    let under = db
        .flows()
        .create_task(item("under", "flow_task", step.id))
        .await
        .expect("an item");
    db.flows()
        .add_dependency(
            made.id,
            FlowItemType::FlowTask,
            under.id,
            FlowItemType::FlowTask,
            step.id,
        )
        .await
        .expect("a dependency");
    db.flows()
        .set_cycles(
            made.id,
            FlowItemType::FlowTask,
            under.id,
            &[FlowCycleInput {
                scope_kind: Some("day".to_owned()),
                scope_index: Some(2),
                plan_kind: None,
                plan_start: None,
                plan_end: None,
            }],
        )
        .await
        .expect("cycles");
    (made.id, step.id, under.id)
}

/// How many items of `flow` carry each title.
async fn item_titles(db: &mut Db<Transactional>, flow: RowId) -> BTreeMap<String, usize> {
    let mut titles = BTreeMap::new();
    for item in db
        .flows()
        .list_tasks(crate::flows::model::FlowId(flow))
        .await
        .expect("items")
    {
        *titles.entry(item.title).or_insert(0) += 1;
    }
    titles
}

fn titles(step: usize, under: usize) -> BTreeMap<String, usize> {
    BTreeMap::from([("step".to_owned(), step), ("under".to_owned(), under)])
}

#[tokio::test]
async fn a_flow_item_pasted_beneath_itself_is_copied_as_it_stood() {
    let (_factory, mut db) = session().await;
    let project = project(&mut db, "P", None).await;
    let (flow, step, under) = flow(&mut db, project).await;

    paste(
        &mut db,
        vec![duplicate("flow_task", step, "flow_task", under)],
    )
    .await;

    assert_eq!(item_titles(&mut db, flow).await, titles(2, 2));
}

#[tokio::test]
async fn a_flow_copied_after_an_item_was_pasted_into_it_is_copied_as_it_stood() {
    let (_factory, mut db) = session().await;
    let source = project(&mut db, "P", None).await;
    let (flow, step, _) = flow(&mut db, source).await;
    let target = project(&mut db, "Target", None).await;

    let made = paste(
        &mut db,
        vec![
            duplicate("flow_task", step, "flow", flow),
            duplicate("project", source, "project", target),
        ],
    )
    .await;

    let copied = db
        .flows()
        .ids_under(crate::access::model::NodeTable::Domain, made[1])
        .await
        .expect("flows");
    assert_eq!(copied.len(), 1);
    assert_eq!(item_titles(&mut db, copied[0]).await, titles(1, 1));
}

/// A node archived by hand is still archived in its copy, whichever kind it is.
#[tokio::test]
async fn an_archived_task_and_commitment_are_copied_archived() {
    use crate::tasks::model::{
        CommitmentArchival, CommitmentId, CreateCommitmentRequest, TaskArchival, TaskId, TimeScope,
        UpdateCommitmentRequest, UpdateTaskRequest,
    };
    let (_factory, mut db) = session().await;
    let tree = tree(&mut db).await;
    let today = crate::scopes::key::ScopeKey::day(chrono::Local::now().date_naive());
    let commitment = crate::tasks::commitments::create_commitment(
        &mut db,
        CreateCommitmentRequest {
            title: "C".to_owned(),
            parent_type: "task".to_owned(),
            parent_id: tree.a.into(),
            time_scope: Some(TimeScope {
                start_id: today,
                end_id: today,
                duration: None,
            }),
            ..Default::default()
        },
    )
    .await
    .expect("a commitment")
    .id
    .require_stored()
    .expect("stored");
    crate::tasks::commitments::update_commitment(
        &mut db,
        CommitmentId(commitment),
        UpdateCommitmentRequest {
            archival: Some(CommitmentArchival::Archived),
            ..Default::default()
        },
    )
    .await
    .expect("archived");
    crate::tasks::update_task(
        &mut db,
        TaskId(tree.a1),
        UpdateTaskRequest {
            archival: Some(TaskArchival::Archived),
            ..Default::default()
        },
    )
    .await
    .expect("archived");

    let made = paste(&mut db, vec![duplicate("task", tree.a, "task", tree.b)]).await;

    let tasks = db
        .tasks()
        .child_ids("task", made[0])
        .await
        .expect("sub-tasks");
    let task = db.tasks().get(TaskId(tasks[0])).await.expect("a task");
    assert_eq!(task.archival, TaskArchival::Archived);
    let commitments = db
        .commitments()
        .child_ids("task", made[0])
        .await
        .expect("commitments");
    let commitment = db
        .commitments()
        .get(CommitmentId(commitments[0]))
        .await
        .expect("a commitment");
    assert_eq!(commitment.archival, CommitmentArchival::Archived);
}
