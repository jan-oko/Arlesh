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
