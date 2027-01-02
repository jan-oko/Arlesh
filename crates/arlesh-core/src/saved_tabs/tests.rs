//! The four writes against a database.

use super::*;
use crate::capacity::blocks::Blocking;
use crate::database::open::{open, OpenMode};
use crate::database::session::SessionFactory;
use crate::domains::model::DomainId;
use crate::error::{WireError, WireErrorKind};
use crate::nodes::id::tid;
use crate::undo::stacks::UndoStacks;
use crate::undo::{close_gesture, undo};
use std::sync::atomic::{AtomicU32, Ordering};

/// Distinguishes the scratch directories of tests running concurrently in one process.
static NEXT_DIRECTORY: AtomicU32 = AtomicU32::new(0);

fn now() -> NaiveDateTime {
    crate::clock::now()
}

async fn factory() -> SessionFactory {
    let directory = std::env::temp_dir().join(format!(
        "arlesh-saved-tabs-test-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    open(
        &directory.join("arlesh.db"),
        OpenMode::Write {
            client: "test".parse().unwrap(),
            force: false,
        },
    )
    .await
    .unwrap()
}

async fn session() -> Db<Transactional> {
    factory().await.begin().await.unwrap()
}

/// Fields and spacing no build knows, which have to come back byte for byte.
const SETUP: &str = r#"{ "view":{"view":"gantt"},  "zoom": 2.50, "é": [] }"#;

fn content(name: &str) -> SavedTabContent {
    SavedTabContent {
        name: name.to_string(),
        place: Some(SavedTabPlace {
            kind: "domain".to_string(),
            id: tid(77).to_string(),
        }),
        setup: SETUP.to_string(),
    }
}

async fn save(db: &mut Db<Transactional>, number: i64, position: Option<i64>) -> SavedTab {
    let request = CreateSavedTabRequest {
        id: tid(number),
        content: content(&format!("tab {number}")),
        position,
    };
    create_saved_tab(db, request, now()).await.unwrap()
}

async fn listed(db: &mut Db<Transactional>) -> Vec<(RowId, i64)> {
    positions(db).await.unwrap()
}

#[tokio::test]
async fn a_saved_tab_comes_back_as_it_was_written() {
    let mut db = session().await;

    let saved = save(&mut db, 1, None).await;

    assert_eq!(db.saved_tabs().list().await.unwrap(), vec![saved.clone()]);
    assert_eq!(saved.content(), content("tab 1"));
    assert_eq!(saved.setup, SETUP);
}

#[tokio::test]
async fn the_whole_board_is_a_place_of_its_own() {
    let mut db = session().await;
    let request = CreateSavedTabRequest {
        id: tid(1),
        content: SavedTabContent {
            place: None,
            ..content("All")
        },
        position: None,
    };

    create_saved_tab(&mut db, request, now()).await.unwrap();

    assert_eq!(db.saved_tabs().list().await.unwrap()[0].place, None);
}

#[tokio::test]
async fn creating_twice_with_one_id_writes_once() {
    let mut db = session().await;
    let first = save(&mut db, 1, None).await;
    let again = CreateSavedTabRequest {
        id: tid(1),
        content: content("another name"),
        position: Some(0),
    };

    let answer = create_saved_tab(&mut db, again, now()).await.unwrap();

    assert_eq!(answer, first);
    assert_eq!(db.saved_tabs().list().await.unwrap(), vec![first]);
}

#[tokio::test]
async fn new_ones_go_last_and_a_restored_one_takes_its_position_back() {
    let mut db = session().await;
    for number in 1..=3 {
        save(&mut db, number, None).await;
    }
    delete_saved_tab(&mut db, tid(2)).await.unwrap();

    save(&mut db, 2, Some(1)).await;
    save(&mut db, 4, Some(1)).await;

    assert_eq!(
        listed(&mut db).await,
        [(tid(1), 0), (tid(4), 1), (tid(2), 2), (tid(3), 3)]
    );
}

#[tokio::test]
async fn an_update_replaces_the_content_and_not_the_position() {
    let mut db = session().await;
    save(&mut db, 1, None).await;
    save(&mut db, 2, None).await;
    let request = UpdateSavedTabRequest {
        content: content("renamed"),
        expected: Some(content("tab 2")),
    };

    let updated = update_saved_tab(&mut db, tid(2), request).await.unwrap();

    assert_eq!(updated.content(), content("renamed"));
    assert_eq!(updated.position, 1);
}

#[tokio::test]
async fn an_expectation_that_no_longer_holds_writes_nothing() {
    let mut db = session().await;
    let saved = save(&mut db, 1, None).await;
    let request = UpdateSavedTabRequest {
        content: content("mine"),
        expected: Some(content("what it was before")),
    };

    let error = update_saved_tab(&mut db, tid(1), request)
        .await
        .unwrap_err();

    let wire = WireError::from_error(error);
    assert_eq!(wire.kind(), WireErrorKind::InvalidRequest);
    assert_eq!(
        wire.details(),
        Some(&serde_json::json!({ "reason": "changed_since" }))
    );
    assert_eq!(db.saved_tabs().list().await.unwrap(), vec![saved]);
}

#[tokio::test]
async fn a_row_that_is_gone_is_not_found_and_deleting_it_again_is_fine() {
    let mut db = session().await;
    save(&mut db, 1, None).await;
    delete_saved_tab(&mut db, tid(1)).await.unwrap();
    delete_saved_tab(&mut db, tid(1)).await.unwrap();

    let request = UpdateSavedTabRequest {
        content: content("late"),
        expected: None,
    };
    let update = update_saved_tab(&mut db, tid(1), request).await;
    let moving = move_saved_tab(&mut db, tid(1), MoveSavedTabRequest::default()).await;

    for error in [update.map(|_| ()), moving] {
        let wire = WireError::from_error(error.unwrap_err());
        assert_eq!(wire.kind(), WireErrorKind::NotFound);
    }
}

#[tokio::test]
async fn a_refused_content_writes_nothing() {
    let mut db = session().await;
    let request = CreateSavedTabRequest {
        id: tid(1),
        content: content("   "),
        position: None,
    };

    let error = create_saved_tab(&mut db, request, now()).await.unwrap_err();

    assert_eq!(
        WireError::from_error(error).kind(),
        WireErrorKind::InvalidRequest
    );
    assert!(db.saved_tabs().list().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_move_renumbers_the_list() {
    let mut db = session().await;
    for number in 1..=3 {
        save(&mut db, number, None).await;
    }
    let request = MoveSavedTabRequest {
        after: None,
        before: Some(tid(1)),
    };

    move_saved_tab(&mut db, tid(3), request).await.unwrap();

    assert_eq!(
        listed(&mut db).await,
        [(tid(3), 0), (tid(1), 1), (tid(2), 2)]
    );
}

#[tokio::test]
async fn deleting_the_place_leaves_the_saved_tab() {
    let mut db = session().await;
    let aspect = db.domains().list(None).await.unwrap()[0].id;
    let project = db
        .domains()
        .create(crate::domains::model::CreateDomainRequest {
            id: None,
            title: "Place".into(),
            description: None,
            subtype: crate::domains::model::DomainSubtype::Project,
            parent_id: Some(aspect),
            status: None,
            knowledge_base_directory: None,
        })
        .await
        .unwrap()
        .id;
    let mut request = CreateSavedTabRequest {
        id: tid(1),
        content: content("there"),
        position: None,
    };
    request.content.place = Some(SavedTabPlace {
        kind: "domain".into(),
        id: project.to_string(),
    });
    let saved = create_saved_tab(&mut db, request, now()).await.unwrap();

    db.domains().delete(DomainId(project)).await.unwrap();

    assert_eq!(db.saved_tabs().list().await.unwrap(), vec![saved]);
}

#[tokio::test]
async fn a_saved_tab_write_leaves_the_undo_stack_as_it_was() {
    let factory = factory().await;
    let stacks = UndoStacks::default();
    let mut db = factory.begin().await.unwrap();
    db.undo().open_gesture().await.unwrap();

    save(&mut db, 1, None).await;
    save(&mut db, 2, None).await;
    move_saved_tab(&mut db, tid(2), MoveSavedTabRequest::default())
        .await
        .unwrap();
    let update = UpdateSavedTabRequest {
        content: content("renamed"),
        expected: None,
    };
    update_saved_tab(&mut db, tid(1), update).await.unwrap();
    delete_saved_tab(&mut db, tid(2)).await.unwrap();
    db.commit().await.unwrap();

    let closed = close_gesture(&factory, &stacks).await.unwrap();

    assert_eq!(closed.undoable, None);
    assert!(!closed.wrote, "the journal saw none of it");
    assert_eq!(undo(&factory, &stacks).await.unwrap(), None);
}

#[tokio::test]
async fn only_the_app_board_carries_the_list() {
    let mut db = session().await;
    let saved = save(&mut db, 1, None).await;

    let app = crate::mindmap::board(&mut db, now(), Blocking::default())
        .await
        .unwrap();
    // What the MCP, its snapshot and the wait stream read.
    let agent = crate::mindmap::load_blocked(&mut db, now(), Blocking::default())
        .await
        .unwrap();

    assert_eq!(app.saved_tabs, vec![saved]);
    assert!(agent.saved_tabs.is_empty());
}
