//! A Habit occurrence born Overdue is told of once, and an Overdue notification goes once its
//! Task is no longer Overdue.

use super::*;
use crate::database::session::SessionFactory;
use crate::nodes::id::NodeId;
use crate::scopes::key::ScopeKey;
use crate::tasks::model::{TimeScope, UpdateTaskRequest};

const FOLDS: &[&str] = &[
    "actions",
    "task_progress",
    "closed_withdrawal",
    "new_or_overdue",
];

/// Noon of the day after [`noon`]: a daily Habit's second occurrence is open.
fn next_day() -> NaiveDateTime {
    noon() + chrono::TimeDelta::days(1)
}

fn day(offset: i64) -> TimeScope {
    TimeScope::single(ScopeKey::Day {
        date: noon().date() + chrono::TimeDelta::days(offset),
    })
}

async fn run(pool: &sqlx::SqlitePool, sql: &str, binds: &[&str]) {
    let mut query = sqlx::query(sql);
    for bind in binds {
        query = query.bind(*bind);
    }
    query.execute(pool).await.expect(sql);
}

/// A device supporting `supports`, registered beside a daily Window + Overdue Habit whose first
/// occurrence is today's and is never done.
async fn habit_board(supports: &[&str]) -> SessionFactory {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::database::run_migrations(&pool).await.unwrap();
    let flow = crate::nodes::id::tid(1).to_string();
    let aspect = crate::database::row_ids::new_id("domain", 1);
    run(
        &pool,
        "INSERT INTO flows (id, title, instance_type, parent_type, parent_id,
             flow_duration_n, flow_duration_kind)
         VALUES (?, 'Water the plants', 'task', 'domain', ?, 1, 'day')",
        &[&flow, &aspect],
    )
    .await;
    run(
        &pool,
        "INSERT INTO flow_recurrences (flow_id, start_scope_id, clock, miss_policy)
         VALUES (?, '{\"kind\":\"day\",\"date\":\"2026-11-04\"}', 'window', 'overdue')",
        &[&flow],
    )
    .await;
    let factory = SessionFactory::new(pool);
    let mut db = factory.begin().await.unwrap();
    let supports: Vec<String> = supports.iter().map(|one| (*one).to_owned()).collect();
    register_device(&mut db, "phone", "token", &supports, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();
    factory
}

/// What `events` show: the rest take yesterday's Missed occurrence down.
fn shown(mut events: Vec<crate::push::model::PushEvent>) -> Vec<crate::push::model::PushEvent> {
    events.retain(|event| !is_withdrawal(&event.value));
    events
}

/// Looks at `now`, and records what was owed as sent.
async fn looked(
    factory: &SessionFactory,
    now: NaiveDateTime,
    origin: ChangeOrigin,
) -> Vec<crate::push::model::PushEvent> {
    let events = owed(factory, now, origin, Some(now)).await;
    let mut db = factory.begin().await.unwrap();
    record(&mut db, "phone", &rules::told(&events), "now")
        .await
        .unwrap();
    db.commit().await.unwrap();
    events
}

fn keys(events: &[crate::push::model::PushEvent]) -> Vec<&str> {
    events.iter().map(|event| event.key.as_str()).collect()
}

/// The occurrence the event tells of.
fn occurrence(event: &crate::push::model::PushEvent) -> NodeId {
    event.key.split_once(':').unwrap().1.parse().unwrap()
}

async fn update(
    factory: &SessionFactory,
    task: &NodeId,
    request: UpdateTaskRequest,
    now: NaiveDateTime,
) {
    let mut db = factory.begin().await.unwrap();
    crate::nodes::composite::update_task_confirmed(&mut db, task, request, false, None, now)
        .await
        .unwrap();
    db.commit().await.unwrap();
}

fn due(offset: i64) -> UpdateTaskRequest {
    UpdateTaskRequest {
        due_scope: Some(Some(day(offset))),
        ..Default::default()
    }
}

#[tokio::test]
async fn an_occurrence_carrying_a_missed_one_is_told_as_overdue_only() {
    let factory = habit_board(FOLDS).await;

    let told = shown(looked(&factory, next_day(), ChangeOrigin::Time).await);

    assert_eq!(told.len(), 1, "{:?}", keys(&told));
    assert!(told[0].key.starts_with("overdue:"));
    assert_eq!(told[0].value, "with_new");
    assert!(looked(&factory, next_day(), ChangeOrigin::Time)
        .await
        .is_empty());
}

#[tokio::test]
async fn an_app_that_cannot_choose_the_channel_is_sent_both() {
    let factory = habit_board(CLOSES).await;

    let told = shown(looked(&factory, next_day(), ChangeOrigin::Time).await);

    let mut kinds: Vec<&str> = keys(&told)
        .iter()
        .filter_map(|key| key.split(':').next())
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["generated", "overdue"]);
}

#[tokio::test]
async fn one_not_sent_is_still_owed_as_both() {
    let factory = habit_board(FOLDS).await;
    owed(&factory, next_day(), ChangeOrigin::Time, None).await;

    let again = shown(owed(&factory, next_day(), ChangeOrigin::Time, None).await);

    assert_eq!(again.len(), 1);
    assert_eq!(again[0].value, "with_new");
}

#[tokio::test]
async fn beginning_it_takes_down_only_the_overdue_one() {
    use crate::tasks::model::{Status, TaskStatus};
    let factory = habit_board(FOLDS).await;
    let told = shown(looked(&factory, next_day(), ChangeOrigin::Time).await);
    let task = occurrence(&told[0]);

    let begun = UpdateTaskRequest {
        status: Some(Status::Ordinary(TaskStatus::InProgress)),
        ..Default::default()
    };
    update(&factory, &task, begun, next_day()).await;
    let after = looked(&factory, next_day(), ChangeOrigin::User).await;

    assert!(!keys(&after)
        .iter()
        .any(|key| key.starts_with("generated:")));
    assert!(told_of(&after).contains(&(told[0].key.as_str(), "settled")));
}

#[tokio::test]
async fn rescheduling_takes_it_down_and_no_new_task_follows() {
    let factory = habit_board(FOLDS).await;
    let told = shown(looked(&factory, next_day(), ChangeOrigin::Time).await);
    let task = occurrence(&told[0]);

    update(&factory, &task, due(1), next_day()).await;
    let after = looked(&factory, next_day(), ChangeOrigin::User).await;

    assert_eq!(told_of(&after), [(told[0].key.as_str(), "withdraw")]);
    assert!(looked(&factory, next_day(), ChangeOrigin::Time)
        .await
        .is_empty());
}
