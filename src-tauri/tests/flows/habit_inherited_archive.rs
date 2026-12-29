//! An archived Habit, or an archived Project over a live one, read with inherited Archival (rulings
//! of 2026-12-28): an unfinished occurrence of an archived Habit is archived in its own right, In
//! Progress or not ("Archive it, unless done"), while a child Task added to it that is In Progress
//! stays live with what lies beneath it. Under an archived Project an occurrence inherits like any
//! item, the In Progress exception included.

use crate::helpers;
use arlesh_core::filters::{
    facts::{forest, narrow},
    list,
    model::{BoardFilter, Preset},
};
use arlesh_core::mindmap::rules::changes::{diff, Collection};
use arlesh_lib::commands::flows as flow_commands;
use arlesh_lib::commands::tasks as task_commands;
use arlesh_lib::domains::model::{
    CreateDomainRequest, DomainSubtype, ProjectStatus, UpdateDomainRequest,
};
use arlesh_lib::flows::model::{
    ClockKind, CreateFlowRequest, Flow, InstanceType, MissPolicy, SetRecurrenceRequest,
};
use arlesh_lib::mindmap::{self, model::MindmapLoad};
use arlesh_lib::nodes::id::{NodeId, RowId};
use arlesh_lib::nodes::key::{no_cycle, OccurrenceKey, TemplateItem, TemplateKind};
use arlesh_lib::scopes::{key::ScopeKey, model::ScopeKind};
use arlesh_lib::tasks::lifecycle::Archival;
use arlesh_lib::tasks::model::{Status, TaskArchival, TaskId, TaskStatus, UpdateTaskRequest};
use tauri::Manager;

type App = tauri::App<tauri::test::MockRuntime>;

/// Thursday of the week 2026-01-18..24.
const PRESSED: &str = "2026-01-22T10:00:00";

fn now() -> chrono::NaiveDateTime {
    chrono::NaiveDateTime::parse_from_str(PRESSED, "%Y-%m-%dT%H:%M:%S").unwrap()
}

fn week_of(date: &str) -> ScopeKey {
    let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    arlesh_lib::scopes::model::Scope::containing(ScopeKind::Week, date)
        .unwrap()
        .id
}

fn current(flow: &Flow) -> OccurrenceKey {
    OccurrenceKey {
        item: TemplateItem {
            item_type: TemplateKind::FlowRoot,
            item_id: flow.id,
        },
        iteration: week_of("2026-01-18"),
        cycle: no_cycle(),
    }
}

