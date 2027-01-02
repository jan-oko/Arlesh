//! The Undo Journal: a row-level history of the board, written by triggers.
//!
//! Every change to a journaled table lands in `undo_journal` as a before image, an after image,
//! or both — written by a SQL trigger, not by the command that made the change. There are 83
//! mutating commands; an inverse written per command is an obligation that has to be met 83 times
//! and again by every command written later, while a trigger cannot be forgotten by a command that
//! does not know it exists. See `docs/adr/0006-undo-via-a-trigger-written-row-journal.md`.
//!
//! This module owns the half of that design that is not SQL: the **ambient context** the triggers
//! read, the lifecycle of the journal itself, and the engine that reads the journal back.
//!
//! # The two stacks
//!
//! [`UndoStacks`] holds what the user did and what undo took back — one pair for the whole
//! application, in memory, cleared by a restart. A Gesture reaches the Undo Stack when
//! [`close_gesture`] ends it, carrying the `user` entries the journal recorded for it and nothing
//! else. [`undo`] takes the Gesture on top of that stack, applies the inverse of each of its
//! entries in reverse order inside **one** transaction, and moves it across to the Redo Stack;
//! [`redo`] does the same in the other direction. Neither writes a journal entry, because
//! reversing a change must not itself become a change to reverse.
//!
//! # Gestures
//!
//! A **Gesture** is one thing the user did, and the unit Ctrl+Z reverses. It is not a command:
//! pasting five nodes issues five commands and is one Ctrl+Z. So the boundary has to be opened by
//! whoever knows that the five belong together, which is the caller — [`UndoOperator::open_gesture`]
//! and [`UndoOperator::close_gesture`] are that protocol, exposed over IPC as the `open_gesture`
//! and `close_gesture` commands.
//!
//! Opens nest, and a nested open **joins** the gesture already running rather than starting a
//! second one — the same rule ADR 0004 gives transactions, for the same reason: only the outermost
//! caller can know where the boundary belongs. So the frontend may open a gesture around every
//! command it invokes and additionally around a run of them, and the run wins.
//!
//! A caller that means the run to be **all or nothing** ends it with [`abort_gesture`] instead of
//! [`close_gesture`] when it fails: the Gesture's writes are replayed in reverse and it reaches
//! neither stack, because a half-applied form is a state nobody asked for where a half-finished
//! paste is still five nodes the user can see and take back.
//!
//! ## Where this is weak, and how it fails
//!
//! The protocol is the one part of the design that a caller can forget, and it is worth being
//! plain about what forgetting costs.
//!
//! * A multi-command gesture that forgets its outer open **degrades to per-command undo**: five
//!   separate Ctrl+Z presses instead of one. Annoying, not wrong.
//! * A command invoked with no gesture open at all is journaled with a NULL `gesture_id` and is
//!   **not undoable**. The journal stays a faithful history and the stack simply does not offer
//!   it. This is the deliberate direction of the failure: a change that Ctrl+Z ignores is
//!   recoverable by hand, while a Ctrl+Z that reverses something the user did not ask about is
//!   not.
//! * Two gestures open concurrently from different callers would interleave, because the context
//!   is one row for the whole application. There is one user and one board, and the Undo Stack is
//!   app-wide by decision, so this is a statement about the shape rather than a race anyone can
//!   reach from the UI.
//!
//! The seam narrows on its own as command logic moves into Rust: a gesture that is already one
//! backend call needs no protocol at all.
//!
//! # Suppression and sources
//!
//! [`UndoOperator::set_suppressed`] turns the triggers off for the writer that set it, and
//! [`UndoOperator::set_source`] tags writes as coming from somewhere other than the user. Both
//! return the value they replaced, because both are meant to be **restored** — and both are meant
//! to be set inside a transaction. That is what makes one shared row safe: a transaction
//! [`SessionFactory::begin`](crate::database::session::SessionFactory::begin) opens holds SQLite's
//! single writer lock from its `BEGIN` until its commit, so for the whole life of the flag no
//! other connection can write at all, and no other connection's rows can be journaled under this
//! writer's flag or lose their entries to it. WAL does not loosen that — it lets a *reader* run
//! alongside, on the last committed snapshot, and a reader journals nothing. Setting either on a
//! pooled session leaves it set for everyone until something puts it back.

pub mod error;
pub mod model;
pub mod stacks;
pub mod statement;

use std::collections::BTreeMap;

use sqlx::SqliteConnection;

use crate::database::client::ClientId;
use crate::database::session::{Db, SessionFactory, Transactional};
use error::UndoError;
use model::{
    GestureId, GestureSummary, JournalEntry, RowImage, StackedGesture, UndoContext, WriteSource,
};
use stacks::{Stack, UndoStacks};
use statement::{Replay, SqlValue, Statement};

