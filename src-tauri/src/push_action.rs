//! A notification's button, pressed while the app may not be running: the server and token are
//! read from the app's data directory, the press is sent, and the answer goes back to whoever
//! draws the notification. No Tauri, window or Replica is started, and the token never leaves
//! Rust. See `docs/adr/0022-notification-action-buttons.md`.
//!
//! On Android the caller is `PushNative.act`, through [`android`]; the rest is platform-neutral.

use std::{panic::AssertUnwindSafe, path::Path, time::Duration};

use serde::{Deserialize, Serialize};

use arlesh_backend::http::{compatibility, Connection, HttpBackend, ReadOnlyReason};
use arlesh_core::{
    error::{WireError, WireErrorKind},
    nodes::{id::parse_row_id, new_id},
    push::model::{ActOutcome, ActRequest, Action, UndoOutcome},
};

use crate::client_mode::{
    settings::{self, Mode},
    vault,
};

#[cfg(target_os = "android")]
mod android;

/// One press, as the notification's worker hands it over.
#[derive(Debug, Clone, Deserialize)]
pub struct Press {
    /// What is sent to the server.
    #[serde(flatten)]
    pub request: Request,
    /// The press's own id, the same on every attempt, so a row written for it is the same row.
    pub request_id: String,
    /// This device's snooze time, said with **Ask later**.
    #[serde(default)]
    pub snooze_minutes: Option<i64>,
}

/// What a press asks of the server.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Request {
    /// A button of the notification.
    Act(ActRequest),
    /// **Undo** on the result of one.
    Undo(Undo),
    /// The phone lost notifications and asks for them again.
    Restore(Restore),
}

/// What a phone that lost notifications still has.
#[derive(Debug, Clone, Deserialize)]
pub struct Restore {
    /// The tags of the Tasks in progress it shows, or has snoozed.
    pub kept: Vec<String>,
    /// Always `restore`.
    pub action: RestoreWord,
}

/// The one word a restore is sent as.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreWord {
    /// Asks for what was lost.
    Restore,
}

/// What **Undo** takes back.
#[derive(Debug, Clone, Deserialize)]
pub struct Undo {
    /// The notification's tag.
    pub key: String,
    /// Always `undo`, which no [`Action`] is, so the two never read as each other.
    pub action: UndoWord,
    /// The step the press named; none for an **Ask later**.
    pub step: Option<String>,
}

/// The one word **Undo** is sent as.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UndoWord {
    /// **Undo**.
    Undo,
}

impl Request {
    fn key(&self) -> &str {
        match self {
            Self::Act(act) => &act.key,
            Self::Undo(undo) => &undo.key,
            // Of no one notification.
            Self::Restore(_) => "",
        }
    }

    fn action(&self) -> &'static str {
        match self {
            Self::Act(act) => act.action.as_str(),
            Self::Undo(_) => "undo",
            Self::Restore(_) => "restore",
        }
    }
}

/// What a press came to. Both forms serialize as an object tagged `outcome`. No failure carries a
/// message, so nothing the server or the network said, the token least of all, is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Answer {
    /// The server answered the press.
    Answered(ActOutcome),
    /// The server answered an **Undo**.
    Took(UndoOutcome),
    /// The server took what the phone still has.
    Restoring(Restoring),
    /// It did not.
    Failed(Failure),
}

/// The server will send what was lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Restoring {
    /// `{"outcome":"restoring"}`.
    Restoring,
}

/// Why a press got no answer about the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Failure {
    /// The server could not be reached.
    NotReached,
    /// The server, or this phone, failed partway.
    Failed,
    /// The server would not take the request, so it is not sent again.
    Rejected,
    /// This phone holds no token the server takes.
    SignedOut,
    /// The server is older than the button.
    ServerTooOld,
    /// The server speaks a newer API than this app.
    AppTooOld,
}

/// How long a press is tried for.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// How long one attempt may take.
    pub attempt: Duration,
    /// The waits before the second and the third attempt.
    pub pauses: [Duration; 2],
}

impl Default for Limits {
    /// At most three attempts within 30 seconds.
    fn default() -> Self {
        Self {
            attempt: Duration::from_secs(9),
            pauses: [Duration::from_secs(1), Duration::from_secs(2)],
        }
    }
}

