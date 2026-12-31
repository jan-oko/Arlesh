//! What a notification reads at each point of a press: the desktop's copy of the phone's
//! `PushLook.kt`. Words and buttons only; which buttons the board allows is the core's
//! (`push::rules::actions`), and the rule here is only what to keep on screen
//! (`docs/spec/notifications.md`, *A press on the desktop*).

use std::time::Duration;

use arlesh_core::{
    push::model::{
        ActNote, ActOutcome, Action, ActionRefusal, Gone, Offer, PushEvent, UndoOutcome,
    },
    tasks::model::Verdict,
};

use crate::push_action::{Answer, Failure};

#[cfg(test)]
mod tests;

/// How long a notice saying why nothing was written stays.
pub const GONE_STAYS: Duration = Duration::from_secs(10);

/// A button of a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// One the rules offered.
    Press(Action),
    /// On a result: takes the press back.
    Undo,
}

impl Button {
    /// Whether it sends typed text.
    pub fn needs_text(self) -> bool {
        matches!(self, Self::Press(Action::Reply | Action::RequestChanges))
    }
}

/// What a notification tells, as it now reads: the dressed event, and the step of the press whose
/// result it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The event, with the buttons and basis the board last gave it.
    pub event: PushEvent,
    /// The press's undo step.
    pub step: Option<String>,
}

impl Card {
    /// The buttons the notification offers as it arrived, or as last redrawn.
    pub fn offered(&self) -> Vec<Button> {
        let actions = self.event.content.actions.iter();
        actions.copied().map(Button::Press).collect()
    }
}

/// What to draw of a [`Card`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    /// What happened, above the notification's own text.
    pub line: Option<String>,
    /// The buttons, in order.
    pub buttons: Vec<Button>,
    /// The button labelled *Try again*.
    pub retry: Option<Button>,
    /// How long it stays before it goes by itself, if it does.
    pub goes_after: Option<Duration>,
    /// A staged answer the press did not send.
    pub unsent: Option<String>,
}

/// How a press is worded and timed, beyond its answer.
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// How long a result stays.
    pub stays: Duration,
    /// Whether this device writes its own database, so no server can be spoken of.
    pub local: bool,
}

/// Whether a typed text is still this device's to keep after `answer`: nothing took it.
pub fn keeps_text(answer: &Answer) -> bool {
    !matches!(
        answer,
        Answer::Answered(ActOutcome::Done { .. } | ActOutcome::Already { .. })
    )
}

/// The look of `card` once `pressed` was answered with `answer`. `card` is brought up to date: the
/// title and buttons a redraw names, and the step **Undo** takes back.
pub fn answered(card: &mut Card, pressed: Button, answer: &Answer, setting: Setting) -> Look {
    if pressed == Button::Undo {
        return undone(card, answer, setting);
    }
    match answer {
        Answer::Answered(outcome) => outcome_of(card, pressed, outcome, setting),
        Answer::Failed(failure) => failed(card, pressed, *failure, setting),
        // An Undo's or a phone's answer to a button that is neither.
        Answer::Took(_) | Answer::Restoring(_) => failed(card, pressed, Failure::Failed, setting),
    }
}

/// The line of a reply or a note sent with nothing in it, over the same buttons.
pub fn nothing_typed(card: &Card) -> Look {
    Look {
        line: Some("Nothing was typed".to_owned()),
        buttons: card.offered(),
        ..Look::default()
    }
}

fn said(line: impl Into<String>) -> Look {
    Look {
        line: Some(line.into()),
        ..Look::default()
    }
}

fn passing(line: impl Into<String>, stays: Duration) -> Look {
    Look {
        goes_after: Some(stays),
        ..said(line)
    }
}

fn outcome_of(card: &mut Card, pressed: Button, outcome: &ActOutcome, setting: Setting) -> Look {
    match outcome {
        ActOutcome::Done { note, step } => {
            succeeded(card, pressed, note.as_ref(), step.clone(), setting)
        }
        ActOutcome::Already { note } => succeeded(card, pressed, note.as_ref(), None, setting),
        ActOutcome::Gone { now } => passing(gone(*now), GONE_STAYS),
        ActOutcome::Changed { title, offer } => {
            if title.is_some() {
                card.event.title.clone_from(title);
            }
            redrawn(card, offer, "This changed since".to_owned())
        }
        ActOutcome::Refused {
            reason,
            message,
            offer,
        } => redrawn(card, offer, refusal(*reason, message.as_deref())),
    }
}

fn redrawn(card: &mut Card, offer: &Offer, line: String) -> Look {
    card.event.content.actions.clone_from(&offer.actions);
    card.event.content.basis.clone_from(&offer.basis);
    Look {
        buttons: card.offered(),
        ..said(line)
    }
}

