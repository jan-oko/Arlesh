//! Doing what a press on a desktop notification asks: the board's write, through the server in
//! Client mode and straight to the core in Standalone, and **Ask later**, which this device keeps
//! itself. See `docs/spec/notifications.md`, *A press on the desktop*.

use std::path::PathBuf;

use arlesh_core::{
    error::{WireError, WireErrorKind},
    nodes::new_id::new_row_id,
    push::model::{ActNote, ActOutcome, UndoOutcome},
};

use super::{desk::Work, Notifications};
use crate::push_action::{self, Answer, Failure, Limits, Press, Request, Undo, UndoWord};

#[cfg(test)]
mod tests;

/// Where a press is written.
#[derive(Clone)]
pub enum Writer {
    /// Client mode: the server named in the app's data directory, as the phone's press is sent.
    Server(PathBuf),
    /// Standalone: the local database.
    #[cfg(feature = "standalone")]
    Local(std::sync::Arc<crate::backend::sqlite::SqliteBackend>),
}

impl Writer {
    /// Whether this device writes its own database.
    pub fn is_local(&self) -> bool {
        !matches!(self, Self::Server(_))
    }
}

/// Does `work`, and answers as the server answers a phone.
pub async fn perform(work: Work, writer: &Writer, service: &Notifications) -> Answer {
    let (request, step) = match work {
        Work::AskLater(key) => return ask_later(service, &key),
        Work::Undo { key, step: None } => return Answer::Took(service.cancel_put_off(&key)),
        Work::Undo {
            key,
            step: Some(step),
        } => (
            Request::Undo(Undo {
                key,
                action: UndoWord::Undo,
                step: Some(step.clone()),
            }),
            Some(step),
        ),
        Work::Act(request) => (Request::Act(request), None),
    };
    match writer {
        Writer::Server(app_dir) => {
            let press = Press {
                request,
                request_id: new_row_id().to_string(),
                // The desktop's Ask later never reaches the server.
                snooze_minutes: None,
            };
            push_action::send(app_dir, &press, Limits::default()).await
        }
        #[cfg(feature = "standalone")]
        Writer::Local(backend) => match (&request, step) {
            (Request::Act(act), _) => answer(backend.press_notification(act).await),
            (Request::Undo(_), Some(step)) => undone(backend.undo_notification_press(step).await),
            (Request::Undo(_), None) => Answer::Took(UndoOutcome::Stale),
            // Only a phone loses notifications and asks for them again.
            (Request::Restore(_), _) => Answer::Failed(Failure::Rejected),
        },
    }
}

fn ask_later(service: &Notifications, key: &str) -> Answer {
    Answer::Answered(match service.put_off(key) {
        Ok(at) => ActOutcome::Done {
            note: Some(ActNote::Reminder {
                at: at.format("%Y-%m-%dT%H:%M:%S").to_string(),
            }),
            step: None,
        },
        Err(now) => ActOutcome::Gone { now },
    })
}

#[cfg(feature = "standalone")]
fn answer(outcome: Result<ActOutcome, WireError>) -> Answer {
    outcome.map_or_else(failure, Answer::Answered)
}

#[cfg(feature = "standalone")]
fn undone(outcome: Result<UndoOutcome, WireError>) -> Answer {
    outcome.map_or_else(failure, Answer::Took)
}

/// What a write of this device's own that failed reads as.
#[cfg(feature = "standalone")]
fn failure(error: WireError) -> Answer {
    tracing::warn!(kind = ?error.kind(), "a notification's button could not be written");
    Answer::Failed(match error.kind() {
        WireErrorKind::Internal | WireErrorKind::Database => Failure::Failed,
        _ => Failure::Rejected,
    })
}
