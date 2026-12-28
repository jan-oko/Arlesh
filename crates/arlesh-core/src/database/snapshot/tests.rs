use std::path::PathBuf;

use sqlx::SqlitePool;

use super::*;

/// A directory of its own, holding a WAL database with one committed row.
async fn live_database(name: &str) -> (PathBuf, SqlitePool) {
    let directory = std::env::temp_dir().join(format!(
        "arlesh-snapshot-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let options = SqliteConnectOptions::new()
        .filename(directory.join("live.db"))
        .create_if_missing(true);
    let pool = crate::database::connect_with(options, false).await.unwrap();
    for statement in [
        "CREATE TABLE notes (body TEXT NOT NULL)",
        "INSERT INTO notes VALUES ('committed')",
    ] {
        sqlx::query(statement).execute(&pool).await.unwrap();
    }
    (directory, pool)
}

async fn answer(database: &Path, query: &str) -> Vec<String> {
    let mut connection = SqliteConnectOptions::new()
        .filename(database)
        .read_only(true)
        .connect()
        .await
        .unwrap();
    let rows = sqlx::query_scalar(query)
        .fetch_all(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();
    rows
}

#[tokio::test]
async fn the_copy_holds_what_was_committed_and_is_not_in_wal_mode() {
    let (directory, live) = live_database("copy").await;
    let mut writing = live.begin().await.unwrap();
    sqlx::query("INSERT INTO notes VALUES ('not yet')")
        .execute(&mut *writing)
        .await
        .unwrap();
    let copy = directory.join("copy.db");

    snapshot(&directory.join("live.db"), &copy).await.unwrap();

    writing.commit().await.unwrap();
    assert_eq!(answer(&copy, "SELECT body FROM notes").await, ["committed"]);
    assert_eq!(answer(&copy, "PRAGMA journal_mode").await, ["delete"]);
}

#[tokio::test]
async fn a_source_that_is_not_there_is_an_error_and_is_not_created() {
    let (directory, _live) = live_database("missing").await;
    let source = directory.join("nothing.db");

    let refused = snapshot(&source, &directory.join("copy.db")).await;

    assert!(matches!(refused, Err(SnapshotError::Database(_))));
    assert!(!source.exists());
}
