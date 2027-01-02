//! **Saved Tabs** (ADR 0023, Task `5eb`): named tab setups to reopen, shared between devices.
//!
//! A row of their own table, replicated to devices and left off the Undo Journal, so `Ctrl+Z`
//! never meets one. Agents never see them: only the app's board carries the list
//! (`mindmap::board`). Single-table SQL lives on [`SavedTabOperator`]; the four writes are free
//! functions over a [`Db`] session, each whole in the caller's transaction.

pub mod error;
pub mod model;
pub mod rows;
pub mod rules;

use chrono::{NaiveDateTime, Timelike};

pub use error::SavedTabError;
pub use model::{
    CreateSavedTabRequest, MoveSavedTabRequest, SavedTab, SavedTabContent, SavedTabPlace,
    UpdateSavedTabRequest,
};
pub use rows::SavedTabOperator;

use crate::database::session::{Db, Transactional};
use crate::error::AppError;
use crate::nodes::id::RowId;

/// Every Saved Tab's id and position, in the user's order.
async fn positions(db: &mut Db<Transactional>) -> Result<Vec<(RowId, i64)>, SavedTabError> {
    let rows = db.saved_tabs().list().await?;
    Ok(rows.into_iter().map(|row| (row.id, row.position)).collect())
}

async fn stored(db: &mut Db<Transactional>, id: RowId) -> Result<SavedTab, SavedTabError> {
    db.saved_tabs()
        .get(id)
        .await?
        .ok_or(SavedTabError::NotFound(id))
}

/// Saves a tab, last in the list, or at the position a restored one had. An id that is already
/// saved writes nothing and answers with what is stored, so a retried save is one save.
#[tracing::instrument(skip(db, request))]
pub async fn create_saved_tab(
    db: &mut Db<Transactional>,
    request: CreateSavedTabRequest,
    now: NaiveDateTime,
) -> Result<SavedTab, AppError> {
    rules::check_content(&request.content).map_err(SavedTabError::from)?;
    if let Some(saved) = db.saved_tabs().get(request.id).await? {
        return Ok(saved);
    }
    let current = positions(db).await?;
    let position = match request.position {
        Some(position) => {
            let shifted = rules::restored_at(&current, position);
            db.saved_tabs().set_positions(&shifted).await?;
            position
        }
        None => rules::next_position(&current),
    };
    let SavedTabContent { name, place, setup } = request.content;
    let saved = SavedTab {
        id: request.id,
        name,
        place,
        setup,
        position,
        // Stored to the second, so the answer is what a later read gives.
        created_at: now.with_nanosecond(0).unwrap_or(now),
    };
    db.saved_tabs().insert(&saved).await?;
    Ok(saved)
}

/// Replaces what a Saved Tab holds. With `expected`, only while that is still what is stored.
#[tracing::instrument(skip(db, request))]
pub async fn update_saved_tab(
    db: &mut Db<Transactional>,
    id: RowId,
    request: UpdateSavedTabRequest,
) -> Result<SavedTab, AppError> {
    rules::check_content(&request.content).map_err(SavedTabError::from)?;
    let saved = stored(db, id).await?;
    rules::check_expected(&saved.content(), request.expected.as_ref())
        .map_err(SavedTabError::from)?;
    db.saved_tabs().replace(id, &request.content).await?;
    Ok(stored(db, id).await?)
}

/// Deletes a Saved Tab. One that is already gone is not an error.
#[tracing::instrument(skip(db))]
pub async fn delete_saved_tab(db: &mut Db<Transactional>, id: RowId) -> Result<(), AppError> {
    db.saved_tabs().delete(id).await?;
    Ok(())
}

/// Moves a Saved Tab to between the rows it was dropped between, as far as they are still there.
#[tracing::instrument(skip(db, request))]
pub async fn move_saved_tab(
    db: &mut Db<Transactional>,
    id: RowId,
    request: MoveSavedTabRequest,
) -> Result<(), AppError> {
    stored(db, id).await?;
    let current = positions(db).await?;
    let order: Vec<RowId> = current.iter().map(|(row, _)| *row).collect();
    let moved = rules::moved(&order, id, request.after, request.before);
    db.saved_tabs()
        .set_positions(&rules::repositioned(&current, &moved))
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
