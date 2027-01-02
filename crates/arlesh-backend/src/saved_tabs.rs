//! The `saved_tabs` part of the [`Backend`](super::Backend) port: what the commands in the app's
//! `saved_tabs` commands ask of whichever backend the app runs on.

use arlesh_core::{
    error::WireError,
    nodes::id::RowId,
    saved_tabs::{CreateSavedTabRequest, MoveSavedTabRequest, SavedTab, UpdateSavedTabRequest},
};

/// The `saved_tabs` operations a backend serves. The list itself comes with the board.
#[async_trait::async_trait]
pub trait SavedTabsPort: Send + Sync {
    /// Saves a tab. An id that is already saved writes nothing and answers with what is stored.
    async fn create_saved_tab(&self, request: CreateSavedTabRequest)
        -> Result<SavedTab, WireError>;

    /// Replaces a saved tab's name, place and setup, unless it changed since the caller read it.
    async fn update_saved_tab(
        &self,
        id: RowId,
        request: UpdateSavedTabRequest,
    ) -> Result<SavedTab, WireError>;

    /// Deletes a saved tab. Passes when there is none.
    async fn delete_saved_tab(&self, id: RowId) -> Result<(), WireError>;

    /// Moves a saved tab in the list.
    async fn move_saved_tab(
        &self,
        id: RowId,
        request: MoveSavedTabRequest,
    ) -> Result<(), WireError>;
}
