//! What a Saved Tab is, and what writing one says: plain values, with no database in them
//! (ADR 0023; the row that stores one lives in persistence).

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::nodes::id::RowId;

/// The node a Saved Tab is rooted at: the two halves of the app's node key, `<kind>-<id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SavedTabPlace {
    /// The node's kind, such as `task`, `goal`, `domain` or `habitrun`.
    pub kind: String,
    /// The node's id. A derived node has no row, so nothing holds this to one.
    pub id: String,
}

/// What a Saved Tab holds: what a save writes and an update replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SavedTabContent {
    /// Its name. Names may repeat.
    pub name: String,
    /// Where it is rooted; `None` is the whole board.
    pub place: Option<SavedTabPlace>,
    /// The tab's setup: a JSON object, as text the core does not interpret.
    pub setup: String,
}

/// A named tab setup to reopen, shared between devices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SavedTab {
    /// The id the saving window chose.
    #[schemars(with = "String")]
    pub id: RowId,
    /// Its name. Names may repeat.
    pub name: String,
    /// Where it is rooted; `None` is the whole board.
    pub place: Option<SavedTabPlace>,
    /// The tab's setup: a JSON object, as text the core does not interpret.
    pub setup: String,
    /// Its place in the user's order, ties broken by id.
    pub position: i64,
    /// When it was saved.
    pub created_at: NaiveDateTime,
}

impl SavedTab {
    /// What it holds, apart from its identity and its place in the list.
    pub fn content(&self) -> SavedTabContent {
        SavedTabContent {
            name: self.name.clone(),
            place: self.place.clone(),
            setup: self.setup.clone(),
        }
    }
}

/// A request to save a tab, or to restore a deleted one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CreateSavedTabRequest {
    /// The id the saving window chose. One that is already saved writes nothing.
    #[schemars(with = "String")]
    pub id: RowId,
    /// What to save.
    #[serde(flatten)]
    pub content: SavedTabContent,
    /// The position a restored Saved Tab had; a new one goes last.
    #[serde(default)]
    pub position: Option<i64>,
}

/// A request to replace what a Saved Tab holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct UpdateSavedTabRequest {
    /// What it is to hold.
    #[serde(flatten)]
    pub content: SavedTabContent,
    /// What the caller expects to overwrite. The write is refused if that no longer holds.
    #[serde(default)]
    pub expected: Option<SavedTabContent>,
}

/// A request to move a Saved Tab: the rows it was dropped between, either `None` at an end.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct MoveSavedTabRequest {
    /// The row it was dropped after.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub after: Option<RowId>,
    /// The row it was dropped before.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub before: Option<RowId>,
}
