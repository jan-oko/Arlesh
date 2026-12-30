//! The byte budget, and what a device supports.

use super::*;
use crate::push::model::{Channel, Content};

fn question(title: &str, body: &str) -> PushEvent {
    PushEvent {
        key: "question:12".into(),
        value: String::new(),
        channel: Channel::AgentQuestion,
        task: Some("task-7".into()),
        title: Some(title.into()),
        content: Content {
            actions: vec![Action::Reply],
            kind: Some(WaitShape::Question),
            body: Some(body.into()),
            ..Content::default()
        },
    }
}

fn bytes(event: &PushEvent) -> usize {
    let body = event
        .content
        .body
        .as_ref()
        .map_or(0, |body| "body".len() + body.len());
    let cut = if event.content.cut { "cut1".len() } else { 0 };
    bytes_without_body(event) + body + cut
}

#[test]
fn a_short_question_is_sent_whole_with_its_reply() {
    let mut event = question("Pick a name", "Which one?");

    fit(&mut event);

    assert_eq!(event.content.body.as_deref(), Some("Which one?"));
    assert!(!event.content.cut);
    assert_eq!(event.content.actions, [Action::Reply]);
}

#[test]
fn a_long_hebrew_question_is_cut_between_characters_and_loses_reply() {
    let mut event = question("Pick a name", &"\u{05e9}".repeat(3000));

    fit(&mut event);

    assert!(event.content.cut);
    assert!(event.content.actions.is_empty());
    assert!(bytes(&event) <= MAX_DATA_BYTES);
    assert!(bytes(&event) > MAX_DATA_BYTES - 20);
}

#[test]
fn a_long_review_keeps_both_its_buttons() {
    let mut event = question("Work", &"x".repeat(5000));
    event.content.kind = Some(WaitShape::Review);
    event.content.actions = vec![Action::Approve, Action::RequestChanges];

    fit(&mut event);

    assert!(event.content.cut);
    assert_eq!(event.content.actions.len(), 2);
    assert!(bytes(&event) <= MAX_DATA_BYTES);
}

#[test]
fn a_title_of_emoji_is_cut_between_characters() {
    let mut event = question(&"\u{1f600}".repeat(200), "?");

    fit(&mut event);

    assert_eq!(event.title, Some("\u{1f600}".repeat(100)));
}

#[test]
fn what_a_device_supports_is_read_off_its_reserved_row() {
    let row = |value: &str| {
        vec![SentEntry {
            key: SUPPORTS_KEY.into(),
            value: value.into(),
        }]
    };
    assert!(supports(&row("actions,commitment_due"), "actions"));
    assert!(!supports(&row(""), "actions"));
    assert!(!supports(&[], "actions"));
}
