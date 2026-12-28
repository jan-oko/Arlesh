//! **Archive & new** archives the original Habit: it reads Archived, its unfinished occurrences with
//! it and whatever hangs on them, while a finished one stays in history — and one undo takes it all
//! back.

use crate::helpers;
use arlesh_lib::commands::flows as flow_commands;
use arlesh_lib::commands::node_gestures;
use arlesh_lib::commands::tasks as task_commands;
use arlesh_lib::commands::undo as undo_commands;
use arlesh_lib::flows::model::{
    ClockKind, CreateFlowRequest, Flow, InstanceType, MissPolicy, SetRecurrenceRequest,
};
use arlesh_lib::mindmap::model::MindmapLoad;
use arlesh_lib::nodes::id::NodeId;
use arlesh_lib::nodes::key::{no_cycle, OccurrenceKey, TemplateItem, TemplateKind};
use arlesh_lib::scopes::{key::ScopeKey, model::ScopeKind};
use arlesh_lib::tasks::lifecycle::Archival;
use arlesh_lib::tasks::model::{Status, TaskStatus, UpdateTaskRequest};
use tauri::Manager;

type App = tauri::App<tauri::test::MockRuntime>;

fn at(instant: &str) -> chrono::NaiveDateTime {
    chrono::NaiveDateTime::parse_from_str(instant, "%Y-%m-%dT%H:%M:%S").unwrap()
}

/// Thursday of the week 2026-01-18..24.
const PRESSED: &str = "2026-01-22T10:00:00";

fn week_of(date: &str) -> ScopeKey {
    let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    arlesh_lib::scopes::model::Scope::containing(ScopeKind::Week, date)
        .unwrap()
        .id
}

fn root(flow: &Flow, week: &str) -> OccurrenceKey {
    OccurrenceKey {
        item: TemplateItem {
            item_type: TemplateKind::FlowRoot,
            item_id: flow.id,
        },
        iteration: week_of(week),
        cycle: no_cycle(),
    }
}

fn recurrence(miss_policy: MissPolicy, end: Option<ScopeKey>) -> SetRecurrenceRequest {
    SetRecurrenceRequest {
        start_scope_id: week_of("2026-01-04"),
        gap_n: None,
        gap_kind: None,
        end_scope_id: end,
        clock: ClockKind::Window,
        miss_policy: Some(miss_policy),
        cooldown_n: None,
        cooldown_kind: None,
    }
}

/// A weekly Task Habit that started in the week of 2026-01-04.
async fn weekly_habit(app: &App, miss_policy: MissPolicy) -> Flow {
    let flow = flow_commands::create_flow(
        app.state(),
        CreateFlowRequest {
            title: "Sleep by midnight".into(),
            instance_type: Some(InstanceType::Task),
            parent_type: "aspect".into(),
            parent_id: helpers::seeded(1),
            flow_duration_n: Some(1),
            flow_duration_kind: Some("week".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    flow_commands::set_flow_recurrence(app.state(), flow.id, recurrence(miss_policy, None))
        .await
        .unwrap();
    flow
}

async fn set_end(app: &App, flow: &Flow, end: Option<ScopeKey>) {
    flow_commands::set_flow_recurrence(app.state(), flow.id, recurrence(MissPolicy::Archive, end))
        .await
        .unwrap();
}

async fn load(app: &App) -> MindmapLoad {
    helpers::load_board_at(app, at(PRESSED))
        .await
        .unwrap()
        .into_load()
}

fn archival(board: &MindmapLoad, id: &NodeId) -> Archival {
    board
        .lifecycles
        .iter()
        .find(|l| l.node_type == "task" && l.node_id == *id)
        .map(|l| l.archival)
        .unwrap()
}

fn habit_archived(board: &MindmapLoad, flow: &Flow) -> bool {
    board
        .flows
        .iter()
        .find(|f| f.id == flow.id)
        .unwrap()
        .archived_on
        .is_some()
}

#[tokio::test]
async fn archive_and_new_archives_the_habit_and_its_unfinished_occurrence() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Archive).await;
    let current = NodeId::Derived(root(&flow, "2026-01-18").id());
    let child = {
        let mut db = helpers::session_factory(&pool).begin().await.unwrap();
        let child = arlesh_lib::flows::create_instance_child(
            &mut db,
            &root(&flow, "2026-01-18"),
            "task",
            "charge the phone".into(),
        )
        .await
        .unwrap();
        db.commit().await.unwrap();
        child.node_id
    };

    let clone = flow_commands::fork_flow(app.state(), flow.id, at(PRESSED))
        .await
        .unwrap();

    let board = load(&app).await;
    assert!(habit_archived(&board, &flow));
    assert!(!habit_archived(&board, &clone));
    assert_eq!(archival(&board, &current), Archival::Archived);
    assert_eq!(archival(&board, &NodeId::from(child)), Archival::Archived);
}

#[tokio::test]
async fn a_done_occurrence_stays_done_in_the_archived_habits_history() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Archive).await;
    let current = NodeId::Derived(root(&flow, "2026-01-18").id());
    load(&app).await;
    task_commands::update_task(
        app.state(),
        current.clone(),
        UpdateTaskRequest {
            status: Some(Status::Ordinary(TaskStatus::Done)),
            ..Default::default()
        },
        None,
    )
    .await
    .unwrap();

    flow_commands::fork_flow(app.state(), flow.id, at(PRESSED))
        .await
        .unwrap();

    let board = load(&app).await;
    let task = board.tasks.iter().find(|t| t.id == current).unwrap();
    assert!(task.status.is_done());
    assert_eq!(archival(&board, &current), Archival::Live);
}

