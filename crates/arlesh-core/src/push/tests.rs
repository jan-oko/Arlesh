//! Registering a device, planning for it, and what a restart keeps.

use super::*;
use crate::access::model::{NodeKey, NodeTable};
use crate::board::ChangeOrigin;
use crate::database::session::SessionFactory;
use crate::nodes::id::RowId;
use crate::push::model::{Action, WaitShape};
use chrono::NaiveDate;
use sqlx::sqlite::SqlitePoolOptions;

async fn factory() -> SessionFactory {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::database::run_migrations(&pool).await.unwrap();
    SessionFactory::new(pool)
}

/// Puts an agent holding the root Aspect at capacity (`true`) or back in room (`false`): the one
/// fact a device is told about capacity.
async fn set_capacity(db: &mut Db<Transactional>, locked: bool) {
    let root = NodeKey::new(
        NodeTable::Domain,
        crate::nodes::id::parse_row_id(&crate::database::row_ids::new_id("domain", 1))
            .expect("a seeded aspect's id is a UUID"),
    );
    db.access().add_root(root).await.unwrap();
    let existing = db.agents().all().await.unwrap();
    let agent = match existing.first() {
        Some(agent) => agent.id,
        None => {
            let id = db
                .agents()
                .insert("agent", "work", "session", "digest", "2026-11-04T09:00:00")
                .await
                .unwrap();
            db.agents()
                .set_claim(id, root, "2026-11-04T09:00:00")
                .await
                .unwrap();
            id
        }
    };
    db.agents().set_locked(agent, locked).await.unwrap();
}

fn noon() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 11, 4)
        .and_then(|day| day.and_hms_opt(12, 0, 0))
        .unwrap()
}

#[tokio::test]
async fn a_new_device_is_baselined_and_a_known_one_keeps_its_record() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();

    assert!({
        set_capacity(&mut db, true).await;
        register_device(&mut db, "phone", "token-1", &[], noon())
    }
    .await
    .unwrap());
    let mut sent = db.push().sent("phone").await.unwrap();
    sent.retain(|entry| entry.key != crate::push::model::SUPPORTS_KEY);
    assert_eq!(sent.len(), 1, "the lock it found is already told");
    assert_eq!(sent[0].value, "locked");

    // The lock clears while the app is away, and the app comes back with a new token.
    assert!(!{
        set_capacity(&mut db, false).await;
        register_device(&mut db, "phone", "token-2", &[], noon())
    }
    .await
    .unwrap());
    let plans = {
        set_capacity(&mut db, false).await;
        plan_all(&mut db, noon(), ChangeOrigin::Agent, None)
    }
    .await
    .unwrap();
    assert_eq!(plans.len(), 1, "the change is still owed");
    assert_eq!(plans[0].device.fcm_token, "token-2");
}

#[tokio::test]
async fn what_is_recorded_is_not_planned_again() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    {
        set_capacity(&mut db, false).await;
        register_device(&mut db, "phone", "t", &[], noon())
    }
    .await
    .unwrap();

    let plans = {
        set_capacity(&mut db, true).await;
        plan_all(&mut db, noon(), ChangeOrigin::Agent, None)
    }
    .await
    .unwrap();
    assert_eq!(plans[0].events.len(), 1);
    let sent: Vec<_> = plans[0]
        .events
        .iter()
        .map(|event| SentEntry {
            key: event.key.clone(),
            value: event.value.clone(),
        })
        .collect();
    db.push().record("phone", &sent, "now").await.unwrap();

    assert!({
        set_capacity(&mut db, true).await;
        plan_all(&mut db, noon(), ChangeOrigin::Agent, None)
    }
    .await
    .unwrap()
    .is_empty());
}

#[tokio::test]
async fn a_token_belongs_to_one_device() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    {
        set_capacity(&mut db, false).await;
        register_device(&mut db, "old-name", "shared", &[], noon())
    }
    .await
    .unwrap();
    {
        set_capacity(&mut db, false).await;
        register_device(&mut db, "new-name", "shared", &[], noon())
    }
    .await
    .unwrap();

    let devices = db.push().devices().await.unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].client, "new-name");
    assert!(db.push().sent("old-name").await.unwrap().is_empty());
}

#[tokio::test]
async fn revoking_a_device_takes_its_registration_with_it() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    db.server_tokens()
        .add("phone", "digest", "2026-11-04T09:00:00")
        .await
        .unwrap();
    {
        set_capacity(&mut db, true).await;
        register_device(&mut db, "phone", "t", &[], noon())
    }
    .await
    .unwrap();

    db.server_tokens().revoke("phone").await.unwrap();

    assert!(db.push().devices().await.unwrap().is_empty());
    assert!(db.push().sent("phone").await.unwrap().is_empty());
}