/// Tables that are deliberately **not** journaled.
///
/// The list is part of the design, not an optimisation, and each entry is here for a reason that
/// would survive being asked about:
///
/// * `undo_context`, `undo_journal` — journalling the journal is a loop.
/// * `server_tokens` — `arlesh-server`'s bearer tokens (migration 0097): issuing or revoking one
///   is not a board edit, and no Ctrl+Z may bring a revoked token back.
/// * `pairing_pins` — the server's pending device pairings (migration 0098): the same reason.
/// * `agent_pins`, `agent_pin_failures`, `agent_account_usage` and `connect_tokens` — PINs, their
///   failures, the accounts' usage reports and the server's connect token (migration 0101):
///   operational state, not choices to take back. (`agents` and `agent_accounts` are journaled
///   from migration 0102: Claim management is undoable.)
///
/// * `change_log` and `change_capture` — the buffer the server's board publisher reads the changed
///   rows from, and the switch that turns it on (migration 0111): sync plumbing, rewritten by every
///   write and never a choice to take back.
///
/// * `saved_tabs` — Saved Tabs (migration 0113, ADR 0023): a list of places to look from, not
///   board data. `Ctrl+Z` is for the board, and the app takes an update or a delete back with a
///   checked write of its own. Unlike the rest of this list it **is** replicated to devices.
///
/// `sqlite_*` and `_sqlx_migrations` are infrastructure rather than board data and are excluded by
/// name wherever tables are enumerated; they are not listed here because nothing about them is a
/// design decision.
///
/// `tests/undo_journal.rs` reads this list, enumerates the schema from `sqlite_master`, and fails
/// when a table that is not on it has no triggers — so the exclusion list cannot quietly grow by
/// omission. `scripts/generate-undo-triggers.sh` holds the same list, for the other direction.
pub const EXCLUDED_TABLES: &[&str] = &[
    "undo_context",
    "undo_journal",
    "server_tokens",
    "pairing_pins",
    "agent_pins",
    "agent_pin_failures",
    "agent_account_usage",
    "connect_tokens",
    "push_devices",
    "push_sent",
    "change_log",
    "change_capture",
    "saved_tabs",
];

/// How many Gestures the journal keeps before the oldest are dropped.
///
/// The stack is session-scoped and the journal is truncated at startup, so this is the only bound
/// a long session has. Entries with no Gesture count as one Gesture each, so an ungrouped write
/// cannot be kept alive by a group it never joined.
pub const MAX_JOURNALLED_GESTURES: usize = 100;

/// Empties the journal and clears the ambient context, at application start.
///
/// The Undo Stack is session-scoped: nothing should carry across runs, and a `suppressed` flag or
/// a half-open Gesture left behind by a crash mid-undo would otherwise silently stop the journal
/// recording for the whole of the next session.
#[tracing::instrument(skip(factory))]
pub async fn reset_journal(factory: &SessionFactory) -> Result<(), UndoError> {
    let mut db = factory.connect().await?;
    db.undo().reset().await
}

/// What closing a Gesture amounted to.
///
/// Two different questions, which used to be one and are not the same: *can the user take this
/// back*, and *did the board move*. A Gesture whose only writes were an agent's answers no to the
/// first and yes to the second — it never enters the user's Undo Stack, but a second window
/// showing that part of the board is now wrong.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GestureClose {
    /// What reached the Undo Stack, or `None` for a nested close or a Gesture the user cannot undo.
    pub undoable: Option<GestureSummary>,
    /// Whether the Gesture wrote to the board at all, whoever made the writes.
    ///
    /// Read straight off the journal rather than reported by the commands, which is what makes it
    /// impossible for a command to forget — see [`crate::board`].
    pub wrote: bool,
}

/// What an abort amounted to: what it took back, and whether anything it wrote still stands.
#[derive(Debug, Default)]
pub struct GestureAbort {
    /// What was reversed, or `None` for a nested close or a Gesture with nothing of the user's in it.
    pub taken_back: Option<GestureSummary>,
    /// Whether anything this Gesture wrote survives the abort, and so has to reach the other
    /// windows. See [`abort_gesture`].
    pub wrote: bool,
}