/// Sends `press` to the server `app_dir` names, again while the server cannot be reached or fails.
/// Sending twice is safe: the server answers `already` to what holds.
#[tracing::instrument(skip_all, fields(key = %press.request.key(), action = press.request.action()))]
pub async fn send(app_dir: &Path, press: &Press, limits: Limits) -> Answer {
    let Some(connection) = connection(app_dir) else {
        return Answer::Failed(Failure::SignedOut);
    };
    let mut pauses = limits.pauses.into_iter();
    loop {
        let failure = match tokio::time::timeout(limits.attempt, attempt(&connection, press)).await
        {
            Ok(Ok(answer)) => return answer,
            Ok(Err(error)) => failure_of(&error),
            Err(_) => Failure::NotReached,
        };
        let again = matches!(failure, Failure::NotReached | Failure::Failed);
        match pauses.next() {
            Some(pause) if again => tokio::time::sleep(pause).await,
            _ => return Answer::Failed(failure),
        }
    }
}

/// The server's address and this phone's token, when the app is connected to one.
fn connection(app_dir: &Path) -> Option<Connection> {
    let Some(Mode::Client { url, token_in_file }) = settings::read(app_dir) else {
        return None;
    };
    match vault::load(app_dir, &url, token_in_file) {
        Ok(token) => token
            .filter(|_| !url.is_empty())
            .map(|token| Connection::new(url, token)),
        Err(error) => {
            tracing::warn!(error = %error, "the server's token could not be read");
            None
        }
    }
}

/// One attempt, on a backend of its own: a failed one leaves nothing that would refuse the next.
async fn attempt(connection: &Connection, press: &Press) -> Result<Answer, WireError> {
    let backend = HttpBackend::new(connection.clone(), std::sync::Arc::new(|_| {}))?;
    let health = backend.check_health().await?;
    match compatibility(health.api_version) {
        Some(ReadOnlyReason::UpdateApp) => return Ok(Answer::Failed(Failure::AppTooOld)),
        Some(_) => return Ok(Answer::Failed(Failure::ServerTooOld)),
        None => {}
    }
    let request = match &press.request {
        Request::Act(request) => request,
        Request::Undo(undo) => {
            let outcome = backend.undo_push(&undo.key, undo.step.as_deref()).await?;
            return Ok(Answer::Took(outcome));
        }
        Request::Restore(restore) => {
            backend.restore_push(&restore.kept).await?;
            return Ok(Answer::Restoring(Restoring::Restoring));
        }
    };
    // Ask later writes nothing on the board, so it is no act but a reminder.
    if request.action == Action::AskLater {
        let outcome = backend
            .remind_push(&request.key, press.snooze_minutes)
            .await?;
        return Ok(Answer::Answered(outcome));
    }
    let send = backend.act_push(request);
    let outcome = match parse_row_id(&press.request_id) {
        Ok(seed) => new_id::with_seed(seed, send).await?,
        Err(_) => send.await?,
    };
    Ok(Answer::Answered(outcome))
}

fn failure_of(error: &WireError) -> Failure {
    let reason = error
        .details()
        .and_then(|details| details.get("reason"))
        .and_then(|reason| reason.as_str());
    tracing::warn!(kind = ?error.kind(), reason, "a button's press failed");
    match reason {
        Some("server_unreachable") => Failure::NotReached,
        Some("missing_token" | "bad_token" | "unauthenticated") => Failure::SignedOut,
        Some("unknown_route") => Failure::ServerTooOld,
        _ if matches!(
            error.kind(),
            WireErrorKind::Internal | WireErrorKind::Database
        ) =>
        {
            Failure::Failed
        }
        _ => Failure::Rejected,
    }
}

/// [`send`] for a caller with no runtime: takes the press and gives the answer as JSON. A panic
/// is caught and answered as a failure, since unwinding into Java would end the process.
pub fn send_blocking(app_dir: &Path, press: &str, limits: Limits) -> String {
    let answer = guarded(|| {
        let Ok(press) = serde_json::from_str::<Press>(press) else {
            tracing::warn!("a button's press could not be read");
            return Answer::Failed(Failure::Failed);
        };
        match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime.block_on(send(app_dir, &press, limits)),
            Err(error) => {
                tracing::warn!(error = %error, "no runtime for a button's press");
                Answer::Failed(Failure::Failed)
            }
        }
    });
    // An answer is plain data, so it serializes; the fallback is there for the type's sake.
    serde_json::to_string(&answer).unwrap_or_else(|_| r#"{"outcome":"failed"}"#.to_owned())
}

fn guarded(work: impl FnOnce() -> Answer) -> Answer {
    std::panic::catch_unwind(AssertUnwindSafe(work)).unwrap_or(Answer::Failed(Failure::Failed))
}

#[cfg(test)]
mod tests;
