//! The `saved_tabs` table: its row and the single-table SQL over it.

use arlesh_rules::tasks::waits::INSTANT_FORMAT;

use crate::nodes::id::{parse_row_id, RowId};
use crate::tasks::waits::instant_from_column;

use super::model::{SavedTab, SavedTabContent, SavedTabPlace};

/// A `saved_tabs` row as the database returns it. Its id and instant are spelled as text, so it
/// converts to the model with [`TryFrom`]: a spelling that does not parse is no Saved Tab.
#[derive(sqlx::FromRow)]
struct SavedTabRow {
    id: String,
    name: String,
    place_kind: Option<String>,
    place_id: Option<String>,
    setup: String,
    position: i64,
    created_at: String,
}

impl TryFrom<SavedTabRow> for SavedTab {
    type Error = String;

    fn try_from(row: SavedTabRow) -> Result<Self, Self::Error> {
        let id = parse_row_id(&row.id).map_err(|_| format!("{:?}: not an id", row.id))?;
        let created_at = instant_from_column(Some(row.created_at))
            .ok_or_else(|| format!("saved tab {id}: unreadable created_at"))?;
        let place = row
            .place_kind
            .zip(row.place_id)
            .map(|(kind, id)| SavedTabPlace { kind, id });
        Ok(Self {
            id,
            name: row.name,
            place,
            setup: row.setup,
            position: row.position,
            created_at,
        })
    }
}

fn read(row: SavedTabRow) -> Option<SavedTab> {
    match SavedTab::try_from(row) {
        Ok(saved) => Some(saved),
        Err(reason) => {
            tracing::warn!(reason = %reason, "an unreadable saved tab was ignored");
            None
        }
    }
}

/// Reads and writes Saved Tab rows on a session's connection.
///
/// Obtained as `db.saved_tabs()` and used inline; see
/// [`Db`](crate::database::session::Db) for the borrow rules.
pub struct SavedTabOperator<'session> {
    /// The session's connection, borrowed for the duration of this operator's life.
    connection: &'session mut sqlx::SqliteConnection,
}

impl<'session> SavedTabOperator<'session> {
    /// Wraps the connection a session is lending.
    pub(crate) fn new(connection: &'session mut sqlx::SqliteConnection) -> Self {
        Self { connection }
    }

    /// Every Saved Tab in the user's order. A row that does not read back is skipped and logged.
    pub async fn list(&mut self) -> Result<Vec<SavedTab>, sqlx::Error> {
        let rows = sqlx::query_as::<_, SavedTabRow>(
            "SELECT id, name, place_kind, place_id, setup, position, created_at FROM saved_tabs
              ORDER BY position, id",
        )
        .fetch_all(&mut *self.connection)
        .await?;
        Ok(rows.into_iter().filter_map(read).collect())
    }

    /// The Saved Tab with this id, if there is one that reads back.
    pub async fn get(&mut self, id: RowId) -> Result<Option<SavedTab>, sqlx::Error> {
        let row = sqlx::query_as::<_, SavedTabRow>(
            "SELECT id, name, place_kind, place_id, setup, position, created_at FROM saved_tabs
              WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&mut *self.connection)
        .await?;
        Ok(row.and_then(read))
    }

    /// Writes a new row.
    pub async fn insert(&mut self, saved: &SavedTab) -> Result<(), sqlx::Error> {
        let place = saved.place.as_ref();
        sqlx::query(
            "INSERT INTO saved_tabs (id, name, place_kind, place_id, setup, position, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(saved.id.to_string())
        .bind(&saved.name)
        .bind(place.map(|place| place.kind.as_str()))
        .bind(place.map(|place| place.id.as_str()))
        .bind(&saved.setup)
        .bind(saved.position)
        .bind(saved.created_at.format(INSTANT_FORMAT).to_string())
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Replaces what the row `id` holds.
    pub async fn replace(
        &mut self,
        id: RowId,
        content: &SavedTabContent,
    ) -> Result<(), sqlx::Error> {
        let place = content.place.as_ref();
        sqlx::query(
            "UPDATE saved_tabs SET name = ?, place_kind = ?, place_id = ?, setup = ? WHERE id = ?",
        )
        .bind(&content.name)
        .bind(place.map(|place| place.kind.as_str()))
        .bind(place.map(|place| place.id.as_str()))
        .bind(&content.setup)
        .bind(id.to_string())
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }

    /// Writes the position of each row named.
    pub async fn set_positions(&mut self, positions: &[(RowId, i64)]) -> Result<(), sqlx::Error> {
        for (id, position) in positions {
            sqlx::query("UPDATE saved_tabs SET position = ? WHERE id = ?")
                .bind(position)
                .bind(id.to_string())
                .execute(&mut *self.connection)
                .await?;
        }
        Ok(())
    }

    /// Deletes the row `id`; answers whether there was one.
    pub async fn delete(&mut self, id: RowId) -> Result<bool, sqlx::Error> {
        let done = sqlx::query("DELETE FROM saved_tabs WHERE id = ?")
            .bind(id.to_string())
            .execute(&mut *self.connection)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
