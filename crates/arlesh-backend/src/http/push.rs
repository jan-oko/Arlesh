//! Phone push notifications: the server's `/push` and `/devices/current/push` routes, which are not
//! the board's, so not methods of the [`Backend`](crate::Backend) port. They are listed
//! under `pairing` in `conformance/client-mode.json`. See `docs/spec/notifications.md`.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;

use arlesh_core::{
    error::WireError,
    push::model::{ActOutcome, ActRequest, UndoOutcome},
};

use super::{Call, HttpBackend};

/// What `GET /push` answers: whether the server can push.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushState {
    /// Whether the server has FCM credentials.
    pub enabled: bool,
    /// The Firebase project it sends from, when enabled.
    pub project_id: Option<String>,
}

/// What registering answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registered {
    /// Whether the device had no registration before.
    pub new: bool,
}

impl HttpBackend {
    /// Whether the server can push, and from which project.
    pub async fn push_state(&self) -> Result<PushState, WireError> {
        self.read(Call::new(Method::GET, "/push".to_owned())).await
    }

    /// Registers this device's FCM token with the server, replacing its last. `supports` is what
    /// this app understands of a message; a server that does not know the field ignores it.
    pub async fn register_push(
        &self,
        fcm_token: &str,
        supports: &[&str],
    ) -> Result<Registered, WireError> {
        self.write(
            Call::new(Method::PUT, "/devices/current/push".to_owned())
                .json(&json!({ "fcm_token": fcm_token, "supports": supports })),
        )
        .await
    }

    /// Presses a notification's button. Sent whatever the server was last seen as, unlike the
    /// board's writes: the press is what finds out, and nothing is shown read-only for it.
    pub async fn act_push(&self, request: &ActRequest) -> Result<ActOutcome, WireError> {
        self.send(Call::new(Method::POST, "/push/actions".to_owned()).json(&json!(request)))
            .await
    }

    /// **Ask later** on a Commitment's notification: it is asked about again after `minutes`,
    /// this device's snooze time; an hour with none, as on a server that knows none. Sent as
    /// [`Self::act_push`] is.
    pub async fn remind_push(
        &self,
        key: &str,
        minutes: Option<i64>,
    ) -> Result<ActOutcome, WireError> {
        let mut body = json!({ "key": key });
        if let Some(minutes) = minutes {
            body["minutes"] = json!(minutes);
        }
        self.send(Call::new(Method::POST, "/push/reminders".to_owned()).json(&body))
            .await
    }

    /// **Undo** on a notification's result: the step a press named, or, with none, its
    /// **Ask later**. Sent as [`Self::act_push`] is; sent twice it answers `already`.
    pub async fn undo_push(&self, key: &str, step: Option<&str>) -> Result<UndoOutcome, WireError> {
        self.send(
            Call::new(Method::POST, "/push/undo".to_owned())
                .json(&json!({ "key": key, "step": step })),
        )
        .await
    }

    /// This phone lost notifications and has only `kept`, the tags of the Tasks in progress it
    /// shows or has snoozed: the server sends it the rest again. Sent as
    /// [`Self::act_push`] is.
    pub async fn restore_push(&self, kept: &[String]) -> Result<(), WireError> {
        self.send(
            Call::new(Method::POST, "/push/restore".to_owned()).json(&json!({ "kept": kept })),
        )
        .await
    }

    /// Drops this device's registration.
    pub async fn unregister_push(&self) -> Result<(), WireError> {
        self.write(Call::new(
            Method::DELETE,
            "/devices/current/push".to_owned(),
        ))
        .await
    }
}
