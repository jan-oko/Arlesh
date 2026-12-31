//! A desktop notification's button, pressed in Standalone: the core's checked write
//! (`push::act`), as one Gesture of this app, so it is one step of its undo history and one of the
//! user's own writes, which notifies nobody.

use arlesh_core::{
    board::WriteOrigin,
    error::WireError,
    push::{
        act,
        model::{ActOutcome, ActRequest, UndoOutcome},
    },
    undo::model::GestureId,
};

use super::SqliteBackend;
use crate::undo::UndoPort;

impl SqliteBackend {
    /// Presses a notification's button. A press that lands inside a Gesture already open (the app
    /// was in the middle of one) is written with it and names no step: taking that step back would
    /// take the rest of the Gesture with it.
    #[tracing::instrument(skip_all, fields(key = %request.key, action = request.action.as_str()))]
    pub async fn press_notification(&self, request: &ActRequest) -> Result<ActOutcome, WireError> {
        self.open_gesture().await?;
        let joined = self.gesture_depth().await;
        let now = chrono::Local::now().naive_local();
        let outcome = act::press(&self.factory, request, now).await;
        self.close_gesture().await?;
        let mut outcome = outcome?;
        if let ActOutcome::Done { step, .. } = &mut outcome {
            if joined? > 1 {
                *step = None;
            }
            // Unlock writes what the journal does not see.
            self.publisher.record_write(WriteOrigin::User);
        }
        Ok(outcome)
    }

    /// **Undo** on a press's result: reverses the step it named, only while nothing it wrote has
    /// been written since.
    #[tracing::instrument(skip(self))]
    pub async fn undo_notification_press(&self, step: String) -> Result<UndoOutcome, WireError> {
        let now = chrono::Local::now().naive_local();
        let outcome = act::undo(&self.factory, &self.stacks, &GestureId(step), now).await?;
        if outcome == UndoOutcome::Undone {
            self.publisher.record_write(WriteOrigin::User);
        }
        Ok(outcome)
    }

    async fn gesture_depth(&self) -> Result<i64, WireError> {
        let mut db = self
            .factory
            .connect()
            .await
            .map_err(WireError::from_error)?;
        let context = db.undo().context().await.map_err(WireError::from_error)?;
        Ok(context.depth)
    }
}
