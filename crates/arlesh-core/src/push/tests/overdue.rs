//! An Overdue notification of a stored Task goes once the Task is no longer Overdue.

use super::*;
use crate::tasks::model::{TimeScope, UpdateTaskRequest};

fn day(offset: i64) -> TimeScope {
    TimeScope::single(crate::scopes::key::ScopeKey::Day {
        date: noon().date() + chrono::TimeDelta::days(offset),
    })
}

async fn reschedule(
    factory: &crate::database::session::SessionFactory,
    task: &crate::nodes::id::NodeId,
    request: UpdateTaskRequest,
) {
    let mut db = factory.begin().await.unwrap();
    crate::nodes::composite::update_task_confirmed(&mut db, task, request, false, None, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();
}

fn scoped(offset: i64) -> UpdateTaskRequest {
    UpdateTaskRequest {
        time_scope: Some(Some(day(offset))),
        ..Default::default()
    }
}

#[tokio::test]
async fn moving_it_later_takes_it_down_and_overdue_again_is_news() {
    let (factory, task) = overdue_board(CLOSES).await;
    let key = format!("overdue:{task}");
    sent_after(&factory, ChangeOrigin::Agent).await;

    reschedule(&factory, &task, scoped(1)).await;
    let moved = sent_after(&factory, ChangeOrigin::User).await;
    assert_eq!(told_of(&moved), [(key.as_str(), "withdraw")]);
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    reschedule(&factory, &task, scoped(-1)).await;
    let again = sent_after(&factory, ChangeOrigin::Agent).await;
    assert_eq!(told_of(&again), [(key.as_str(), "")]);
}

#[tokio::test]
async fn removing_its_time_scope_takes_it_down() {
    let (factory, task) = overdue_board(CLOSES).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    let unscoped = UpdateTaskRequest {
        time_scope: Some(None),
        ..Default::default()
    };
    reschedule(&factory, &task, unscoped).await;

    assert_eq!(
        told_of(&sent_after(&factory, ChangeOrigin::Agent).await),
        [(format!("overdue:{task}").as_str(), "withdraw")]
    );
}

#[tokio::test]
async fn one_told_while_in_progress_is_taken_down_too() {
    use crate::tasks::model::TaskStatus;
    let (factory, task) = overdue_board(CLOSES).await;
    set_status(&factory, &task, TaskStatus::InProgress).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    reschedule(&factory, &task, scoped(1)).await;

    let moved = sent_after(&factory, ChangeOrigin::User).await;
    assert!(told_of(&moved).contains(&(format!("overdue:{task}").as_str(), "withdraw")));
}

#[tokio::test]
async fn changing_only_the_plan_changes_nothing() {
    let (factory, task) = overdue_board(CLOSES).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    let planned = UpdateTaskRequest {
        plan: Some(Some(day(-1))),
        ..Default::default()
    };
    reschedule(&factory, &task, planned).await;

    assert!(sent_after(&factory, ChangeOrigin::Agent).await.is_empty());
}

#[tokio::test]
async fn an_app_that_cannot_take_it_down_is_sent_nothing() {
    let (factory, task) = overdue_board(&["actions"]).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    reschedule(&factory, &task, scoped(1)).await;

    assert!(sent_after(&factory, ChangeOrigin::Agent).await.is_empty());
}

#[tokio::test]
async fn a_record_left_lapsed_by_an_earlier_version_is_taken_down() {
    let (factory, task) = overdue_board(CLOSES).await;
    let key = format!("overdue:{task}");
    sent_after(&factory, ChangeOrigin::Agent).await;
    reschedule(&factory, &task, scoped(1)).await;
    let mut db = factory.begin().await.unwrap();
    let lapsed = SentEntry {
        key: key.clone(),
        value: "lapsed_begun".into(),
    };
    db.push().record("phone", &[lapsed], "then").await.unwrap();
    db.commit().await.unwrap();

    let after = sent_after(&factory, ChangeOrigin::Time).await;

    assert_eq!(told_of(&after), [(key.as_str(), "withdraw")]);
}
