//! The Saved Tab commands (ADR 0023). The list itself comes with the board; these write it.
//!
//! Saved Tabs are left off the Undo Journal, so the frontend's per-command Gesture around these
//! closes empty and `Ctrl+Z` never meets one.

use arlesh_core::nodes::id::RowId;
use tauri::State;

use crate::backend::AppBackend;
use crate::{
    error::WireError,
    saved_tabs::{CreateSavedTabRequest, MoveSavedTabRequest, SavedTab, UpdateSavedTabRequest},
};

/// Saves a tab. An id that is already saved writes nothing and answers with what is stored.
#[tauri::command]
pub async fn create_saved_tab(
    backend: State<'_, AppBackend>,
    request: CreateSavedTabRequest,
) -> Result<SavedTab, WireError> {
    backend.create_saved_tab(request).await
}

/// Replaces a saved tab's name, place and setup, unless it changed since the caller read it.
#[tauri::command]
pub async fn update_saved_tab(
    backend: State<'_, AppBackend>,
    id: RowId,
    request: UpdateSavedTabRequest,
) -> Result<SavedTab, WireError> {
    backend.update_saved_tab(id, request).await
}

/// Deletes a saved tab. Passes when there is none.
#[tauri::command]
pub async fn delete_saved_tab(backend: State<'_, AppBackend>, id: RowId) -> Result<(), WireError> {
    backend.delete_saved_tab(id).await
}

/// Moves a saved tab in the list.
#[tauri::command]
pub async fn move_saved_tab(
    backend: State<'_, AppBackend>,
    id: RowId,
    request: MoveSavedTabRequest,
) -> Result<(), WireError> {
    backend.move_saved_tab(id, request).await
}