#[tokio::test]
async fn an_owed_occurrence_from_an_earlier_window_is_archived_too() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Owed).await;
    let earlier = NodeId::Derived(root(&flow, "2026-01-04").id());
    assert_eq!(archival(&load(&app).await, &earlier), Archival::Live);

    flow_commands::fork_flow(app.state(), flow.id, at(PRESSED))
        .await
        .unwrap();

    assert_eq!(archival(&load(&app).await, &earlier), Archival::Archived);
}

#[tokio::test]
async fn one_undo_brings_the_habit_and_its_occurrence_back() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Archive).await;
    let current = NodeId::Derived(root(&flow, "2026-01-18").id());
    undo_commands::open_gesture(app.state()).await.unwrap();
    let clone = flow_commands::fork_flow(app.state(), flow.id, at(PRESSED))
        .await
        .unwrap();
    app.state::<arlesh_lib::backend::AppBackend>()
        .close_gesture()
        .await
        .unwrap();

    undo_commands::undo(app.state()).await.unwrap();

    let board = load(&app).await;
    assert!(board.flows.iter().all(|f| f.id != clone.id));
    assert!(!habit_archived(&board, &flow));
    assert_eq!(archival(&board, &current), Archival::Live);
}

/// The editor's Archived switch, as one Gesture.
async fn switch(app: &App, flow: &Flow, archived: bool) {
    let steps = serde_json::json!([
        { "op": "set_habit_archived", "flow_id": flow.id.to_string(), "archived": archived }
    ]);
    undo_commands::open_gesture(app.state()).await.unwrap();
    node_gestures::run_gesture(
        app.state(),
        serde_json::from_value(serde_json::json!("save-flow")).unwrap(),
        serde_json::from_value(steps).unwrap(),
    )
    .await
    .unwrap();
    app.state::<arlesh_lib::backend::AppBackend>()
        .close_gesture()
        .await
        .unwrap();
}

#[tokio::test]
async fn switching_a_habit_off_and_on_again_writes_no_occurrence_and_each_is_one_undo() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Owed).await;
    let earlier = NodeId::Derived(root(&flow, "2026-01-04").id());
    let current = NodeId::Derived(root(&flow, "2026-01-18").id());

    switch(&app, &flow, true).await;
    let board = load(&app).await;
    assert!(habit_archived(&board, &flow));
    assert_eq!(archival(&board, &current), Archival::Archived);
    undo_commands::undo(app.state()).await.unwrap();
    assert!(!habit_archived(&load(&app).await, &flow));

    switch(&app, &flow, true).await;
    switch(&app, &flow, false).await;
    let board = load(&app).await;
    assert!(!habit_archived(&board, &flow));
    assert_eq!(archival(&board, &current), Archival::Live);
    assert_eq!(archival(&board, &earlier), Archival::Live);
    undo_commands::undo(app.state()).await.unwrap();
    assert!(habit_archived(&load(&app).await, &flow));
}

#[tokio::test]
async fn an_archived_habit_draws_nothing_later_and_draws_it_again_once_switched_off() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Owed).await;
    // The switch archives at the real now, so look three weeks past it.
    let ahead = chrono::Local::now().naive_local() + chrono::Duration::weeks(3);
    let later = NodeId::Derived(root(&flow, &ahead.date().format("%Y-%m-%d").to_string()).id());
    let drawn = |board: &MindmapLoad| board.tasks.iter().any(|task| task.id == later);
    let weeks_later = || async {
        helpers::load_board_at(&app, ahead)
            .await
            .unwrap()
            .into_load()
    };
    switch(&app, &flow, true).await;
    assert!(!drawn(&weeks_later().await));

    switch(&app, &flow, false).await;
    assert!(drawn(&weeks_later().await));
}

/// A Habit split before it carried a mark: its Recurrence ends on the Day of the split.
#[tokio::test]
async fn a_habit_already_split_can_be_switched_on_and_off_leaving_its_end() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Archive).await;
    let split_day = ScopeKey::Day {
        date: at(PRESSED).date(),
    };
    set_end(&app, &flow, Some(split_day)).await;
    let current = NodeId::Derived(root(&flow, "2026-01-18").id());

    switch(&app, &flow, true).await;
    assert_eq!(archival(&load(&app).await, &current), Archival::Archived);

    switch(&app, &flow, false).await;
    assert_eq!(archival(&load(&app).await, &current), Archival::Live);
    let end = flow_commands::get_flow_recurrence(app.state(), flow.id)
        .await
        .unwrap()
        .unwrap()
        .end_scope_id;
    assert_eq!(end, Some(split_day));
}

#[tokio::test]
async fn switched_off_an_overdue_habit_opens_one_occurrence_not_every_passed_one() {
    let pool = helpers::test_pool().await;
    let app = helpers::command_host(&pool);
    let flow = weekly_habit(&app, MissPolicy::Overdue).await;
    let earlier = NodeId::Derived(root(&flow, "2026-01-04").id());
    let current = NodeId::Derived(root(&flow, "2026-01-18").id());

    switch(&app, &flow, true).await;
    switch(&app, &flow, false).await;

    let board = load(&app).await;
    assert_eq!(archival(&board, &current), Archival::Live);
    assert_eq!(archival(&board, &earlier), Archival::Archived);
}