/// Closes one open Gesture and, when that ended it, puts it on the Undo Stack.
///
/// Returns what the Gesture amounted to — what the user can undo, and whether the board moved at
/// all. Both are empty for a nested close, which ends nothing. A Gesture that reaches the stack
/// also **empties the Redo Stack**: redo reapplies rows onto the board they were taken from, and a
/// new change means that is no longer the board in front of the user.
///
/// Pooled rather than transactional: the close and the read that follows it are two statements
/// with no invariant between them — the Gesture is already over, and the worst a reader racing
/// this could do is see the journal a moment early.
#[tracing::instrument(skip(factory, stacks))]
pub async fn close_gesture(
    factory: &SessionFactory,
    stacks: &UndoStacks,
) -> Result<GestureClose, UndoError> {
    let mut db = factory.connect().await?;
    let Some(gesture) = db.undo().close_gesture().await? else {
        return Ok(GestureClose::default());
    };
    // Two questions, and they are not the same one: what the user can take back, and whether the
    // board moved at all. An agent's write answers no to the first and yes to the second.
    let wrote = db.undo().wrote_anything(&gesture).await?;
    let entries = db.undo().entries_for(&gesture).await?;

    let Some(stacked) = StackedGesture::new(gesture, entries) else {
        return Ok(GestureClose {
            undoable: None,
            wrote,
        });
    };
    let summary = stacked.summary();
    stacks.record(stacked);
    tracing::info!(gesture = %summary.gesture, rows = summary.rows, "gesture is undoable");
    Ok(GestureClose {
        undoable: Some(summary),
        wrote,
    })
}

/// Closes one open Gesture and **takes back** everything it wrote, instead of offering it as a
/// step the user could reverse.
///
/// This is what makes a run of commands all-or-nothing. [`close_gesture`] commits: a Gesture that
/// threw halfway through still becomes a single Ctrl+Z, which is right for a paste — five nodes
/// pasted and a sixth refused is still five nodes the user can see and take back — and wrong for
/// an editor's Save, where the fields are one thing the user filled in and a half-applied form is
/// a state they never asked for. A caller that means the second one aborts.
///
/// Returns what it took back, or `None` when nothing was written or the close was a nested one.
/// **A nested abort cannot take anything back**: the outermost open owns the boundary (see the
/// module docs), so all this does at depth is close its own open and leave the gesture running.
/// Nothing in the app nests an abort inside another Gesture, and this is the documented shape
/// rather than a case with behaviour of its own.
///
/// The reversal is the undo engine's, so it is one transaction and all-or-nothing itself. It is
/// applied with journalling suppressed and the aborted entries are then dropped from the journal,
/// because the net effect on the board was nothing and a journal that still claimed the writes —
/// with no reversal recorded after them, suppression having seen to that — would be a history of
/// a board that never existed.
///
/// Neither stack is touched on the way through: an aborted Gesture is not an undo step and, never
/// having reached the Undo Stack, it does not clear the Redo Stack either. The **one** exception
/// is a reversal that fails. The writes then stand, and the honest thing is to offer them as a
/// step the user can reverse by hand rather than strand them outside the stacks entirely — so the
/// Gesture is recorded as [`close_gesture`] would have recorded it, and the error says so.
///
/// It reports `wrote` for the same reason [`close_gesture`] does, and the answer is not always no.
/// An abort takes back **the user's** writes; an agent's write that landed while the Gesture was
/// open was never this Gesture's to reverse, so it stands and the other windows still have to hear
/// about it. The question is asked *after* the reversal, which is what makes one predicate cover
/// both outcomes: [`UndoOperator::discard`] removes precisely what was undone, so whatever the
/// journal still holds for this Gesture is whatever the board still carries.
#[tracing::instrument(skip(factory, stacks))]
pub async fn abort_gesture(
    factory: &SessionFactory,
    stacks: &UndoStacks,
) -> Result<GestureAbort, UndoError> {
    // Scoped so the pooled session is back in the pool before `take_back` asks for a
    // transactional one: a single-connection pool would otherwise wait on itself forever.
    let closed = {
        let mut db = factory.connect().await?;
        let Some(gesture) = db.undo().close_gesture().await? else {
            return Ok(GestureAbort::default());
        };
        let entries = db.undo().entries_for(&gesture).await?;
        match StackedGesture::new(gesture.clone(), entries) {
            Some(stacked) => Some(stacked),
            // Nothing of the user's to take back. An agent's write may still have landed inside
            // this Gesture, and it is as real as any other — so the question is still asked.
            None => {
                let wrote = db.undo().wrote_anything(&gesture).await?;
                return Ok(GestureAbort {
                    taken_back: None,
                    wrote,
                });
            }
        }
    };

    let Some(stacked) = closed else {
        return Ok(GestureAbort::default());
    };
    let summary = stacked.summary();

    match take_back(factory, &stacked).await {
        Ok(wrote) => {
            tracing::info!(gesture = %summary.gesture, rows = summary.rows, "gesture aborted");
            Ok(GestureAbort {
                taken_back: Some(summary),
                wrote,
            })
        }
        Err(cause) => {
            stacks.record(stacked);
            Err(UndoError::AbortFailed {
                gesture: summary.gesture,
                cause: Box::new(cause),
            })
        }
    }
}

