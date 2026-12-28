//! What replication moves between a server and a client's Replica: rows, and where the stream of
//! them stands. Plain values; the rules that make them live in [`super::rules`] and the reads that
//! fill them in [`super`].

use serde::{Deserialize, Serialize};

/// One replicated row as a change says it, or as the log was written: the row it names, in the
/// order it happened, and what it became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowChange {
    /// Its place in the change log. Monotonic across the life of the database file.
    pub seq: i64,
    /// The table.
    pub table: String,
    /// The row's SQLite `rowid`: how a Replica names the row, since a table's own key may be a
    /// composite or change in the very write that is reported.
    pub rowid: i64,
    /// The row after the change, in [canonical form](super::rules::hash), or `None` when the row is
    /// gone.
    pub image: Option<String>,
}

/// One replicated row as a snapshot holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRow {
    /// The table.
    pub table: String,
    /// The row's SQLite `rowid`.
    pub rowid: i64,
    /// The row in [canonical form](super::rules::hash).
    pub image: String,
}

/// Where the replicated rows stand: how far along the change log they are, and their hash.
///
/// A client that holds the rows up to `upto` computes the same `hash` over them
/// ([`super::rules::hash::board_hash`]); a difference means a row changed behind the feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceHead {
    /// The change-log position the rows are at.
    pub upto: i64,
    /// The hash of every replicated row at that position, as 16 lowercase hex digits.
    pub hash: String,
}

/// A usage window an account has filled. Its table stays on the server (it is bookkeeping every
/// report rewrites, and no part of the hash), but a Replica needs the full ones to derive the
/// capacity blocks itself, so they travel beside the rows, as a whole set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullWindow {
    /// The account that filled it.
    pub account: String,
    /// Which window.
    pub window_kind: String,
    /// When it resets: a Replica lifts the block at this instant by its own clock.
    pub resets_at: String,
}

/// What one publication says about the replicated rows: the rows that changed since the one before,
/// and the chain that lets a client tell it missed one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceDelta {
    /// The position of the publication before: the delta applies to a client whose rows are at
    /// least here.
    pub base: i64,
    /// The position after this delta.
    pub upto: i64,
    /// The hash of every replicated row at `upto`, as 16 lowercase hex digits.
    pub hash: String,
    /// Each row that changed, once, as it last became, in log order.
    pub rows: Vec<RowChange>,
    /// The log and the database disagreed (a change the log never held), so the tracker was
    /// started again from the rows: `hash` is the database's, `rows` are empty, and a client that
    /// applied the feed must fetch a snapshot.
    pub resynced: bool,
    /// Every full usage window, or `None` when the publisher says nothing of them (an older
    /// server), in which case a Replica keeps what it has.
    pub full_windows: Option<Vec<FullWindow>>,
}

impl SourceDelta {
    /// Whether the delta changes no row.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// What a publisher's turn read in one write transaction while it held the capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drained {
    /// The log since the last turn, oldest first; deleted in the same transaction.
    pub entries: Vec<RowChange>,
    /// The change-log position of the database in that transaction.
    pub position: i64,
    /// The hash of every replicated row, read from the database in that transaction.
    pub hash: String,
    /// Those rows, for starting again when the log fell short of them.
    pub rows: Vec<StoredRow>,
    /// Every full usage window at that moment.
    pub full_windows: Vec<FullWindow>,
}

/// Every replicated row, read in one transaction: what a device starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The change-log position the rows are at.
    pub upto: i64,
    /// The hash of the rows, as 16 lowercase hex digits.
    pub hash: String,
    /// The newest migration the database has applied: client and server must agree on it.
    pub schema_version: i64,
    /// Every row of every replicated table, by table then `rowid`.
    pub rows: Vec<StoredRow>,
    /// Every full usage window, or `None` from a server that does not say.
    pub full_windows: Option<Vec<FullWindow>>,
}
