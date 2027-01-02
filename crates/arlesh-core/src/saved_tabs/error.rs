//! Errors of the Saved Tab operations.

use thiserror::Error;

use super::rules::SavedTabRefusal;
use crate::nodes::id::RowId;

/// What writing a Saved Tab can fail with.
#[derive(Debug, Error)]
pub enum SavedTabError {
    /// No Saved Tab has this id.
    #[error("saved tab {0} not found")]
    NotFound(RowId),
    /// The write was refused by the Saved Tab rules.
    #[error(transparent)]
    Refused(#[from] SavedTabRefusal),
    /// The database failed.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}