/// Reverses `gesture`'s entries and drops them from the journal, in one transaction.
///
/// Answers whether anything the Gesture wrote **still stands** afterwards — an agent's write it
/// never owned. Asked inside the transaction, after the discard, so it sees the board the commit
/// is about to make real rather than the one that existed before the reversal.
async fn take_back(factory: &SessionFactory, gesture: &StackedGesture) -> Result<bool, UndoError> {
    let mut db = factory.begin().await?;
    db.undo().replay(gesture.entries(), Replay::Inverse).await?;
    db.undo().discard(gesture.gesture()).await?;
    let wrote = db.undo().wrote_anything(gesture.gesture()).await?;
    db.commit().await?;
    Ok(wrote)
}

/// Reverses the most recent user Gesture, or does nothing when there is none.
///
/// Returns what it reversed, or `None` on an empty stack — a silent no-op rather than an error,
/// because a keystroke with nothing to act on is not a mistake the user made.
#[tracing::instrument(skip(factory, stacks))]
pub async fn undo(
    factory: &SessionFactory,
    stacks: &UndoStacks,
) -> Result<Option<GestureSummary>, UndoError> {
    replay_top(factory, stacks, Stack::Undo).await
}

/// Reapplies the most recently undone Gesture, or does nothing when there is none.
#[tracing::instrument(skip(factory, stacks))]
pub async fn redo(
    factory: &SessionFactory,
    stacks: &UndoStacks,
) -> Result<Option<GestureSummary>, UndoError> {
    replay_top(factory, stacks, Stack::Redo).await
}

/// The rows a Gesture touched, by table and rowid: each as it was before and as it was left.
type Touched<'entry> =
    BTreeMap<(&'entry str, i64), (Option<&'entry RowImage>, Option<&'entry RowImage>)>;

/// What taking one named Gesture back came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reversal {
    /// It was reversed.
    Undone,
    /// Every row it wrote already reads as it did before it; nothing was written.
    AlreadyUndone,
    /// Something it wrote has been written since, or the journal no longer holds it; nothing
    /// was written.
    Stale,
}

/// Reverses `gesture`, wherever it stands in this client's history, only while nothing it wrote
/// has been written since. So a newer step, this client's or anyone's, is never undone with it.
/// The check and the reversal are in the caller's transaction, which it commits to keep the
/// reversal and drops to refuse it; [`UndoStacks::forget`] follows a commit.
#[tracing::instrument(skip(db))]
pub async fn reverse_unchanged(
    db: &mut Db<Transactional>,
    gesture: &GestureId,
) -> Result<Reversal, UndoError> {
    let entries = db.undo().entries_for(gesture).await?;
    let Some(last) = entries.last().map(|entry| entry.seq) else {
        return Ok(Reversal::Stale);
    };
    // Each row once: as it was before the Gesture, and as the Gesture left it.
    let mut rows = Touched::new();
    for entry in &entries {
        rows.entry((entry.table.as_str(), entry.row_id))
            .or_insert((entry.before.as_ref(), None))
            .1 = entry.after.as_ref();
    }
    let (mut before, mut after) = (true, true);
    for ((table, row_id), (old, new)) in &rows {
        before &= db.undo().reads(table, *row_id, *old).await?;
        after &= db.undo().reads(table, *row_id, *new).await?;
    }
    if before {
        return Ok(Reversal::AlreadyUndone);
    }
    if !after || db.undo().written_since(last, &rows).await? {
        return Ok(Reversal::Stale);
    }
    db.undo().replay(&entries, Replay::Inverse).await?;
    Ok(Reversal::Undone)
}

/// Takes the Gesture on top of `from`, applies it, and moves it to the other stack.
///
/// The Gesture is taken off the stack before the replay and put back if the replay fails, so the
/// stacks and the board always agree: a failure leaves both exactly as they were, which is the
/// whole point of doing this in one transaction.
///
/// This is the one operation in the crate that opens its own transaction rather than joining a
/// caller's (ADR 0004). It has to: the transaction is not an implementation detail of the replay
/// but its definition — the boundary is where suppression is set and released, where foreign keys
/// are deferred to, and what makes a failure change nothing. There is no outer caller that could
/// own a boundary with those meanings.
async fn replay_top(
    factory: &SessionFactory,
    stacks: &UndoStacks,
    from: Stack,
) -> Result<Option<GestureSummary>, UndoError> {
    let Some(gesture) = stacks.take(from) else {
        tracing::debug!(?from, "nothing to replay");
        return Ok(None);
    };
    let summary = gesture.summary();

    match apply(factory, gesture.entries(), from.direction()).await {
        Ok(()) => {
            stacks.put(from.opposite(), gesture);
            tracing::info!(gesture = %summary.gesture, rows = summary.rows, ?from, "replayed");
            Ok(Some(summary))
        }
        Err(cause) => {
            stacks.put(from, gesture);
            Err(UndoError::ApplyFailed {
                gesture: summary.gesture,
                direction: match from {
                    Stack::Undo => "undo",
                    Stack::Redo => "redo",
                },
                cause: Box::new(cause),
            })
        }
    }
}

