//! What a message to an app that draws buttons carries, and how it is kept within what FCM takes.
//! See `docs/spec/notifications.md`, *The message*.

use crate::{mindmap::model::MindmapLoad, tasks::rules::review::links_pull_request};

use super::{
    super::model::{Action, PushEvent, SentEntry, WaitShape, SUPPORTS_KEY},
    actions::{self, HandLock},
    key::FactKey,
    subject,
};

/// The most bytes of keys and values a message's data holds, in UTF-8. FCM takes 4096.
pub const MAX_DATA_BYTES: usize = 3800;

/// The most bytes a title takes of them.
pub const MAX_TITLE_BYTES: usize = 400;

/// Whether the device that was told `sent` registered an app that supports `feature`.
pub fn supports(sent: &[SentEntry], feature: &str) -> bool {
    sent.iter()
        .filter(|entry| entry.key == SUPPORTS_KEY)
        .any(|entry| entry.value.split(',').any(|held| held == feature))
}

/// Gives `event` its buttons and, for an agent's wait, its text, read off `load`, and cuts it to
/// fit. `locks` are the hand locks holding the capacity lock set.
pub fn dress(event: &mut PushEvent, load: &MindmapLoad, locks: &[HandLock]) {
    let Some(key) = FactKey::parse(&event.key) else {
        return;
    };
    if let Some(subject) = subject::subject_of(load, &key, locks) {
        let offer = actions::offer(&subject);
        event.content.actions = offer.actions;
        event.content.basis = offer.basis;
    }
    if let FactKey::Question(id) = &key {
        if let Some(wait) = load.expectations.iter().find(|wait| wait.id == *id) {
            let note = wait.agentic_note.as_deref().unwrap_or_default();
            event.content.body = Some(format!("{}\n\n{note}", wait.title).trim().to_owned());
            event.content.kind = Some(match wait.review {
                Some(_) => WaitShape::Review,
                None => WaitShape::Question,
            });
            event.content.merges = wait.review.as_ref().is_some_and(|review| {
                links_pull_request(review.links.iter().map(|link| link.url.as_str()))
            });
        }
    }
    fit(event);
}

/// `text`'s longest start of at most `bytes` bytes that ends on a character.
fn start_of(text: &str, bytes: usize) -> &str {
    let mut end = bytes.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The bytes `event`'s data takes without its text.
fn bytes_without_body(event: &PushEvent) -> usize {
    let content = &event.content;
    let actions: Vec<&str> = content
        .actions
        .iter()
        .map(|action| action.as_str())
        .collect();
    let mut fields = vec![
        ("channel", event.channel.as_str().to_owned()),
        ("tag", event.key.clone()),
    ];
    fields.extend(event.task.clone().map(|task| ("task", task)));
    fields.extend(event.title.clone().map(|title| ("title", title)));
    if !actions.is_empty() {
        fields.push(("actions", actions.join(",")));
    }
    fields.extend(content.basis.clone().map(|basis| ("basis", basis)));
    if let Some(kind) = content.kind {
        let kind = match kind {
            WaitShape::Question => "question",
            WaitShape::Review => "review",
        };
        fields.push(("kind", kind.to_owned()));
    }
    if content.merges {
        fields.push(("merges", "1".to_owned()));
    }
    fields
        .iter()
        .map(|(name, value)| name.len() + value.len())
        .sum()
}

/// Cuts `event`'s title, then its text, to what a message takes. A question that had to be cut
/// loses **Reply**: an answer needs the whole question.
pub fn fit(event: &mut PushEvent) {
    if let Some(title) = &mut event.title {
        *title = start_of(title, MAX_TITLE_BYTES).to_owned();
    }
    let Some(body) = event.content.body.take() else {
        return;
    };
    let room = MAX_DATA_BYTES.saturating_sub(bytes_without_body(event) + "body".len());
    if body.len() <= room {
        event.content.body = Some(body);
        return;
    }
    let room = room.saturating_sub("cut".len() + "1".len());
    event.content.body = Some(start_of(&body, room).to_owned());
    event.content.cut = true;
    if event.content.kind == Some(WaitShape::Question) {
        event
            .content
            .actions
            .retain(|action| *action != Action::Reply);
    }
}

#[cfg(test)]
mod tests;
