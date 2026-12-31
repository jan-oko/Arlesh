//! A press in Standalone, straight to the core.

use std::sync::Arc;

use arlesh_core::push::model::{ActRequest, Action};

use super::*;
use crate::notifications::{Deliver, Notice};

struct Silent;

impl Deliver for Silent {
    fn show(&self, _notice: &Notice) {}
}

#[tokio::test]
async fn ask_later_on_a_board_not_yet_read_says_it_is_not_there() {
    let dir = std::env::temp_dir().join(format!("arlesh-press-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let service = Notifications::new(&dir, Arc::new(Silent));
    let writer = Writer::Server(dir.clone());

    let asked = perform(Work::AskLater("commitment:1".into()), &writer, &service).await;
    let cancelled = perform(
        Work::Undo {
            key: "commitment:1".into(),
            step: None,
        },
        &writer,
        &service,
    )
    .await;

    assert!(matches!(asked, Answer::Answered(ActOutcome::Gone { .. })));
    assert_eq!(cancelled, Answer::Took(UndoOutcome::Stale));
}

#[tokio::test]
async fn a_client_with_no_server_is_told_so() {
    let dir = std::env::temp_dir().join(format!("arlesh-press-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let service = Notifications::new(&dir, Arc::new(Silent));
    let press = Work::Act(ActRequest {
        key: "capacity".into(),
        action: Action::Unlock,
        basis: None,
        text: None,
    });

    let answer = perform(press, &Writer::Server(dir), &service).await;

    assert_eq!(answer, Answer::Failed(Failure::SignedOut));
}

#[cfg(feature = "standalone")]
#[tokio::test]
async fn a_standalone_press_writes_through_the_core_and_undo_takes_it_back() {
    use crate::backend::{sqlite::SqliteBackend, tasks::TasksPort, undo::UndoPort};
    use arlesh_core::{database::session::SessionFactory, mindmap::publisher::ChangeEvent};

    let dir = std::env::temp_dir().join(format!("arlesh-press-local-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let url = format!("sqlite://{}?mode=rwc", dir.join("arlesh.db").display());
    let pool = arlesh_core::database::connect(&url).await.unwrap();
    arlesh_core::database::run_migrations(&pool).await.unwrap();
    let backend = Arc::new(SqliteBackend::new(
        SessionFactory::new(pool),
        arlesh_core::undo::stacks::UndoStacks::new(),
        Arc::new(|_: &ChangeEvent| {}),
        &tokio::runtime::Handle::current(),
    ));
    let request = serde_json::from_value(serde_json::json!({
        "title": "Pressed", "parent_type": "domain",
        "parent_id": arlesh_core::database::row_ids::new_id("domain", 1)
    }))
    .unwrap();
    backend.open_gesture().await.unwrap();
    let id = backend.create_task(request).await.unwrap().id;
    backend.close_gesture().await.unwrap();
    let service = Notifications::new(&dir, Arc::new(Silent));
    let writer = Writer::Local(Arc::clone(&backend));
    assert!(writer.is_local());
    let key = format!("overdue:{id}");
    let done = |basis| {
        Work::Act(ActRequest {
            key: key.clone(),
            action: Action::Done,
            basis,
            text: None,
        })
    };
    let basis = match perform(done(None), &writer, &service).await {
        Answer::Answered(ActOutcome::Changed { offer, .. }) => offer.basis,
        other => panic!("expected changed, got {other:?}"),
    };

    let step = match perform(done(basis), &writer, &service).await {
        Answer::Answered(ActOutcome::Done { step, .. }) => step,
        other => panic!("expected done, got {other:?}"),
    };
    let undone = perform(
        Work::Undo {
            key: key.clone(),
            step,
        },
        &writer,
        &service,
    )
    .await;
    let unreadable = perform(
        Work::Act(ActRequest {
            key: "nothing".into(),
            action: Action::Done,
            basis: None,
            text: None,
        }),
        &writer,
        &service,
    )
    .await;

    assert_eq!(undone, Answer::Took(UndoOutcome::Undone));
    assert_eq!(unreadable, Answer::Failed(Failure::Rejected));
}
