//! What a Saved Tab may hold and where it stands in the list (ADR 0023). Pure.
//!
//! The core checks the envelope and never looks at a view or a filter inside the setup, so a
//! server older than the app stores what the app means.

use thiserror::Error;

use super::model::{SavedTabContent, SavedTabPlace};
use crate::nodes::id::RowId;

/// The most characters a Saved Tab's name may have.
pub const MAX_NAME_CHARS: usize = 500;

/// The most bytes a Saved Tab's setup may take.
pub const MAX_SETUP_BYTES: usize = 256 * 1024;

/// Why a write to a Saved Tab was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SavedTabRefusal {
    /// The name is empty or only whitespace.
    #[error("a saved tab needs a name")]
    BlankName,
    /// The name is over [`MAX_NAME_CHARS`].
    #[error("a saved tab's name may have at most {MAX_NAME_CHARS} characters")]
    NameTooLong,
    /// The place names a kind without an id, or an id without a kind.
    #[error("a saved tab's place needs both its kind and its id")]
    HalfAPlace,
    /// The setup does not parse as a JSON object.
    #[error("a saved tab's setup must be a JSON object")]
    SetupNotAnObject,
    /// The setup is over [`MAX_SETUP_BYTES`].
    #[error("a saved tab's setup may take at most {MAX_SETUP_BYTES} bytes")]
    SetupTooLarge,
    /// The stored content is no longer what the caller expected to overwrite.
    #[error("the saved tab was changed since; nothing was written")]
    ChangedSince,
}

impl SavedTabRefusal {
    /// The `details.reason` a client tells this refusal apart by, when it acts on it.
    pub fn reason(self) -> Option<&'static str> {
        (self == Self::ChangedSince).then_some("changed_since")
    }
}

fn check_name(name: &str) -> Result<(), SavedTabRefusal> {
    if name.trim().is_empty() {
        return Err(SavedTabRefusal::BlankName);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(SavedTabRefusal::NameTooLong);
    }
    Ok(())
}

fn check_place(place: Option<&SavedTabPlace>) -> Result<(), SavedTabRefusal> {
    match place {
        Some(place) if place.kind.is_empty() || place.id.is_empty() => {
            Err(SavedTabRefusal::HalfAPlace)
        }
        _ => Ok(()),
    }
}

fn check_setup(setup: &str) -> Result<(), SavedTabRefusal> {
    if setup.len() > MAX_SETUP_BYTES {
        return Err(SavedTabRefusal::SetupTooLarge);
    }
    serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(setup)
        .map(|_| ())
        .map_err(|_| SavedTabRefusal::SetupNotAnObject)
}

/// Whether `content` may be stored.
pub fn check_content(content: &SavedTabContent) -> Result<(), SavedTabRefusal> {
    check_name(&content.name)?;
    check_place(content.place.as_ref())?;
    check_setup(&content.setup)
}

/// Whether an update that `expected` to overwrite a content may, given what is `stored`. An update
/// that expects nothing always may: the last one wins.
pub fn check_expected(
    stored: &SavedTabContent,
    expected: Option<&SavedTabContent>,
) -> Result<(), SavedTabRefusal> {
    match expected {
        Some(expected) if expected != stored => Err(SavedTabRefusal::ChangedSince),
        _ => Ok(()),
    }
}

/// `order` with `id` placed after `after` if that is still there, else before `before`, else last.
pub fn moved(
    order: &[RowId],
    id: RowId,
    after: Option<RowId>,
    before: Option<RowId>,
) -> Vec<RowId> {
    let mut rest: Vec<RowId> = order.iter().copied().filter(|row| *row != id).collect();
    let find = |wanted: Option<RowId>| rest.iter().position(|row| Some(*row) == wanted);
    let at = find(after)
        .map(|index| index + 1)
        .or_else(|| find(before))
        .unwrap_or(rest.len());
    rest.insert(at, id);
    rest
}

/// The rows of `current` whose position changes when they are numbered in `order`, with the new
/// one, in that order.
pub fn repositioned(current: &[(RowId, i64)], order: &[RowId]) -> Vec<(RowId, i64)> {
    order
        .iter()
        .zip(0_i64..)
        .filter(|(id, position)| !current.contains(&(**id, *position)))
        .map(|(id, position)| (*id, position))
        .collect()
}

/// The position a new row takes: after the largest.
pub fn next_position(current: &[(RowId, i64)]) -> i64 {
    current
        .iter()
        .map(|(_, position)| position.saturating_add(1))
        .max()
        .unwrap_or(0)
}

/// The rows that move down to make room for one restored at `position`: none while it is free,
/// and otherwise every row at or after it.
pub fn restored_at(current: &[(RowId, i64)], position: i64) -> Vec<(RowId, i64)> {
    if !current.iter().any(|(_, taken)| *taken == position) {
        return Vec::new();
    }
    current
        .iter()
        .filter(|(_, taken)| *taken >= position)
        .map(|(id, taken)| (*id, taken.saturating_add(1)))
        .collect()
}

#[cfg(test)]
mod tests;