/// Applies `entries` in one transaction, or applies none of them.
///
/// The `?` on the replay drops the session without committing, which rolls back every statement it
/// ran **and** the suppression flag it set — the flag is a row in the same transaction, so there
/// is no failure path that can leave journalling off for the rest of the session.
async fn apply(
    factory: &SessionFactory,
    entries: &[JournalEntry],
    direction: Replay,
) -> Result<(), UndoError> {
    let mut db = factory.begin().await?;
    db.undo().replay(entries, direction).await?;
    db.commit().await?;
    Ok(())
}

/// One `undo_journal` row exactly as it is stored, before it becomes a [`JournalEntry`].
///
/// A named row rather than a six-wide tuple: two of its columns are `i64` and two are
/// `Option<String>`, so in a tuple nothing but position would keep them apart.
#[derive(sqlx::FromRow)]
struct JournalRow {
    /// The journal's total order.
    seq: i64,
    /// The table the changed row belongs to.
    table_name: String,
    /// The changed row's SQLite rowid.
    row_id: i64,
    /// `insert`, `update` or `delete`.
    operation: String,
    /// The row as it was, as JSON.
    before_image: Option<String>,
    /// The row as it became, as JSON.
    after_image: Option<String>,
}

impl JournalRow {
    /// Reads the row into the entry the engine replays, failing on anything the triggers could not
    /// have written.
    fn into_entry(self) -> Result<JournalEntry, UndoError> {
        Ok(JournalEntry {
            seq: self.seq,
            table: self.table_name,
            row_id: self.row_id,
            operation: self.operation.parse()?,
            before: self
                .before_image
                .as_deref()
                .map(RowImage::parse)
                .transpose()?,
            after: self
                .after_image
                .as_deref()
                .map(RowImage::parse)
                .transpose()?,
        })
    }
}

/// Reads and writes the ambient write context, and manages the journal's lifecycle.
///
/// Obtained as `db.undo()` and used inline; see [`Db`](crate::database::session::Db) for the
/// borrow rules and for where an operation belongs.
pub struct UndoOperator<'session> {
    /// The session's connection, borrowed for the duration of this operator's life.
    connection: &'session mut SqliteConnection,
    /// The client the session writes as: its Undo Stack holds this client's Gestures only.
    client: ClientId,
}

impl<'session> UndoOperator<'session> {
    /// Wraps the connection a session is lending, for a session writing as `client`.
    pub(crate) fn new(connection: &'session mut SqliteConnection, client: ClientId) -> Self {
        Self { connection, client }
    }

    /// Reads the ambient context every journal trigger sees.
    #[tracing::instrument(skip(self))]
    pub async fn context(&mut self) -> Result<UndoContext, UndoError> {
        let row: (Option<String>, i64, String, i64) = sqlx::query_as(
            "SELECT gesture_id, depth, source, suppressed FROM undo_context WHERE id = 1",
        )
        .fetch_one(&mut *self.connection)
        .await?;
        let (gesture_id, depth, source, suppressed) = row;
        Ok(UndoContext {
            gesture: gesture_id.map(GestureId),
            depth,
            source: source.parse()?,
            suppressed: suppressed != 0,
        })
    }

    /// Opens a Gesture, or joins the one already open, and returns the Gesture writes now belong
    /// to.
    ///
    /// Joining rather than nesting is the point: the outermost caller decides the boundary, so a
    /// paste that opens one gesture around five commands keeps it even though each command opens
    /// one of its own. Every open must be matched by a [`close_gesture`](Self::close_gesture).
    #[tracing::instrument(skip(self))]
    pub async fn open_gesture(&mut self) -> Result<GestureId, UndoError> {
        let gesture_id: String = sqlx::query_scalar(
            "UPDATE undo_context \
                SET gesture_id = COALESCE(gesture_id, lower(hex(randomblob(16)))), \
                    depth = depth + 1 \
              WHERE id = 1 \
          RETURNING gesture_id",
        )
        .fetch_one(&mut *self.connection)
        .await?;
        Ok(GestureId(gesture_id))
    }

