use std::sync::atomic::{AtomicU32, Ordering};

use chrono::{NaiveDate, NaiveDateTime};
use serde_json::json;

use super::*;
use crate::{
    database::open::{open, OpenMode},
    domains::model::{CreateDomainRequest, DomainSubtype},
    scopes::{key::ScopeKey, model::ScopeKind},
    tasks::model::{CreateTaskRequest, Task, TaskId, TimeScope},
};

static NEXT_DIRECTORY: AtomicU32 = AtomicU32::new(0);

async fn session() -> Db<Transactional> {
    let directory = std::env::temp_dir().join(format!(
        "arlesh-steps-test-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let factory = open(
        &directory.join("arlesh.db"),
        OpenMode::Write {
            client: "test".parse().unwrap(),
            force: false,
        },
    )
    .await
    .unwrap();
    factory.begin().await.unwrap()
}

fn date(month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, month, day).unwrap()
}

/// Before every window the tests plan into.
fn now() -> NaiveDateTime {
    date(10, 1).and_hms_opt(12, 0, 0).unwrap()
}

fn week(month: u32, day: u32) -> TimeScope {
    TimeScope::single(ScopeKey::containing(ScopeKind::Week, date(month, day)).unwrap())
}

async fn project(db: &mut Db<Transactional>) -> RowId {
    let aspect = db
        .domains()
        .list(Some(DomainSubtype::Aspect))
        .await
        .unwrap()[0]
        .id;
    db.domains()
        .create(CreateDomainRequest {
            id: None,
            title: "Project".into(),
            description: None,
            subtype: DomainSubtype::Project,
            parent_id: Some(aspect),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .unwrap()
        .id
}

async fn task(
    db: &mut Db<Transactional>,
    title: &str,
    parent_type: &str,
    parent_id: NodeId,
    plan: Option<TimeScope>,
) -> Task {
    write::create_task(
        db,
        CreateTaskRequest {
            title: title.into(),
            parent_type: parent_type.into(),
            parent_id,
            plan,
            ..Default::default()
        },
        now(),
    )
    .await
    .unwrap()
}

/// The paste of a cut: each of `tasks` moved under `parent`, in order.
fn moves(tasks: &[&Task], parent_kind: &str, parent: &NodeId) -> Vec<StepEntry> {
    tasks
        .iter()
        .enumerate()
        .map(|(position, task)| {
            serde_json::from_value(json!({
                "op": "move", "kind": "task", "id": task.id,
                "parent_kind": parent_kind, "parent": parent, "position": position,
            }))
            .unwrap()
        })
        .collect()
}

#[tokio::test]
async fn a_run_of_moves_derives_the_board_once_for_the_plan_rules() {
    let mut db = session().await;
    let from = NodeId::from(project(&mut db).await);
    let to = NodeId::from(project(&mut db).await);
    let mut made = Vec::new();
    for title in ["One", "Two", "Three"] {
        made.push(task(&mut db, title, "project", from.clone(), None).await);
    }
    let before = db.plan_audits();

    let nodes: Vec<&Task> = made.iter().collect();
    run(&mut db, moves(&nodes, "project", &to), now())
        .await
        .unwrap();

    assert_eq!(db.plan_audits() - before, 1);
    for (position, made) in made.iter().enumerate() {
        let moved = db
            .tasks()
            .get(TaskId(made.id.stored().unwrap()))
            .await
            .unwrap();
        assert_eq!(moved.parent_id, to.stored().unwrap());
        assert_eq!(moved.position, position as i64);
    }
}

#[tokio::test]
async fn a_run_of_moves_that_breaks_a_plan_rule_below_any_of_them_is_refused() {
    let mut db = session().await;
    let project = NodeId::from(project(&mut db).await);
    let planned = task(
        &mut db,
        "Planned",
        "project",
        project.clone(),
        Some(week(10, 4)),
    )
    .await;
    let plain = task(&mut db, "Plain", "project", project.clone(), None).await;
    let holder = task(&mut db, "Holder", "project", project.clone(), None).await;
    task(
        &mut db,
        "Later",
        "task",
        holder.id.clone(),
        Some(week(10, 11)),
    )
    .await;

    let refused = run(
        &mut db,
        moves(&[&holder, &plain], "task", &planned.id),
        now(),
    )
    .await
    .expect_err("the child's Plan would leave the one it inherits");

    assert!(format!("{refused:?}").contains("Later"), "{refused:?}");
    // Checks are held for that run only.
    let before = db.plan_audits();
    run(&mut db, moves(&[&plain], "project", &project), now())
        .await
        .ok();
    assert_eq!(db.plan_audits() - before, 1);
}
