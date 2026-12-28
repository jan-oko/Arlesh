//! A copy of a database as of one moment, for `arlesh-server`'s `GET /backup`.
//!
//! It is taken here, with the SQLite the core is built with, because the process already has the
//! live file open. SQLite's locks are POSIX locks, which belong to the process: a second SQLite
//! library (Python's `sqlite3`, say) closing the file would drop the core's locks too, and the
//! next outside program to close the database would delete the write-ahead log still in use.

use std::path::Path;
use std::time::Duration;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection};

/// How long the copy waits for a lock before giving up: long, since nobody is at a screen.
const BUSY_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a snapshot could not be taken.
#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    /// The destination's path is not text, which SQLite's statement needs it to be.
    #[error("the snapshot's path is not valid UTF-8")]
    TargetNotText,
    /// The source could not be read or the copy could not be written.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Copies the database at `source` into `target`, which must be missing or empty.
///
/// The copy is of one moment, whole in one file and not in WAL mode. The source is opened
/// read-only, and in WAL mode its writers carry on while the copy is made.
#[tracing::instrument]
pub async fn snapshot(source: &Path, target: &Path) -> Result<(), SnapshotError> {
    let target = target.to_str().ok_or(SnapshotError::TargetNotText)?;
    let mut live = SqliteConnectOptions::new()
        .filename(source)
        .read_only(true)
        .busy_timeout(BUSY_TIMEOUT)
        .connect()
        .await?;
    let copied = sqlx::query("VACUUM INTO ?")
        .bind(target)
        .execute(&mut live)
        .await;
    live.close().await?;
    copied?;
    Ok(())
}

#[cfg(test)]
mod tests;