    /// Closes one [`open_gesture`](Self::open_gesture), and returns the Gesture that ended.
    ///
    /// The Gesture itself ends only when the outermost open is closed — a nested close returns
    /// `None` — and that is also when the journal is pruned back to [`MAX_JOURNALLED_GESTURES`],
    /// since it is the one moment at which a whole Gesture is known to be finished. It is for the
    /// same reason the moment the Gesture becomes undoable; see the free
    /// [`close_gesture`](super::close_gesture), which is what a caller with a stack to update
    /// should use.
    ///
    /// Returns [`UndoError::NoGestureOpen`] when nothing is open, rather than silently doing
    /// nothing: an unmatched close means the pairing above it is broken, and the next gesture
    /// would otherwise be closed by someone else's stray call.
    #[tracing::instrument(skip(self))]
    pub async fn close_gesture(&mut self) -> Result<Option<GestureId>, UndoError> {
        // Read before writing: the statement below sets `gesture_id` to NULL as it closes the
        // outermost open, and `UPDATE … RETURNING` on SQLite yields the *new* row, so the Gesture
        // that just ended cannot come back from the statement that ends it.
        let closing: Option<String> =
            sqlx::query_scalar("SELECT gesture_id FROM undo_context WHERE id = 1")
                .fetch_one(&mut *self.connection)
                .await?;

        let remaining: i64 = sqlx::query_scalar(
            "UPDATE undo_context \
                SET depth = depth - 1, \
                    gesture_id = CASE WHEN depth - 1 = 0 THEN NULL ELSE gesture_id END \
              WHERE id = 1 AND depth > 0 \
          RETURNING depth",
        )
        .fetch_optional(&mut *self.connection)
        .await?
        .ok_or(UndoError::NoGestureOpen)?;

        if remaining > 0 {
            return Ok(None);
        }
        // Prune after the caller can no longer lose anything by it: the Gesture that just ended is
        // the newest and so is never what a prune drops, but reading it out first makes that a
        // fact about this order rather than about the cap.
        let ended = closing.map(GestureId);
        self.prune(MAX_JOURNALLED_GESTURES).await?;
        Ok(ended)
    }

    /// The `user` entries `gesture` produced through this session's client, oldest first.
    ///
    /// Filtered by source, which is the whole of how an agent's write stays out of the user's
    /// Ctrl+Z. The filter is per *entry* rather than per Gesture on purpose: an MCP write that
    /// landed while a user Gesture happened to be open carries that Gesture's id, because the
    /// ambient context is one row for the whole application, and it is the `source` column that
    /// tells the two apart.
    ///
    /// Filtered by client for the same reason, one level out: a Python session's write that landed
    /// while one of the app's Gestures was open carries that Gesture's id too, and the `client`
    /// column (migration 0092) is what keeps it off the app's Undo Stack.
    #[tracing::instrument(skip(self))]
    pub async fn entries_for(
        &mut self,
        gesture: &GestureId,
    ) -> Result<Vec<JournalEntry>, UndoError> {
        let rows: Vec<JournalRow> = sqlx::query_as(
            "SELECT seq, table_name, row_id, operation, before_image, after_image \
               FROM undo_journal \
              WHERE gesture_id = ? AND source = ? AND client = ? \
              ORDER BY seq",
        )
        .bind(&gesture.0)
        .bind(WriteSource::User.as_str())
        .bind(self.client.as_str())
        .fetch_all(&mut *self.connection)
        .await?;

        rows.into_iter().map(JournalRow::into_entry).collect()
    }

    /// Whether the row at `row_id` of `table` reads as `image`, or, with no image, is not there.
    async fn reads(
        &mut self,
        table: &str,
        row_id: i64,
        image: Option<&RowImage>,
    ) -> Result<bool, UndoError> {
        let statement = statement::matching(table, row_id, image)?;
        let mut query = sqlx::query_scalar::<_, i64>(statement.sql());
        for value in statement.values() {
            query = match value {
                SqlValue::Null => query.bind(Option::<String>::None),
                SqlValue::Integer(integer) => query.bind(*integer),
                SqlValue::Real(real) => query.bind(*real),
                SqlValue::Text(text) => query.bind(text.clone()),
            };
        }
        let found = query.fetch_one(&mut *self.connection).await?;
        Ok(found == i64::from(image.is_some()))
    }

