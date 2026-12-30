//! The reply windows: which wait each is for, what was typed into it, and what a send comes to.
//! Pure; [`crate::commands::reply_window`] makes the windows. See `docs/spec/notifications.md`,
//! *The reply window*.

use std::collections::HashMap;

use arlesh_core::{
    mindmap::model::MindmapLoad,
    push::{
        model::{ActOutcome, Action, PushEvent},
        rules::{actions, key::FactKey, subject},
    },
};
use serde::Serialize;

use super::look::{self, Button, Card, Setting};
use crate::push_action::Answer;

/// The title of a new reply window of an app titled `base`, one none of the `taken` ones has.
pub fn title_for(base: &str, taken: &[String]) -> String {
    let first = format!("Reply \u{2014} {base}");
    let mut title = first.clone();
    let mut number = 1;
    while taken.contains(&title) {
        number += 1;
        title = format!("{first} ({number})");
    }
    title
}

#[cfg(test)]
mod tests;

/// What one reply window is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composing {
    /// The notification it was opened from.
    pub event: PushEvent,
    /// **Reply** or **Request changes**.
    pub action: Action,
}

/// What to do to show the window for a wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// The window with this label is open: bring it forward.
    Raise(String),
    /// Build one under this label.
    Build(String),
}

/// What a reply window shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplyView {
    /// The Task's title.
    pub task: String,
    /// The question, or the review's title.
    pub heading: String,
    /// What the agent wrote under it.
    pub details: String,
    /// Whether the text asks for changes to a review rather than answering a question.
    pub requests_changes: bool,
    /// What was typed for this wait before and not sent.
    pub draft: String,
    /// Whether it can still be sent: `false` once it was answered or withdrawn elsewhere.
    pub open: bool,
}

/// What a send comes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SendResult {
    /// Whether it is over: the window closes.
    pub sent: bool,
    /// Why not, when it is not.
    pub line: Option<String>,
    /// Whether nothing can be sent any more.
    pub gone: bool,
}

/// The reply windows of this run, and the texts typed for waits and not sent.
#[derive(Debug, Default)]
pub struct Composer {
    open: HashMap<String, Composing>,
    drafts: HashMap<String, String>,
    made: u64,
}

impl Composer {
    /// The window for `event`'s wait: the one open for it, or a new one.
    pub fn open(&mut self, event: PushEvent, action: Action) -> Opening {
        let composing = Composing { event, action };
        let held = self
            .open
            .iter_mut()
            .find(|(_, held)| held.event.key == composing.event.key);
        if let Some((label, held)) = held {
            *held = composing;
            return Opening::Raise(label.clone());
        }
        self.made += 1;
        let label = format!("{}{}", crate::windows::REPLY_LABEL_PREFIX, self.made);
        self.open.insert(label.clone(), composing);
        Opening::Build(label)
    }

    /// What the window `label` is for.
    pub fn get(&self, label: &str) -> Option<Composing> {
        self.open.get(label).cloned()
    }

    /// The window `label` now shows the wait as `basis` has it: a send is checked against that.
    pub fn read(&mut self, label: &str, basis: Option<String>) {
        if let Some(composing) = self.open.get_mut(label) {
            composing.event.content.basis = basis;
        }
    }

    /// Keeps what is typed in the window `label`.
    pub fn draft(&mut self, label: &str, text: String) {
        if let Some(composing) = self.open.get(label) {
            self.drafts.insert(composing.event.key.clone(), text);
        }
    }

    /// What was typed for the wait of the window `label`.
    pub fn draft_of(&self, label: &str) -> String {
        self.open
            .get(label)
            .and_then(|composing| self.drafts.get(&composing.event.key))
            .cloned()
            .unwrap_or_default()
    }

    /// The window `label` sent its text, so nothing of it is kept.
    pub fn sent(&mut self, label: &str) {
        if let Some(composing) = self.open.remove(label) {
            self.drafts.remove(&composing.event.key);
        }
    }

    /// The window `label` closed with nothing sent: what it was for, to bring its notification
    /// back. The text is kept for the next window on the same wait.
    pub fn closed(&mut self, label: &str) -> Option<Composing> {
        self.open.remove(label)
    }
}

/// What the window for `composing` shows of the board `load`, and the basis a send is to be checked
/// against while the wait is still open.
pub fn view_of(
    load: &MindmapLoad,
    composing: &Composing,
    draft: String,
) -> (ReplyView, Option<String>) {
    let event = &composing.event;
    let key = FactKey::parse(&event.key);
    let offer = key
        .as_ref()
        .and_then(|key| subject::subject_of(load, key, &[]))
        .map(|subject| actions::offer(&subject));
    let wait = match &key {
        Some(FactKey::Question(id)) => load.expectations.iter().find(|wait| wait.id == *id),
        _ => None,
    };
    let open = wait.is_some()
        && offer
            .as_ref()
            .is_some_and(|offer| offer.actions.contains(&composing.action));
    // A wait that left the board is shown as the notification had it.
    let told = event.content.body.clone().unwrap_or_default();
    let (heading, details) = wait.map_or((told, String::new()), |wait| {
        let note = wait.agentic_note.clone().unwrap_or_default();
        (wait.title.clone(), note)
    });
    let view = ReplyView {
        task: event.title.clone().unwrap_or_default(),
        heading,
        details,
        requests_changes: composing.action == Action::RequestChanges,
        draft,
        open,
    };
    (view, offer.filter(|_| open).and_then(|offer| offer.basis))
}

/// What `answer` to a send of `composing` comes to for its window, in the notification's words.
pub fn result_of(composing: &Composing, answer: &Answer, setting: Setting) -> SendResult {
    let sent = matches!(
        answer,
        Answer::Answered(ActOutcome::Done { .. } | ActOutcome::Already { .. })
    );
    let mut card = Card {
        event: composing.event.clone(),
        step: None,
    };
    let look = look::answered(&mut card, Button::Press(composing.action), answer, setting);
    SendResult {
        sent,
        line: look.line.filter(|_| !sent),
        gone: matches!(answer, Answer::Answered(ActOutcome::Gone { .. })),
    }
}