fn succeeded(
    card: &mut Card,
    pressed: Button,
    note: Option<&ActNote>,
    step: Option<String>,
    setting: Setting,
) -> Look {
    let undoable = |line: String| Look {
        buttons: vec![Button::Undo],
        ..passing(line, setting.stays)
    };
    match note {
        // The lock is not lifted while a usage window holds it, so that stays on the screen.
        Some(ActNote::UsageLimit { resets_at }) => {
            return said(format!(
                "Unlocked, but a usage limit holds until {}",
                clock(resets_at)
            ));
        }
        // Ask later wrote nothing on the board: its undo cancels the reminder, and needs no step.
        Some(ActNote::Reminder { at }) => {
            card.step = None;
            let time = at.get(11..16).unwrap_or(at);
            return undoable(format!("I'll ask again at {time}"));
        }
        _ => {}
    }
    let line = done_line(pressed).to_owned();
    let Some(step) = step else {
        return passing(line, setting.stays);
    };
    card.step = Some(step);
    let mut look = undoable(line);
    // One that names text nobody sent stays until it is read.
    if let Some(ActNote::StagedNotSent { text }) = note {
        look.unsent = Some(text.clone());
        look.goes_after = None;
    }
    look
}

fn done_line(pressed: Button) -> &'static str {
    let Button::Press(action) = pressed else {
        return "Undone";
    };
    match action {
        Action::Done => "Done",
        Action::Start => "Started",
        Action::Pause => "Paused",
        Action::Skip => "Skipped",
        Action::Kept => "Kept",
        Action::Broken => "Broken",
        // Answered with the time, above.
        Action::AskLater => "I'll ask again later",
        Action::Approve => "Approved",
        Action::RequestChanges => "Changes requested",
        Action::Reply => "Replied",
        Action::Unlock => "Unlocked",
    }
}

/// `2026-12-30T18:05:00` as `12-30 18:05`.
fn clock(instant: &str) -> String {
    instant
        .get(5..16)
        .map_or_else(|| instant.to_owned(), |part| part.replace('T', " "))
}

fn gone(now: Gone) -> &'static str {
    match now {
        Gone::NotThere => "No longer there",
        Gone::Answered => "Already answered",
        Gone::Judged {
            verdict: Verdict::Kept,
        } => "Already judged: Kept",
        Gone::Judged { .. } => "Already judged: Broken",
    }
}

fn refusal(reason: ActionRefusal, message: Option<&str>) -> String {
    let line = match reason {
        ActionRefusal::Blocked => "Not done: it is blocked",
        ActionRefusal::Compound => "Not done: its status comes from its sub-items",
        ActionRefusal::OpenSubItems => "Not done: it has open sub-items",
        ActionRefusal::HeldByAgent => "Not started: an agent has it",
        ActionRefusal::NoSpec => "Not started: it has no Spec",
        ActionRefusal::NoHandLock => "No hand lock to lift",
        ActionRefusal::EmptyText => "Nothing was typed",
        ActionRefusal::Writer => {
            return format!("Not done: {}", message.unwrap_or_default());
        }
        _ => "Not done: this cannot be pressed now",
    };
    line.to_owned()
}

/// The same buttons, the one that failed first and labelled *Try again*.
fn retrying(card: &Card, pressed: Button, line: &str) -> Look {
    let mut buttons = vec![pressed];
    // Only the undo: the result it stands on has its write already.
    if pressed != Button::Undo {
        buttons.extend(card.offered().into_iter().filter(|each| *each != pressed));
    }
    Look {
        buttons,
        retry: Some(pressed),
        ..said(line)
    }
}

fn failed(card: &Card, pressed: Button, failure: Failure, setting: Setting) -> Look {
    match failure {
        Failure::NotReached => retrying(card, pressed, "Not sent: the server cannot be reached"),
        Failure::SignedOut => said("This computer is no longer connected to the server"),
        Failure::ServerTooOld => said("The server is too old for this button"),
        Failure::AppTooOld => said("Update Arlesh to use this button"),
        Failure::Failed | Failure::Rejected if setting.local => {
            retrying(card, pressed, "Not done: Arlesh could not save it")
        }
        Failure::Failed | Failure::Rejected => {
            retrying(card, pressed, "Not sent: the server failed")
        }
    }
}

/// What **Undo** came to. Taken back, the notification is as it arrived, buttons and all.
fn undone(card: &mut Card, answer: &Answer, setting: Setting) -> Look {
    match answer {
        Answer::Took(UndoOutcome::Undone | UndoOutcome::Already) => {
            card.step = None;
            Look {
                buttons: card.offered(),
                ..said("Undone")
            }
        }
        Answer::Took(UndoOutcome::Stale) => {
            card.step = None;
            passing("Not undone: it has changed since", GONE_STAYS)
        }
        Answer::Failed(failure) => failed(card, Button::Undo, *failure, setting),
        Answer::Answered(_) | Answer::Restoring(_) => {
            failed(card, Button::Undo, Failure::Failed, setting)
        }
    }
}