    /// Whether an entry past `seq` writes one of `rows`, or names one of those the Gesture
    /// made: a child, a link or a note hung under it since would be lost with it.
    async fn written_since(&mut self, seq: i64, rows: &Touched<'_>) -> Result<bool, UndoError> {
        for ((table, row_id), (old, new)) in rows {
            let written: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM undo_journal \
                 WHERE seq > ? AND table_name = ? AND row_id = ?)",
            )
            .bind(seq)
            .bind(*table)
            .bind(*row_id)
            .fetch_one(&mut *self.connection)
            .await?;
            if written {
                return Ok(true);
            }
            let made = new.filter(|_| old.is_none()).and_then(|image| {
                image
                    .columns()
                    .find(|(name, _)| *name == "id")
                    .and_then(|(_, id)| id.as_str())
            });
            let Some(id) = made else { continue };
            let named: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM undo_journal \
                 WHERE seq > ? AND instr(after_image, ?) > 0)",
            )
            .bind(seq)
            .bind(format!("\"{id}\""))
            .fetch_one(&mut *self.connection)
            .await?;
            if named {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The newest `seq` the journal holds, or 0 when it is empty: a mark a Replica takes before a
    /// prediction, so the prediction's entries are exactly those past it.
    pub async fn newest_seq(&mut self) -> Result<i64, UndoError> {
        let seq: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM undo_journal")
            .fetch_one(&mut *self.connection)
            .await?;
        Ok(seq)
    }

    /// Every entry with `after < seq <= through`, whoever wrote it, oldest first. For a Replica
    /// taking a prediction back: unlike [`entries_for`](Self::entries_for) it is not a user's
    /// history but everything the local board wrote.
    pub async fn entries_between(
        &mut self,
        after: i64,
        through: i64,
    ) -> Result<Vec<JournalEntry>, UndoError> {
        let rows: Vec<JournalRow> = sqlx::query_as(
            "SELECT seq, table_name, row_id, operation, before_image, after_image \
               FROM undo_journal WHERE seq > ? AND seq <= ? ORDER BY seq",
        )
        .bind(after)
        .bind(through)
        .fetch_all(&mut *self.connection)
        .await?;
        rows.into_iter().map(JournalRow::into_entry).collect()
    }

    /// Deletes the entries with `after < seq <= through`, and returns how many went.
    pub async fn discard_between(&mut self, after: i64, through: i64) -> Result<u64, UndoError> {
        let removed = sqlx::query("DELETE FROM undo_journal WHERE seq > ? AND seq <= ?")
            .bind(after)
            .bind(through)
            .execute(&mut *self.connection)
            .await?
            .rows_affected();
        Ok(removed)
    }

    /// Whether a Gesture wrote to the board at all — **whoever** made the writes.
    ///
    /// Deliberately not [`UndoOperator::entries_for`] with the filter dropped: the two questions
    /// have different answers and different customers. The Undo Stack wants the user's writes,
    /// because Ctrl+Z is a history of the user; the other windows want anybody's, because a window
    /// showing a node an agent has just relabelled is wrong regardless of who relabelled it. See
    /// [`crate::board`].
    pub async fn wrote_anything(&mut self, gesture: &GestureId) -> Result<bool, UndoError> {
        let wrote: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM undo_journal WHERE gesture_id = ?)")
                .bind(&gesture.0)
                .fetch_one(&mut *self.connection)
                .await?;
        Ok(wrote)
    }

    /// Drops `gesture`'s `user` entries from the journal, and returns how many it removed.
    ///
    /// For an aborted Gesture, whose writes have just been reversed with journalling suppressed:
    /// leaving the forward entries there would leave the journal asserting changes the board no
    /// longer carries, with nothing after them to say they were taken back.
    ///
    /// Filtered by source and client for the same reason [`entries_for`](Self::entries_for) is —
    /// an agent's or another client's write that landed while this Gesture was open is not the
    /// Gesture's to reverse, so it is not the Gesture's to erase either.
    #[tracing::instrument(skip(self))]
    pub async fn discard(&mut self, gesture: &GestureId) -> Result<u64, UndoError> {
        let removed = sqlx::query(
            "DELETE FROM undo_journal WHERE gesture_id = ? AND source = ? AND client = ?",
        )
        .bind(&gesture.0)
        .bind(WriteSource::User.as_str())
        .bind(self.client.as_str())
        .execute(&mut *self.connection)
        .await?
        .rows_affected();
        Ok(removed)
    }

    /// Applies `entries` in `direction`, with journalling suppressed for the duration.
    ///
    /// Three things make this all-or-nothing, and each is here for a case that would otherwise
    /// leave the board half-reversed:
    ///
    /// * **One transaction.** The session is already transactional by type, so a caller cannot
    ///   reach this method without one.
    /// * **Foreign keys deferred to the commit.** A Gesture's entries are replayed in sequence
    ///   order, but a deleted subtree's rows were not necessarily journaled parent-first, and a
    ///   restore that inserts a child before its parent would fail against an immediate foreign
    ///   key even though the state it is building is perfectly consistent. What has to hold is the
    ///   end state. A violation that is *real* still fails, at the commit, and rolls everything
    ///   back. SQLite resets the setting when the transaction ends.
    /// * **Every statement built before any of them runs.** An entry the engine cannot read stops
    ///   the replay while the board is still untouched.
    ///
    /// Suppression is restored before returning, and a failure does not need it to be: the flag
    /// lives in a row written inside this same transaction, so a rollback puts it back.
    #[tracing::instrument(skip(self, entries), fields(entries = entries.len()))]
    pub async fn replay(
        &mut self,
        entries: &[JournalEntry],
        direction: Replay,
    ) -> Result<(), UndoError> {
        let statements = statement::plan(entries, direction)?;

        sqlx::query("PRAGMA defer_foreign_keys = ON")
            .execute(&mut *self.connection)
            .await?;
        let previously = self.set_suppressed(true).await?;

        for statement in &statements {
            self.execute(statement).await?;
        }

        self.set_suppressed(previously).await?;
        Ok(())
    }

    /// Runs one built statement, binding its values in order.
    async fn execute(&mut self, statement: &Statement) -> Result<(), UndoError> {
        let mut query = sqlx::query(statement.sql());
        for value in statement.values() {
            query = match value {
                SqlValue::Null => query.bind(Option::<String>::None),
                SqlValue::Integer(integer) => query.bind(*integer),
                SqlValue::Real(real) => query.bind(*real),
                SqlValue::Text(text) => query.bind(text.clone()),
            };
        }
        query.execute(&mut *self.connection).await?;
        Ok(())
    }

    // Both setters below read before they write. `UPDATE … RETURNING` on SQLite yields the *new*
    // row, so the replaced value cannot come back from the statement that replaces it; and a
    // caller that has to remember the old value itself in order to restore it is a caller that can
    // forget to.
    /// Tags subsequent writes on every connection with `source`, and returns the source it
    /// replaced.
    ///
    /// Call it as the first write of a transaction and restore the returned value as the last, so
    /// that the tag is true for exactly the writes it was set for — see the module docs on why the
    /// transaction is what makes one shared row safe.
    #[tracing::instrument(skip(self))]
    pub async fn set_source(&mut self, source: WriteSource) -> Result<WriteSource, UndoError> {
        let previous: String = sqlx::query_scalar("SELECT source FROM undo_context WHERE id = 1")
            .fetch_one(&mut *self.connection)
            .await?;
        sqlx::query("UPDATE undo_context SET source = ? WHERE id = 1")
            .bind(source.as_str())
            .execute(&mut *self.connection)
            .await?;
        previous.parse()
    }

    /// Turns journalling off (or back on) for every connection, and returns the flag it replaced.
    ///
    /// The undo path sets it for the duration of its own transaction: applying an inverse is a
    /// write like any other and would otherwise be journaled as one, so undo would record its own
    /// undoing. The same transaction rule as [`set_source`](Self::set_source) applies, and matters
    /// more here — a suppression left set drops every entry after it.
    #[tracing::instrument(skip(self))]
    pub async fn set_suppressed(&mut self, suppressed: bool) -> Result<bool, UndoError> {
        let previous: i64 = sqlx::query_scalar("SELECT suppressed FROM undo_context WHERE id = 1")
            .fetch_one(&mut *self.connection)
            .await?;
        sqlx::query("UPDATE undo_context SET suppressed = ? WHERE id = 1")
            .bind(i64::from(suppressed))
            .execute(&mut *self.connection)
            .await?;
        Ok(previous != 0)
    }

    /// Drops every entry outside the newest `max_gestures` Gestures, and returns how many it
    /// removed.
    ///
    /// An entry with no Gesture is its own Gesture for this purpose, so ungrouped writes age out
    /// one at a time instead of surviving as a single unbounded bucket.
    #[tracing::instrument(skip(self))]
    pub async fn prune(&mut self, max_gestures: usize) -> Result<u64, UndoError> {
        let removed = sqlx::query(
            "DELETE FROM undo_journal \
              WHERE COALESCE(gesture_id, 'entry:' || seq) NOT IN ( \
                    SELECT bucket FROM ( \
                        SELECT COALESCE(gesture_id, 'entry:' || seq) AS bucket, MAX(seq) AS newest \
                          FROM undo_journal \
                         GROUP BY bucket \
                         ORDER BY newest DESC \
                         LIMIT ?))",
        )
        .bind(i64::try_from(max_gestures).unwrap_or(i64::MAX))
        .execute(&mut *self.connection)
        .await?
        .rows_affected();
        Ok(removed)
    }

    /// Empties the journal and returns the ambient context to its defaults.
    ///
    /// Re-seeds the context row if it is missing, so that a journal which has somehow lost it
    /// starts recording again at the next launch instead of discarding every entry in silence —
    /// the triggers insert nothing when the row they read is not there.
    #[tracing::instrument(skip(self))]
    pub async fn reset(&mut self) -> Result<(), UndoError> {
        sqlx::query("DELETE FROM undo_journal")
            .execute(&mut *self.connection)
            .await?;
        sqlx::query(
            "INSERT INTO undo_context (id) VALUES (1) \
             ON CONFLICT (id) DO UPDATE \
                SET gesture_id = NULL, depth = 0, source = 'user', suppressed = 0, \
                    client = 'desktop'",
        )
        .execute(&mut *self.connection)
        .await?;
        Ok(())
    }
}
