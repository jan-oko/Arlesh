use std::time::Duration;

use arlesh_core::push::model::{Channel, Content, Gone};

use super::*;
use crate::push_action::Failure;

fn event(key: &str) -> PushEvent {
    PushEvent {
        key: key.into(),
        value: String::new(),
        channel: Channel::AgentQuestion,
        task: Some("task-1".into()),
        title: Some("Fix it".into()),
        content: Content {
            body: Some("Which one?".into()),
            ..Content::default()
        },
    }
}

const SETTING: Setting = Setting {
    stays: Duration::from_secs(3),
    local: true,
};

#[test]
fn there_is_one_window_for_a_wait_and_pressing_again_brings_it_forward() {
    let mut composer = Composer::default();

    let first = composer.open(event("question:a"), Action::Reply);
    let again = composer.open(event("question:a"), Action::Reply);
    let other = composer.open(event("question:b"), Action::Reply);

    assert_eq!(first, Opening::Build("reply-1".into()));
    assert_eq!(again, Opening::Raise("reply-1".into()));
    assert_eq!(other, Opening::Build("reply-2".into()));
}

#[test]
fn typed_text_is_kept_for_the_wait_until_it_is_sent() {
    let mut composer = Composer::default();
    composer.open(event("question:a"), Action::Reply);
    composer.draft("reply-1", "half an ans".into());

    assert!(composer.closed("reply-1").is_some());
    composer.open(event("question:a"), Action::Reply);
    assert_eq!(composer.draft_of("reply-2"), "half an ans");

    composer.sent("reply-2");
    assert!(composer.closed("reply-2").is_none());
    composer.open(event("question:a"), Action::Reply);
    assert_eq!(composer.draft_of("reply-3"), "");
}

#[test]
fn a_wait_no_longer_on_the_board_is_shown_as_told_and_cannot_be_sent() {
    let composing = Composing {
        event: event("question:00000000-0000-0000-0000-000000000001"),
        action: Action::Reply,
    };

    let (view, basis) = view_of(&MindmapLoad::default(), &composing, "kept".into());

    assert!(!view.open);
    assert_eq!(view.heading, "Which one?");
    assert_eq!(view.task, "Fix it");
    assert_eq!(view.draft, "kept");
    assert_eq!(basis, None);
}

#[test]
fn only_a_send_that_landed_closes_the_window() {
    let composing = Composing {
        event: event("question:a"),
        action: Action::Reply,
    };
    let of = |answer| result_of(&composing, &answer, SETTING);

    let done = of(Answer::Answered(ActOutcome::Done {
        note: None,
        step: Some("g".into()),
    }));
    let gone = of(Answer::Answered(ActOutcome::Gone {
        now: Gone::NotThere,
    }));
    let failed = of(Answer::Failed(Failure::NotReached));

    assert!(done.sent && done.line.is_none());
    assert!(!gone.sent && gone.gone && gone.line.is_some());
    assert!(!failed.sent && !failed.gone && failed.line.is_some());
}

#[test]
fn an_open_question_shows_the_boards_words_in_full_and_can_be_sent() {
    let id = "00000000-0000-0000-0000-000000000001";
    let wait = serde_json::json!({
        "id": id, "title": "Which one?", "parent_type": "task",
        "parent_id": "00000000-0000-0000-0000-000000000002", "status": "pending",
        "archival": "live", "time_scope": null, "tag_ids": [], "position": 1,
        "is_private": false, "agentic": true, "agentic_note": "The long note"
    });
    let load = MindmapLoad {
        expectations: vec![serde_json::from_value(wait).unwrap()],
        ..MindmapLoad::default()
    };
    let composing = Composing {
        event: event(&format!("question:{id}")),
        action: Action::Reply,
    };

    let (view, _) = view_of(&load, &composing, String::new());

    assert!(view.open);
    assert_eq!(view.heading, "Which one?");
    assert_eq!(view.details, "The long note");
    assert!(!view.requests_changes);
}

#[test]
fn each_reply_window_open_at_once_has_a_title_of_its_own() {
    let first = title_for("Arlesh", &[]);
    let second = title_for("Arlesh", std::slice::from_ref(&first));

    assert_eq!(first, "Reply \u{2014} Arlesh");
    assert_eq!(second, "Reply \u{2014} Arlesh (2)");
    assert_eq!(title_for("Arlesh", &[second]), first);
}