/// A weekly Task Habit under `parent`, started in the week of 2026-01-04.
async fn weekly_habit(app: &App, parent_type: &str, parent_id: RowId) -> Flow {
    let flow = flow_commands::create_flow(
        app.state(),
        CreateFlowRequest {
            title: "Sleep by midnight".into(),
            instance_type: Some(InstanceType::Task),
            parent_type: parent_type.into(),
            parent_id,
            flow_duration_n: Some(1),
            flow_duration_kind: Some("week".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    flow_commands::set_flow_recurrence(
        app.state(),
        flow.id,
        SetRecurrenceRequest {
            start_scope_id: week_of("2026-01-04"),
            gap_n: None,
            gap_kind: None,
            end_scope_id: None,
            clock: ClockKind::Window,
            miss_policy: Some(MissPolicy::Archive),
            cooldown_n: None,
            cooldown_kind: None,
        },
    )
    .await
    .unwrap();
    flow
}

async fn board(pool: &sqlx::SqlitePool) -> MindmapLoad {
    let mut db = helpers::session_factory(pool).begin().await.unwrap();
    let load = mindmap::board(&mut db, now(), Default::default())
        .await
        .unwrap();
    db.commit().await.unwrap();
    load
}

/// A Task added by hand beneath the Habit's current occurrence.
async fn added_child(pool: &sqlx::SqlitePool, flow: &Flow, change: UpdateTaskRequest) -> NodeId {
    let mut db = helpers::session_factory(pool).begin().await.unwrap();
    let child = arlesh_lib::flows::create_instance_child(
        &mut db,
        &current(flow),
        "task",
        "charge the phone".into(),
    )
    .await
    .unwrap();
    let id = NodeId::from(child.node_id);
    arlesh_lib::tasks::update_task(&mut db, TaskId(id.require_stored().unwrap()), change)
        .await
        .unwrap();
    db.commit().await.unwrap();
    id
}

fn doing() -> UpdateTaskRequest {
    UpdateTaskRequest {
        status: Some(Status::Ordinary(TaskStatus::InProgress)),
        ..Default::default()
    }
}

async fn block(pool: &sqlx::SqlitePool, id: &NodeId) {
    helpers::session_factory(pool)
        .connect()
        .await
        .unwrap()
        .block_reasons()
        .set("task", id.require_stored().unwrap(), &["no charger".into()])
        .await
        .unwrap();
}

fn backlogged() -> UpdateTaskRequest {
    UpdateTaskRequest {
        archival: Some(TaskArchival::Backlog),
        ..Default::default()
    }
}

async fn start(app: &App, occurrence: &NodeId) {
    task_commands::update_task(app.state(), occurrence.clone(), doing(), None)
        .await
        .unwrap();
}

fn archived(load: &MindmapLoad, id: &NodeId) -> bool {
    load.lifecycles.iter().any(|entry| {
        entry.node_type == "task" && entry.node_id == *id && entry.archival == Archival::Archived
    })
}

/// Which of `ids` the List View keeps under its Unblock option, or under Backlog.
fn kept(load: &MindmapLoad, ids: &[&NodeId], unblock: bool) -> Vec<bool> {
    let filter = if unblock {
        BoardFilter {
            unblock: true,
            ..BoardFilter::preset(Preset::All)
        }
    } else {
        BoardFilter::preset(Preset::Backlog)
    };
    let kept = list::kept_ids_in_forest(&forest(load), &filter);
    ids.iter()
        .map(|id| kept.contains(&format!("task-{id}")))
        .collect()
}

/// A live Project under the seeded Aspect.
async fn project(pool: &sqlx::SqlitePool) -> RowId {
    helpers::session_factory(pool)
        .connect()
        .await
        .unwrap()
        .domains()
        .create(CreateDomainRequest {
            id: None,
            title: "Shelf".into(),
            description: None,
            subtype: DomainSubtype::Project,
            parent_id: Some(helpers::seeded(1)),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn an_archived_habit_archives_a_started_occurrence_but_not_the_work_added_to_it() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, "aspect", helpers::seeded(1)).await;
    let occurrence = NodeId::Derived(current(&flow).id());
    let idle_blocked = added_child(&pool, &flow, UpdateTaskRequest::default()).await;
    block(&pool, &idle_blocked).await;
    let idle_backlogged = added_child(&pool, &flow, backlogged()).await;
    let working = added_child(&pool, &flow, doing()).await;
    start(&app, &occurrence).await;

    let before = board(&pool).await;
    assert!(!archived(&before, &occurrence));
    assert_eq!(kept(&before, &[&idle_blocked], true), [true]);
    assert_eq!(kept(&before, &[&idle_backlogged], false), [true]);

    flow_commands::fork_flow(app.state(), flow.id, now())
        .await
        .unwrap();
    let load = board(&pool).await;

    assert!(archived(&load, &occurrence), "In Progress or not");
    assert!(archived(&load, &idle_blocked));
    assert!(archived(&load, &idle_backlogged));
    assert!(!archived(&load, &working));
    assert_eq!(kept(&load, &[&idle_blocked, &occurrence], true), [false; 2]);
    assert_eq!(kept(&load, &[&idle_backlogged], false), [false]);
}

#[tokio::test]
async fn an_occurrence_under_an_archived_project_inherits_it_unless_in_progress() {
    for started in [false, true] {
        let pool = helpers::test_pool().await;
        let app = helpers::command_host(&pool);
        let project = project(&pool).await;
        let flow = weekly_habit(&app, "project", project).await;
        let occurrence = NodeId::Derived(current(&flow).id());
        let child = added_child(&pool, &flow, UpdateTaskRequest::default()).await;
        if started {
            start(&app, &occurrence).await;
        }

        helpers::session_factory(&pool)
            .connect()
            .await
            .unwrap()
            .domains()
            .update(
                project.into(),
                UpdateDomainRequest {
                    status: Some(ProjectStatus::Archived),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let load = board(&pool).await;

        assert_eq!(archived(&load, &occurrence), !started);
        assert_eq!(archived(&load, &child), !started);
    }
}

/// How the Habit's own Flow node reads: `None` when the board gives it no reading of its own.
fn habit_node(load: &MindmapLoad, flow: &Flow) -> Option<Archival> {
    load.lifecycles
        .iter()
        .find(|entry| entry.node_type == "flow" && entry.node_id == NodeId::Stored(flow.id))
        .map(|entry| entry.archival)
}

/// A live Project or Domain under the seeded Aspect.
async fn container(pool: &sqlx::SqlitePool, subtype: DomainSubtype) -> RowId {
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
            parent_id: Some(helpers::seeded(1)),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .unwrap()
        .id
}

async fn put(pool: &sqlx::SqlitePool, container: RowId, status: Option<ProjectStatus>) {
    helpers::session_factory(pool)
        .connect()
        .await
        .unwrap()
        .domains()
        .update(
            container.into(),
            UpdateDomainRequest {
                status,
                ..Default::default()
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn a_habit_under_an_archived_project_or_domain_reads_archived_until_it_is_unarchived() {
    for (subtype, parent_type) in [
        (DomainSubtype::Project, "project"),
        (DomainSubtype::Domain, "domain"),
    ] {
        let pool = helpers::test_pool().await;
        let app = helpers::command_host(&pool);
        let shelf = container(&pool, subtype).await;
        let flow = weekly_habit(&app, parent_type, shelf).await;
        let live = board(&pool).await;
        assert_eq!(habit_node(&live, &flow), None);

        put(&pool, shelf, Some(ProjectStatus::Archived)).await;
        let shelved = board(&pool).await;
        assert_eq!(habit_node(&shelved, &flow), Some(Archival::Archived));
        let stored = shelved.flows.iter().find(|row| row.id == flow.id).unwrap();
        assert_eq!(stored.archived_on, None, "nothing is written to the Habit");

        let key = format!("flow-{}", flow.id);
        let changes = diff(&live, &shelved).unwrap();
        let lifecycles = &changes.by_collection[&Collection::Lifecycles];
        assert!(lifecycles.set.iter().any(|(set, _)| *set == key));

        put(&pool, shelf, Some(ProjectStatus::Active)).await;
        let restored = board(&pool).await;
        assert_eq!(habit_node(&restored, &flow), None);
        let changes = diff(&shelved, &restored).unwrap();
        assert!(changes.by_collection[&Collection::Lifecycles]
            .del
            .contains(&key));
    }
}

#[tokio::test]
async fn a_plain_flow_under_an_archived_project_is_left_as_it_was() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let shelf = container(&pool, DomainSubtype::Project).await;
    let flow = flow_commands::create_flow(
        app.state(),
        CreateFlowRequest {
            title: "Pack".into(),
            instance_type: Some(InstanceType::Task),
            parent_type: "project".into(),
            parent_id: shelf,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    put(&pool, shelf, Some(ProjectStatus::Archived)).await;

    assert_eq!(habit_node(&board(&pool).await, &flow), None);
}

#[tokio::test]
async fn a_filtered_board_keeps_the_reading_of_a_habit_it_still_carries() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let shelf = container(&pool, DomainSubtype::Project).await;
    let flow = weekly_habit(&app, "project", shelf).await;
    put(&pool, shelf, Some(ProjectStatus::Archived)).await;

    let mut load = board(&pool).await;
    narrow(&mut load, &BoardFilter::preset(Preset::Plan));

    assert!(load.flows.iter().any(|row| row.id == flow.id));
    assert_eq!(habit_node(&load, &flow), Some(Archival::Archived));
}