async fn phone_on_a_clear_board(db: &mut Db<Transactional>) {
    set_capacity(db, false).await;
    register_device(db, "phone", "t", &[], noon())
        .await
        .unwrap();
}

#[tokio::test]
async fn locking_an_account_by_hand_pushes_nothing_now_or_later() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    phone_on_a_clear_board(&mut db).await;

    set_capacity(&mut db, true).await;
    let by_the_user = plan_all(&mut db, noon(), ChangeOrigin::User, None)
        .await
        .unwrap();
    let later_by_time = plan_all(&mut db, noon(), ChangeOrigin::Time, None)
        .await
        .unwrap();

    assert!(by_the_user.is_empty());
    assert!(later_by_time.is_empty(), "it was recorded as told");
}

#[tokio::test]
async fn unlocking_by_hand_pushes_nothing_but_the_same_lock_by_an_agent_does() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    phone_on_a_clear_board(&mut db).await;
    set_capacity(&mut db, true).await;
    plan_all(&mut db, noon(), ChangeOrigin::User, None)
        .await
        .unwrap();

    set_capacity(&mut db, false).await;
    let by_the_user = plan_all(&mut db, noon(), ChangeOrigin::User, None)
        .await
        .unwrap();
    set_capacity(&mut db, true).await;
    let by_an_agent = plan_all(&mut db, noon(), ChangeOrigin::Agent, None)
        .await
        .unwrap();

    assert!(by_the_user.is_empty());
    assert_eq!(by_an_agent.len(), 1);
    assert_eq!(by_an_agent[0].events[0].key, "capacity");
}

#[tokio::test]
async fn a_lock_found_by_a_look_with_no_write_is_pushed() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    phone_on_a_clear_board(&mut db).await;

    set_capacity(&mut db, true).await;
    let plans = plan_all(&mut db, noon(), ChangeOrigin::Time, None)
        .await
        .unwrap();

    assert_eq!(plans.len(), 1);
}

