//! Inherited Archival (ruled by the user, 2026-12-28): an archived Project or Domain archives what
//! it holds, exactly as a Task or Commitment archived by hand does, and a Task reading In Progress
//! (Doing, if Agentic) stays live with everything beneath it unless it is archived by hand itself.

use crate::helpers;
use arlesh_core::push::{model::Channel, rules};
use arlesh_lib::{
    domains::model::{CreateDomainRequest, DomainSubtype, ProjectStatus, UpdateDomainRequest},
    mindmap::{self, model::MindmapLoad},
    nodes::id::{NodeId, RowId},
    scopes::model::{Scope, ScopeKind},
    tasks::{
        create_expectation, create_task,
        lifecycle::Archival,
        model::{
            AgenticStatus, CreateExpectationRequest, CreateTaskRequest, Status, TaskAgentic,
            TaskArchival, TaskId, TaskStatus, TimeScope, UpdateTaskRequest,
        },
        update_task,
    },
};
use chrono::NaiveDateTime;

const NOW: &str = "2026-07-10T12:00:00";

async fn container(pool: &sqlx::SqlitePool, subtype: DomainSubtype, parent: RowId) -> RowId {
    helpers::session_factory(pool)
        .connect()
        .await
        .unwrap()
        .domains()
        .create(CreateDomainRequest {
            id: None,
            title: "Shelf".into(),
            description: None,
            subtype,
            parent_id: Some(parent),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .unwrap()
        .id
}

async fn aspect(pool: &sqlx::SqlitePool) -> RowId {
    sqlx::query_scalar("SELECT id FROM domains WHERE title = 'Growth' AND subtype = 'aspect'")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn set_container(pool: &sqlx::SqlitePool, id: RowId, status: ProjectStatus) {
    helpers::session_factory(pool)
        .connect()
        .await
        .unwrap()
        .domains()
        .update(
            id.into(),
            UpdateDomainRequest {
                status: Some(status),
                ..UpdateDomainRequest::default()
            },
        )
        .await
        .unwrap();
}

async fn task_with(pool: &sqlx::SqlitePool, request: CreateTaskRequest) -> RowId {
    let mut db = helpers::session_factory(pool).begin().await.unwrap();
    let created = create_task(&mut db, request).await.unwrap();
    db.commit().await.unwrap();
    created.id.require_stored().unwrap()
}

/// A Task holding the database status spelling `status` under `parent`; an agentic spelling makes
/// it Agentic.
async fn task(pool: &sqlx::SqlitePool, parent_type: &str, parent: RowId, status: &str) -> RowId {
    let agentic = matches!(
        status,
        "agentic_todo" | "on_agent" | "doing" | "agentic_done"
    );
    let id = task_with(
        pool,
        CreateTaskRequest {
            title: status.into(),
            parent_type: parent_type.into(),
            parent_id: parent.into(),
            agentic: agentic.then_some(TaskAgentic::Yes),
            ..Default::default()
        },
    )
    .await;
    sqlx::query("UPDATE tasks SET status = ? WHERE id = ?")
        .bind(status)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn question(pool: &sqlx::SqlitePool, task_id: RowId) -> RowId {
    let mut db = helpers::session_factory(pool).begin().await.unwrap();
    let created = create_expectation(
        &mut db,
        CreateExpectationRequest {
            title: "Which one?".into(),
            parent_type: "task".into(),
            parent_id: task_id.into(),
            agentic: true,
            question: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
    created.id.require_stored().unwrap()
}

async fn archive_by_hand(pool: &sqlx::SqlitePool, id: RowId) {
    let mut db = helpers::session_factory(pool).begin().await.unwrap();
    update_task(
        &mut db,
        TaskId(id),
        UpdateTaskRequest {
            archival: Some(TaskArchival::Archived),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
}

fn today() -> TimeScope {
    let date = chrono::NaiveDate::from_ymd_opt(2026, 7, 10).unwrap();
    let scope = Scope::containing(ScopeKind::Day, date).unwrap();
    TimeScope {
        start_id: scope.id,
        end_id: scope.id,
        duration: None,
    }
}

async fn board(pool: &sqlx::SqlitePool) -> MindmapLoad {
    let now = NaiveDateTime::parse_from_str(NOW, "%Y-%m-%dT%H:%M:%S").unwrap();
    let mut db = helpers::session_factory(pool).begin().await.unwrap();
    let load = mindmap::board(&mut db, now, Default::default())
        .await
        .unwrap();
    db.commit().await.unwrap();
    load
}

fn archived(load: &MindmapLoad, id: RowId) -> bool {
    load.lifecycles.iter().any(|entry| {
        entry.node_type == "task"
            && entry.node_id == NodeId::Stored(id)
            && entry.archival == Archival::Archived
    })
}

fn status(load: &MindmapLoad, id: RowId) -> Status {
    load.tasks
        .iter()
        .find(|task| task.id == NodeId::Stored(id))
        .unwrap()
        .status
}

/// An archived container of each subtype, one nested inside, holds one Task per status; the two
/// working ones and what is beneath them stay live.
#[tokio::test]
async fn an_archived_project_or_domain_archives_all_but_the_work_in_progress() {
    for subtype_of in [|| DomainSubtype::Project, || DomainSubtype::Domain] {
        let subtype = format!("{:?}", subtype_of());
        let pool = helpers::test_pool().await;
        let shelf = container(&pool, subtype_of(), aspect(&pool).await).await;
        let inner = container(&pool, subtype_of(), shelf).await;
        let mut put_away = Vec::new();
        let mut live = Vec::new();
        for parent in [shelf, inner] {
            for spelled in [
                "todo",
                "started",
                "done",
                "agentic_todo",
                "on_agent",
                "agentic_done",
            ] {
                let top = task(&pool, "project", parent, spelled).await;
                put_away.push(top);
                put_away.push(task(&pool, "task", top, "todo").await);
            }
            for spelled in ["in_progress", "doing"] {
                let top = task(&pool, "project", parent, spelled).await;
                let child = task(&pool, "task", top, "todo").await;
                live.extend([top, child, task(&pool, "task", child, "done").await]);
            }
        }
        let outside = task(&pool, "project", aspect(&pool).await, "todo").await;

        set_container(&pool, shelf, ProjectStatus::Archived).await;
        let load = board(&pool).await;
        for id in &put_away {
            assert!(archived(&load, *id), "{subtype}: {:?}", status(&load, *id));
        }
        for id in live.iter().chain([&outside]) {
            assert!(!archived(&load, *id), "{subtype}: {:?}", status(&load, *id));
        }

        set_container(&pool, shelf, ProjectStatus::Active).await;
        let back = board(&pool).await;
        assert!(put_away.iter().all(|id| !archived(&back, *id)), "{subtype}");
    }
}

#[tokio::test]
async fn the_exception_holds_beneath_a_hand_archive_and_not_for_the_hand_archived_task_itself() {
    let pool = helpers::test_pool().await;
    let home = aspect(&pool).await;
    let project = container(&pool, DomainSubtype::Project, home).await;
    let by_hand = task(&pool, "project", project, "in_progress").await;
    let idle = task(&pool, "task", by_hand, "todo").await;
    let working = task(&pool, "task", by_hand, "in_progress").await;
    let step = task(&pool, "task", working, "todo").await;
    let shelved_step = task(&pool, "task", step, "todo").await;
    let beneath_shelved = task(&pool, "task", shelved_step, "todo").await;

    archive_by_hand(&pool, by_hand).await;
    archive_by_hand(&pool, shelved_step).await;
    let load = board(&pool).await;

    assert!(
        archived(&load, by_hand),
        "archived on itself, whatever its status"
    );
    assert!(archived(&load, idle));
    assert!(!archived(&load, working));
    assert!(!archived(&load, step));
    assert!(
        archived(&load, shelved_step),
        "another source below starts again"
    );
    assert!(archived(&load, beneath_shelved));
}

#[tokio::test]
async fn the_exception_holds_beneath_a_commitment_archived_by_hand() {
    let pool = helpers::test_pool().await;
    let project = container(&pool, DomainSubtype::Project, aspect(&pool).await).await;
    let commitment: RowId = {
        let mut db = helpers::session_factory(&pool).begin().await.unwrap();
        let created = arlesh_lib::tasks::create_commitment(
            &mut db,
            arlesh_lib::tasks::model::CreateCommitmentRequest {
                title: "Asleep".into(),
                parent_type: "project".into(),
                parent_id: project.into(),
                time_scope: Some(today()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        db.commit().await.unwrap();
        created.id.require_stored().unwrap()
    };
    let idle = task(&pool, "commitment", commitment, "todo").await;
    let working = task(&pool, "commitment", commitment, "in_progress").await;
    sqlx::query("UPDATE commitments SET archival = 'archived' WHERE id = ?")
        .bind(commitment)
        .execute(&pool)
        .await
        .unwrap();

    let load = board(&pool).await;

    assert!(archived(&load, idle));
    assert!(!archived(&load, working));
}

/// The status read is the one the board shows: a parent raised by a child, and a Compound Task,
/// keep the status they had before the container was archived.
#[tokio::test]
async fn derived_statuses_are_settled_before_archival_is_inherited() {
    let pool = helpers::test_pool().await;
    let project = container(&pool, DomainSubtype::Project, aspect(&pool).await).await;
    let raised = task(&pool, "project", project, "todo").await;
    let child = task(&pool, "task", raised, "in_progress").await;
    let compound = task(&pool, "project", project, "todo").await;
    sqlx::query("UPDATE tasks SET compound = 1 WHERE id = ?")
        .bind(compound)
        .execute(&pool)
        .await
        .unwrap();
    let finished = task(&pool, "task", compound, "done").await;
    let open = task(&pool, "task", compound, "todo").await;
    let before = board(&pool).await;

    set_container(&pool, project, ProjectStatus::Archived).await;
    let load = board(&pool).await;

    assert_eq!(
        status(&load, raised),
        Status::Ordinary(TaskStatus::InProgress)
    );
    assert!(!archived(&load, raised));
    assert!(!archived(&load, child));
    assert_eq!(status(&load, compound), status(&before, compound));
    for id in [compound, finished, open] {
        assert!(archived(&load, id));
    }
}

#[tokio::test]
async fn an_archived_task_leaves_both_agent_counts_and_keeps_its_question_unpushed() {
    let pool = helpers::test_pool().await;
    let project = container(&pool, DomainSubtype::Project, aspect(&pool).await).await;
    let shelved = task(&pool, "project", project, "on_agent").await;
    question(&pool, shelved).await;
    let working = task(&pool, "project", project, "in_progress").await;
    let live = task(&pool, "task", working, "on_agent").await;
    question(&pool, live).await;
    task(&pool, "project", project, "on_agent").await;
    task(&pool, "task", working, "on_agent").await;

    set_container(&pool, project, ProjectStatus::Archived).await;
    let load = board(&pool).await;

    for id in [shelved, live] {
        assert_eq!(status(&load, id), Status::Agentic(AgenticStatus::Review));
        assert!(load.facts[&format!("task-{id}")].open_question.is_some());
    }
    let activity = load.agent_activity.as_ref().unwrap();
    assert_eq!(activity.review, 1);
    assert_eq!(
        activity.on_agent, 1,
        "only the one beneath the work in progress"
    );
    let told: Vec<_> = rules::observe(&load, false)
        .facts
        .into_iter()
        .filter(|fact| fact.channel == Channel::AgentQuestion)
        .map(|fact| fact.task)
        .collect();
    assert_eq!(told, vec![Some(format!("task-{live}"))]);
}