/// Lays an open question on a new agentic Task, and answers the events `supports` is owed for it.
async fn events_for(supports: &[String]) -> Vec<crate::push::model::PushEvent> {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    register_device(&mut db, "phone", "token", supports, noon())
        .await
        .unwrap();
    let root: RowId = db
        .domains()
        .list(Some(crate::domains::model::DomainSubtype::Aspect))
        .await
        .unwrap()[0]
        .id;
    let task = crate::tasks::create_task(
        &mut db,
        crate::tasks::model::CreateTaskRequest {
            title: "Work".into(),
            parent_type: "aspect".into(),
            parent_id: root.into(),
            agentic: Some(crate::tasks::model::TaskAgentic::Yes),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    crate::tasks::create_expectation(
        &mut db,
        crate::tasks::model::CreateExpectationRequest {
            title: "PR is up".into(),
            parent_type: "task".into(),
            parent_id: task.id,
            agentic: true,
            agentic_note: Some("Please look".into()),
            review: Some(crate::tasks::model::ReviewDetails {
                links: vec![crate::tasks::model::ReviewLink {
                    label: "PR".into(),
                    url: "https://example.org/pull/3".into(),
                }],
                hand_tests: Vec::new(),
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let plans = plan_all(&mut db, noon(), ChangeOrigin::Agent, None)
        .await
        .unwrap();
    plans.into_iter().flat_map(|plan| plan.events).collect()
}

#[tokio::test]
async fn an_app_without_buttons_is_sent_exactly_what_it_was_before() {
    let events = events_for(&[]).await;

    let sent = serde_json::to_value(&events[0]).unwrap();
    let mut fields: Vec<&String> = sent.as_object().unwrap().keys().collect();
    fields.sort();

    assert_eq!(fields, ["channel", "key", "task", "title", "value"]);
}

#[tokio::test]
async fn an_app_with_buttons_is_sent_them_with_the_reviews_text() {
    let events = events_for(&["actions".to_owned()]).await;

    let content = &events[0].content;

    assert_eq!(content.actions, [Action::Approve, Action::RequestChanges]);
    assert_eq!(content.body.as_deref(), Some("PR is up\n\nPlease look"));
    assert_eq!(content.kind, Some(WaitShape::Review));
    assert!(content.merges);
}

#[tokio::test]
async fn what_a_device_supports_survives_a_look() {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    register_device(&mut db, "phone", "token", &["actions".to_owned()], noon())
        .await
        .unwrap();

    plan_all(&mut db, noon(), ChangeOrigin::Time, None)
        .await
        .unwrap();

    let sent = db.push().sent("phone").await.unwrap();
    assert!(rules::message::supports(&sent, "actions"));
}

/// A registered device that supports `supports`, and a Commitment of 3 November under an Aspect,
/// made after it registered. It asks at six on the 4th.
async fn committed(supports: &[String]) -> (crate::database::session::SessionFactory, String) {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    register_device(&mut db, "phone", "token", supports, noon())
        .await
        .unwrap();
    let root: RowId = db
        .domains()
        .list(Some(crate::domains::model::DomainSubtype::Aspect))
        .await
        .unwrap()[0]
        .id;
    let yesterday = crate::scopes::key::ScopeKey::Day {
        date: noon().date().pred_opt().unwrap(),
    };
    let commitment = crate::tasks::create_commitment(
        &mut db,
        crate::tasks::model::CreateCommitmentRequest {
            title: "No screens".into(),
            parent_type: "aspect".into(),
            parent_id: root.into(),
            time_scope: Some(crate::tasks::model::TimeScope::single(yesterday)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
    (factory, format!("commitment:{}", commitment.id))
}

fn both() -> Vec<String> {
    vec!["actions".to_owned(), "commitment_due".to_owned()]
}

async fn owed(
    factory: &crate::database::session::SessionFactory,
    now: chrono::NaiveDateTime,
    origin: ChangeOrigin,
    looked_at: Option<chrono::NaiveDateTime>,
) -> Vec<crate::push::model::PushEvent> {
    let mut db = factory.begin().await.unwrap();
    let plans = plan_all(&mut db, now, origin, looked_at).await.unwrap();
    db.commit().await.unwrap();
    plans.into_iter().flat_map(|plan| plan.events).collect()
}

#[tokio::test]
async fn a_waiting_commitment_is_asked_about_with_its_buttons() {
    let (factory, key) = committed(&both()).await;

    let events = owed(&factory, noon(), ChangeOrigin::Time, None).await;

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].key, key);
    assert_eq!(
        events[0].content.actions,
        [Action::Kept, Action::Broken, Action::AskLater]
    );
}

#[tokio::test]
async fn a_device_without_the_channel_is_not_asked() {
    let (factory, _) = committed(&["actions".to_owned()]).await;

    assert!(owed(&factory, noon(), ChangeOrigin::Time, None)
        .await
        .is_empty());
}

#[tokio::test]
async fn what_waits_when_a_device_first_supports_commitments_counts_as_told() {
    let (factory, _) = committed(&["actions".to_owned()]).await;
    let mut db = factory.begin().await.unwrap();
    register_device(&mut db, "phone", "token", &both(), noon())
        .await
        .unwrap();
    db.commit().await.unwrap();

    assert!(owed(&factory, noon(), ChangeOrigin::Time, None)
        .await
        .is_empty());
}

#[tokio::test]
async fn the_users_own_write_does_not_swallow_what_time_asked() {
    let (factory, _) = committed(&both()).await;
    let before = noon().date().and_hms_opt(5, 59, 0).unwrap();

    let told = owed(&factory, noon(), ChangeOrigin::User, Some(before)).await;

    assert_eq!(told.len(), 1);
}

#[tokio::test]
async fn a_commitment_that_was_due_before_the_last_look_is_the_users_own_news() {
    let (factory, _) = committed(&both()).await;

    let told = owed(&factory, noon(), ChangeOrigin::User, Some(noon())).await;

    assert!(told.is_empty());
    assert!(owed(&factory, noon(), ChangeOrigin::Time, None)
        .await
        .is_empty());
}

#[tokio::test]
async fn ask_later_asks_this_device_again_an_hour_on() {
    let (factory, key) = committed(&both()).await;
    owed(&factory, noon(), ChangeOrigin::Time, None).await;
    let mut db = factory.begin().await.unwrap();

    let outcome = remind(&mut db, "phone", &key, noon(), None).await.unwrap();
    db.commit().await.unwrap();

    assert!(matches!(
        outcome,
        crate::push::model::ActOutcome::Done {
            note: Some(crate::push::model::ActNote::Reminder { .. }),
            ..
        }
    ));
    let soon = noon() + chrono::TimeDelta::minutes(59);
    assert!(owed(&factory, soon, ChangeOrigin::Time, None)
        .await
        .is_empty());
    let due = noon() + chrono::TimeDelta::minutes(61);
    let again = owed(&factory, due, ChangeOrigin::User, Some(soon)).await;
    assert_eq!(again.len(), 1);
}

/// A device that mirrors Tasks in progress, and one Task it has, which `status` then sets.
async fn mirrored() -> (
    crate::database::session::SessionFactory,
    crate::nodes::id::NodeId,
) {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    let supports = vec!["actions".to_owned(), "task_progress".to_owned()];
    register_device(&mut db, "phone", "token", &supports, noon())
        .await
        .unwrap();
    let root: RowId = db
        .domains()
        .list(Some(crate::domains::model::DomainSubtype::Aspect))
        .await
        .unwrap()[0]
        .id;
    let task = crate::tasks::create_task(
        &mut db,
        crate::tasks::model::CreateTaskRequest {
            title: "Ship".into(),
            parent_type: "aspect".into(),
            parent_id: root.into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
    (factory, task.id)
}

async fn set_status(
    factory: &crate::database::session::SessionFactory,
    task: &crate::nodes::id::NodeId,
    status: crate::tasks::model::TaskStatus,
) {
    let mut db = factory.begin().await.unwrap();
    let update = crate::tasks::model::UpdateTaskRequest {
        status: Some(crate::tasks::model::Status::Ordinary(status)),
        ..Default::default()
    };
    crate::nodes::composite::update_task_confirmed(&mut db, task, update, false, None, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();
}

/// Looks, and records what was owed as sent.
async fn sent_after(
    factory: &crate::database::session::SessionFactory,
    origin: ChangeOrigin,
) -> Vec<crate::push::model::PushEvent> {
    let events = owed(factory, noon(), origin, Some(noon())).await;
    let mut db = factory.begin().await.unwrap();
    record(&mut db, "phone", &rules::told(&events), "now")
        .await
        .unwrap();
    db.commit().await.unwrap();
    events
}

#[tokio::test]
async fn a_task_the_user_starts_is_mirrored_once_with_done_and_pause() {
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, crate::tasks::model::TaskStatus::InProgress).await;

    let first = sent_after(&factory, ChangeOrigin::User).await;

    assert_eq!(first.len(), 1);
    assert_eq!(first[0].content.actions, [Action::Done, Action::Pause]);
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());
}

#[tokio::test]
async fn leaving_progress_withdraws_it_and_starting_again_shows_it_again() {
    use crate::tasks::model::TaskStatus;
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, TaskStatus::InProgress).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    set_status(&factory, &task, TaskStatus::Started).await;
    let withdrawn = sent_after(&factory, ChangeOrigin::User).await;

    assert_eq!(withdrawn.len(), 1);
    assert_eq!(withdrawn[0].value, crate::push::model::WITHDRAWN);
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    set_status(&factory, &task, TaskStatus::InProgress).await;
    assert_eq!(sent_after(&factory, ChangeOrigin::User).await.len(), 1);
}

#[tokio::test]
async fn a_withdrawal_the_push_service_did_not_take_is_tried_again() {
    use crate::tasks::model::TaskStatus;
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, TaskStatus::InProgress).await;
    sent_after(&factory, ChangeOrigin::Agent).await;
    set_status(&factory, &task, TaskStatus::Done).await;

    let unsent = owed(&factory, noon(), ChangeOrigin::Agent, None).await;
    let again = owed(&factory, noon(), ChangeOrigin::Agent, None).await;

    assert_eq!(unsent, again);
    assert_eq!(again.len(), 1);
}

#[tokio::test]
async fn pause_sets_it_started_and_sent_twice_writes_once() {
    use crate::push::model::{ActOutcome, ActRequest};
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, crate::tasks::model::TaskStatus::InProgress).await;
    let offered = sent_after(&factory, ChangeOrigin::Agent).await;
    let press = ActRequest {
        key: offered[0].key.clone(),
        action: Action::Pause,
        basis: offered[0].content.basis.clone(),
        text: None,
    };

    let first = act::press(&factory, &press, noon()).await.unwrap();
    let second = act::press(&factory, &press, noon()).await.unwrap();

    assert_eq!(
        first,
        ActOutcome::Done {
            note: None,
            step: None,
        }
    );
    assert_eq!(second, ActOutcome::Already { note: None });
}

/// Presses `action` on the mirrored Task inside a Gesture, as the server does, and answers the
/// undo step the press names.
async fn pressed_in_a_step(
    factory: &crate::database::session::SessionFactory,
    stacks: &crate::undo::stacks::UndoStacks,
    action: Action,
) -> crate::undo::model::GestureId {
    use crate::push::model::{ActOutcome, ActRequest};
    let offered = sent_after(factory, ChangeOrigin::Agent).await;
    let press = ActRequest {
        key: offered[0].key.clone(),
        action,
        basis: offered[0].content.basis.clone(),
        text: None,
    };
    let mut db = factory.connect().await.unwrap();
    db.undo().open_gesture().await.unwrap();
    drop(db);
    let outcome = act::press(factory, &press, noon()).await.unwrap();
    crate::undo::close_gesture(factory, stacks).await.unwrap();
    let ActOutcome::Done {
        step: Some(step), ..
    } = outcome
    else {
        panic!("the press named no step: {outcome:?}");
    };
    crate::undo::model::GestureId(step)
}

#[tokio::test]
async fn a_press_is_taken_back_once_and_only_while_nothing_it_wrote_changed() {
    use crate::push::model::UndoOutcome;
    use crate::tasks::model::TaskStatus;
    let (factory, task) = mirrored().await;
    let stacks = crate::undo::stacks::UndoStacks::new();
    set_status(&factory, &task, TaskStatus::InProgress).await;
    let step = pressed_in_a_step(&factory, &stacks, Action::Pause).await;

    let first = act::undo(&factory, &stacks, &step, noon()).await.unwrap();
    let second = act::undo(&factory, &stacks, &step, noon()).await.unwrap();

    assert_eq!(first, UndoOutcome::Undone);
    assert_eq!(second, UndoOutcome::Already);
    assert!(stacks.status().undo.is_none());

    sent_after(&factory, ChangeOrigin::Agent).await;
    set_status(&factory, &task, TaskStatus::Todo).await;
    sent_after(&factory, ChangeOrigin::Agent).await;
    set_status(&factory, &task, TaskStatus::InProgress).await;
    let step = pressed_in_a_step(&factory, &stacks, Action::Done).await;
    set_status(&factory, &task, TaskStatus::Started).await;

    let changed = act::undo(&factory, &stacks, &step, noon()).await.unwrap();

    assert_eq!(changed, UndoOutcome::Stale);
}

#[tokio::test]
async fn cancelling_ask_later_leaves_no_reminder() {
    use crate::push::model::UndoOutcome;
    let (factory, _) = mirrored().await;
    let mut db = factory.begin().await.unwrap();
    let put_off = crate::push::model::SentEntry {
        key: "commitment:1".into(),
        value: rules::commitments::put_off(noon()),
    };
    db.push().record("phone", &[put_off], "now").await.unwrap();

    let first = cancel_reminder(&mut db, "phone", "commitment:1", noon())
        .await
        .unwrap();
    let second = cancel_reminder(&mut db, "phone", "commitment:1", noon())
        .await
        .unwrap();

    assert_eq!(first, UndoOutcome::Undone);
    assert_eq!(second, UndoOutcome::Already);
}

async fn restore_all_but(factory: &crate::database::session::SessionFactory, kept: &[String]) {
    let mut db = factory.begin().await.unwrap();
    restore(&mut db, "phone", kept, noon()).await.unwrap();
    db.commit().await.unwrap();
}

#[tokio::test]
async fn a_notification_the_phone_lost_is_sent_again() {
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, crate::tasks::model::TaskStatus::InProgress).await;
    let first = sent_after(&factory, ChangeOrigin::User).await;
    // The phone restarted: the server, by itself, has nothing to say.
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    restore_all_but(&factory, &[]).await;

    assert_eq!(sent_after(&factory, ChangeOrigin::User).await, first);
}

#[tokio::test]
async fn one_the_phone_keeps_shown_or_snoozed_is_not_sent_again() {
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, crate::tasks::model::TaskStatus::InProgress).await;
    let kept: Vec<String> = sent_after(&factory, ChangeOrigin::User)
        .await
        .into_iter()
        .map(|event| event.key)
        .collect();

    restore_all_but(&factory, &kept).await;

    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());
}

#[tokio::test]
async fn a_task_that_left_progress_is_withdrawn_not_restored() {
    use crate::tasks::model::TaskStatus;
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, TaskStatus::InProgress).await;
    sent_after(&factory, ChangeOrigin::User).await;
    set_status(&factory, &task, TaskStatus::Done).await;

    restore_all_but(&factory, &[]).await;
    let after = sent_after(&factory, ChangeOrigin::User).await;

    assert_eq!(after.len(), 1);
    assert_eq!(after[0].value, crate::push::model::WITHDRAWN);
}

#[tokio::test]
async fn a_snoozed_one_is_sent_once_the_phone_stops_naming_it() {
    let (factory, task) = mirrored().await;
    set_status(&factory, &task, crate::tasks::model::TaskStatus::InProgress).await;
    let first = sent_after(&factory, ChangeOrigin::User).await;
    let snoozed = vec![first[0].key.clone()];
    restore_all_but(&factory, &snoozed).await;
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    // The hour is over.
    restore_all_but(&factory, &[]).await;

    assert_eq!(sent_after(&factory, ChangeOrigin::Time).await, first);
}

#[tokio::test]
async fn ask_later_waits_the_devices_own_snooze_time() {
    let (factory, key) = committed(&both()).await;
    owed(&factory, noon(), ChangeOrigin::Time, None).await;
    let mut db = factory.begin().await.unwrap();

    let outcome = remind(&mut db, "phone", &key, noon(), Some(5))
        .await
        .unwrap();
    db.commit().await.unwrap();

    let at = (noon() + chrono::TimeDelta::minutes(5))
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string();
    assert_eq!(
        outcome,
        crate::push::model::ActOutcome::Done {
            note: Some(crate::push::model::ActNote::Reminder { at }),
            step: None,
        }
    );
}

/// A device that takes closed notifications down, and an Agentic Task with an open review.
async fn reviewing(
    supports: &[&str],
) -> (
    crate::database::session::SessionFactory,
    crate::nodes::id::NodeId,
    String,
) {
    let (factory, task) = scoped_board(supports, Overdue::No, Agent::Yes).await;
    let mut db = factory.begin().await.unwrap();
    let wait = crate::tasks::create_expectation(
        &mut db,
        crate::tasks::model::CreateExpectationRequest {
            title: "PR is up".into(),
            parent_type: "task".into(),
            parent_id: task,
            agentic: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
    let key = format!("question:{}", wait.id);
    (factory, wait.id, key)
}

#[derive(Clone, Copy, PartialEq)]
enum Overdue {
    Yes,
    No,
}

#[derive(Clone, Copy, PartialEq)]
enum Agent {
    Yes,
    No,
}

async fn overdue_board(
    supports: &[&str],
) -> (
    crate::database::session::SessionFactory,
    crate::nodes::id::NodeId,
) {
    scoped_board(supports, Overdue::Yes, Agent::No).await
}

/// A device supporting `supports`, and then a Task, Overdue at `noon` when asked for.
async fn scoped_board(
    supports: &[&str],
    overdue: Overdue,
    agent: Agent,
) -> (
    crate::database::session::SessionFactory,
    crate::nodes::id::NodeId,
) {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    let supports: Vec<String> = supports.iter().map(|one| (*one).to_owned()).collect();
    register_device(&mut db, "phone", "token", &supports, noon())
        .await
        .unwrap();
    let root: RowId = db
        .domains()
        .list(Some(crate::domains::model::DomainSubtype::Aspect))
        .await
        .unwrap()[0]
        .id;
    let time_scope = (overdue == Overdue::Yes).then(|| {
        crate::tasks::model::TimeScope::single(crate::scopes::key::ScopeKey::Day {
            date: noon().date().pred_opt().unwrap(),
        })
    });
    let task = crate::tasks::create_task(
        &mut db,
        crate::tasks::model::CreateTaskRequest {
            title: "Ship".into(),
            parent_type: "aspect".into(),
            parent_id: root.into(),
            agentic: (agent == Agent::Yes).then_some(crate::tasks::model::TaskAgentic::Yes),
            time_scope,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
    (factory, task.id)
}

async fn release(
    factory: &crate::database::session::SessionFactory,
    wait: &crate::nodes::id::NodeId,
    released: bool,
) {
    let mut db = factory.begin().await.unwrap();
    crate::nodes::write::update_expectation(
        &mut db,
        wait,
        crate::tasks::model::UpdateExpectationRequest {
            status: Some(if released {
                crate::tasks::model::ExpectationStatus::Released
            } else {
                crate::tasks::model::ExpectationStatus::Pending
            }),
            answer: released.then(|| Some("yes".to_owned())),
            ..Default::default()
        },
        noon(),
    )
    .await
    .unwrap();
    db.commit().await.unwrap();
}

fn told_of(events: &[crate::push::model::PushEvent]) -> Vec<(&str, &str)> {
    events
        .iter()
        .map(|event| (event.key.as_str(), event.value.as_str()))
        .collect()
}

const CLOSES: &[&str] = &["actions", "task_progress", "closed_withdrawal"];

#[tokio::test]
async fn closing_a_review_by_hand_withdraws_it_once_and_reopening_notifies_again() {
    let (factory, wait, key) = reviewing(CLOSES).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    release(&factory, &wait, true).await;
    let closed = sent_after(&factory, ChangeOrigin::User).await;

    assert_eq!(told_of(&closed), [(key.as_str(), "withdraw")]);
    assert_eq!(
        closed[0].channel,
        crate::push::model::Channel::AgentQuestion
    );
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    release(&factory, &wait, false).await;
    let again = sent_after(&factory, ChangeOrigin::Agent).await;
    assert_eq!(told_of(&again), [(key.as_str(), "")]);
}

#[tokio::test]
async fn an_app_that_cannot_take_it_down_is_sent_nothing_when_a_review_closes() {
    let (factory, wait, _) = reviewing(&["actions", "task_progress"]).await;
    sent_after(&factory, ChangeOrigin::Agent).await;

    release(&factory, &wait, true).await;

    assert!(sent_after(&factory, ChangeOrigin::Agent).await.is_empty());
}

#[tokio::test]
async fn beginning_an_overdue_task_withdraws_it_and_pausing_announces_nothing() {
    use crate::tasks::model::TaskStatus;
    let (factory, task) = overdue_board(CLOSES).await;
    let key = format!("overdue:{task}");
    sent_after(&factory, ChangeOrigin::Agent).await;

    set_status(&factory, &task, TaskStatus::InProgress).await;
    let begun = sent_after(&factory, ChangeOrigin::User).await;

    assert!(told_of(&begun).contains(&(key.as_str(), "settled")));
    assert!(told_of(&begun).contains(&(format!("progress:{task}").as_str(), "")));
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    set_status(&factory, &task, TaskStatus::Todo).await;
    let paused = sent_after(&factory, ChangeOrigin::Agent).await;
    assert_eq!(
        told_of(&paused),
        [(format!("progress:{task}").as_str(), "withdraw")]
    );

    set_status(&factory, &task, TaskStatus::Done).await;
    let done = sent_after(&factory, ChangeOrigin::User).await;
    assert_eq!(told_of(&done), [(key.as_str(), "withdraw")]);
}

#[tokio::test]
async fn one_that_becomes_overdue_while_in_progress_is_told_and_stays() {
    use crate::tasks::model::TaskStatus;
    let (factory, task) = overdue_board(CLOSES).await;
    set_status(&factory, &task, TaskStatus::InProgress).await;

    let first = sent_after(&factory, ChangeOrigin::Agent).await;

    assert!(told_of(&first).contains(&(format!("overdue:{task}").as_str(), "begun")));
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());
}

/// A device that takes closed notifications down, told of a waiting Commitment.
async fn asked_of() -> (
    crate::database::session::SessionFactory,
    crate::nodes::id::NodeId,
    String,
) {
    let supports: Vec<String> = ["actions", "commitment_due", "closed_withdrawal"]
        .map(str::to_owned)
        .to_vec();
    let (factory, key) = committed(&supports).await;
    let first = sent_after(&factory, ChangeOrigin::Time).await;
    assert_eq!(told_of(&first), [(key.as_str(), "")]);
    let id = key.trim_start_matches("commitment:").parse().unwrap();
    (factory, id, key)
}

async fn amend(
    factory: &crate::database::session::SessionFactory,
    commitment: &crate::nodes::id::NodeId,
    request: crate::tasks::model::UpdateCommitmentRequest,
) {
    let mut db = factory.begin().await.unwrap();
    crate::nodes::write::update_commitment(&mut db, commitment, request, noon())
        .await
        .unwrap();
    db.commit().await.unwrap();
}

fn judged(verdict: crate::tasks::model::Verdict) -> crate::tasks::model::UpdateCommitmentRequest {
    crate::tasks::model::UpdateCommitmentRequest {
        verdict: Some(verdict),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_verdict_elsewhere_withdraws_it_once_and_clearing_it_announces_nothing() {
    use crate::tasks::model::Verdict;
    let (factory, id, key) = asked_of().await;

    amend(&factory, &id, judged(Verdict::Broken)).await;
    let closed = sent_after(&factory, ChangeOrigin::User).await;

    assert_eq!(told_of(&closed), [(key.as_str(), "settled")]);
    assert_eq!(
        closed[0].channel,
        crate::push::model::Channel::CommitmentDue
    );
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    amend(&factory, &id, judged(Verdict::Unresolved)).await;
    assert!(sent_after(&factory, ChangeOrigin::Agent).await.is_empty());
}

#[tokio::test]
async fn a_snoozed_commitment_that_got_a_verdict_does_not_come_back() {
    use crate::tasks::model::Verdict;
    let (factory, id, key) = asked_of().await;
    let mut db = factory.begin().await.unwrap();
    remind(&mut db, "phone", &key, noon(), Some(60))
        .await
        .unwrap();
    db.commit().await.unwrap();

    amend(&factory, &id, judged(Verdict::Kept)).await;
    sent_after(&factory, ChangeOrigin::User).await;
    let later = noon() + chrono::TimeDelta::hours(3);

    assert!(owed(&factory, later, ChangeOrigin::Time, Some(noon()))
        .await
        .is_empty());
}

#[tokio::test]
async fn a_snooze_outlasts_a_look_while_the_commitment_still_waits() {
    let (factory, _, key) = asked_of().await;
    let mut db = factory.begin().await.unwrap();
    remind(&mut db, "phone", &key, noon(), Some(60))
        .await
        .unwrap();
    db.commit().await.unwrap();

    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());
    let later = noon() + chrono::TimeDelta::hours(2);

    assert_eq!(
        told_of(&owed(&factory, later, ChangeOrigin::Time, Some(noon())).await),
        [(key.as_str(), "")]
    );
}

#[tokio::test]
async fn a_window_moved_ahead_asks_again_when_it_ends() {
    use crate::tasks::model::{TimeScope, UpdateCommitmentRequest, Verdict};
    let (factory, id, key) = asked_of().await;
    amend(&factory, &id, judged(Verdict::Kept)).await;
    sent_after(&factory, ChangeOrigin::User).await;

    let today = crate::scopes::key::ScopeKey::Day {
        date: noon().date(),
    };
    let moved = UpdateCommitmentRequest {
        verdict: Some(Verdict::Unresolved),
        time_scope: Some(Some(TimeScope::single(today))),
        ..Default::default()
    };
    amend(&factory, &id, moved).await;
    assert!(sent_after(&factory, ChangeOrigin::User).await.is_empty());
    let tomorrow = noon() + chrono::TimeDelta::days(1);

    assert_eq!(
        told_of(&owed(&factory, tomorrow, ChangeOrigin::Time, Some(noon())).await),
        [(key.as_str(), "")]
    );
}

/// A device told the capacity lock is set.
async fn told_locked() -> crate::database::session::SessionFactory {
    let factory = factory().await;
    let mut db = factory.begin().await.unwrap();
    set_capacity(&mut db, false).await;
    let supports = vec!["closed_withdrawal".to_owned()];
    register_device(&mut db, "phone", "t", &supports, noon())
        .await
        .unwrap();
    set_capacity(&mut db, true).await;
    db.commit().await.unwrap();
    let locked = sent_after(&factory, ChangeOrigin::Agent).await;
    assert_eq!(told_of(&locked), [("capacity", "locked")]);
    factory
}

async fn lock(factory: &crate::database::session::SessionFactory, locked: bool) {
    let mut db = factory.begin().await.unwrap();
    set_capacity(&mut db, locked).await;
    db.commit().await.unwrap();
}

#[tokio::test]
async fn unlocking_by_hand_withdraws_the_lock_until_the_push_service_takes_it() {
    let factory = told_locked().await;
    lock(&factory, false).await;

    let unsent = owed(&factory, noon(), ChangeOrigin::User, None).await;
    let retried = sent_after(&factory, ChangeOrigin::Time).await;

    assert_eq!(told_of(&unsent), [("capacity", "withdraw")]);
    assert_eq!(unsent, retried, "the user's own unlock is never announced");
    assert!(sent_after(&factory, ChangeOrigin::Time).await.is_empty());

    lock(&factory, true).await;
    let again = sent_after(&factory, ChangeOrigin::Agent).await;
    assert_eq!(told_of(&again), [("capacity", "locked")]);
}

#[tokio::test]
async fn a_lock_that_ends_by_itself_says_so_in_place_of_the_lock() {
    let factory = told_locked().await;
    lock(&factory, false).await;

    let cleared = sent_after(&factory, ChangeOrigin::Time).await;

    assert_eq!(told_of(&cleared), [("capacity", "clear")]);
}

#[path = "tests/news.rs"]
mod news;

#[path = "tests/overdue.rs"]
mod overdue;
