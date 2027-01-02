//! Database sessions: a factory owning the pool, and sessions owning one connection each.
//!
//! A pool's contract is "give me *any* free connection", while a transaction is a claim on
//! *one*: a `BEGIN` issued on one connection has no authority over writes sent to another. So
//! atomicity requires the connection to be chosen once, at an operation's boundary, and used by
//! every write beneath it. That is what a [`Db`] session is — one connection, held for the
//! session's whole life, reached only through the per-resource operators it hands out.
//!
//! [`SessionFactory`] is the single owner of the pool. [`SessionFactory::connect`] yields a
//! `Db<Pooled>` for ordinary single-statement work; [`SessionFactory::begin`] yields a
//! `Db<Transactional>`, on which — and only on which — [`Db::commit`] exists. The two are
//! distinct types, so an operation that requires atomicity says so in its signature and cannot
//! be handed a pooled session by mistake.
//!
//! # A transactional session is a writer
//!
//! `begin` is the mode for operations that write, and it takes SQLite's single writer lock at the
//! `BEGIN`, before its first statement. That is not an optimisation, it is what makes the mode
//! usable at all: a transaction that reads first and writes later cannot *become* a writer once
//! another connection is one. SQLite refuses that upgrade with `SQLITE_BUSY` immediately and
//! skips the busy handler, because a transaction already holding a read lock cannot be made to
//! wait without risking deadlock — so no timeout, retry or journal mode rescues it. The only
//! remedy is to be the writer from the start, which is what `BEGIN IMMEDIATE` says.
//!
//! The cost is that two transactional sessions serialise: the second waits at its `BEGIN` for the
//! first to commit, up to the busy timeout [`crate::database`] sets. That is the honest price of
//! a single-writer database, paid as a queue instead of as a failure. Reads pay nothing — a
//! `Db<Pooled>` opens no transaction, and under WAL it never waits on a writer.
//!
//! See `docs/adr/0004-database-sessions-and-resource-operators.md`.

use std::collections::HashSet;
use std::ops::DerefMut;

use sqlx::pool::PoolConnection;
use sqlx::{Sqlite, SqliteConnection, Transaction};

use super::client::ClientId;
use super::DatabasePool;
use crate::access::AccessOperator;
use crate::block_reasons::BlockReasonOperator;
use crate::domains::DomainOperator;
use crate::flows::FlowOperator;
use crate::infos::InfoOperator;
use crate::knowledge_base::{EventOperator, PersonOperator, ThreadOperator};
use crate::nodes::id::RowId;
use crate::nodes::overlay::OverlayOperator;
use crate::nodes::relations::RelationOperator;
use crate::push::PushOperator;
use crate::saved_tabs::SavedTabOperator;
use crate::server_pairing::PairingPinOperator;
use crate::server_tokens::ServerTokenOperator;
use crate::tasks::answer_drafts::AnswerDraftOperator;
use crate::tasks::{CommitmentOperator, ExpectationOperator, GoalOperator, TaskOperator};
use crate::undo::UndoOperator;

/// Makes [`SessionMode`] sealed: only this module can name it, so only this module can add a
/// session mode. There are two, and there is no third for anyone to invent.
mod sealed {
    /// Supertrait of [`SessionMode`](super::SessionMode), unnameable outside this crate.
    pub trait ModeIsSealed {}
}

/// How a [`Db`] session holds its one connection: see [`Pooled`] and [`Transactional`].
///
/// Sealed — the two implementors are markers only, carry no data, and exist solely to give the
/// two session modes distinct types. Both handles dereference to [`SqliteConnection`], so every
/// resource operator is written once and serves both modes.
pub trait SessionMode: sealed::ModeIsSealed {
    /// The owned connection handle a session in this mode keeps for its whole life.
    type Handle: DerefMut<Target = SqliteConnection> + Send;
}

/// A session holding one connection checked out of the pool, with no transaction open.
///
/// Each statement commits on its own. A `Db<Pooled>` has nothing to commit, and so has no
/// [`Db::commit`] method. Type-level only: never instantiated.
pub struct Pooled;

/// A session holding one connection with a transaction open on it.
///
/// Writes are invisible to other connections until [`Db::commit`] is called, and are rolled back
/// if the session is dropped without it. Type-level only: never instantiated.
pub struct Transactional;

impl sealed::ModeIsSealed for Pooled {}
impl sealed::ModeIsSealed for Transactional {}

impl SessionMode for Pooled {
    type Handle = PoolConnection<Sqlite>;
}

impl SessionMode for Transactional {
    type Handle = Transaction<'static, Sqlite>;
}

/// One database session, owning exactly one connection for its whole life.
///
/// # Borrowing
///
/// Work is done through the per-resource operators the session hands out — `db.goals()`,
/// `db.tasks()`, `db.goals()` and so on. Each accessor borrows the session mutably for the
/// duration of a single call, so operators are used **inline** (`db.goals().create(…).await?`)
/// and never stored: binding two at once is a compile error, because both would be borrowing the
/// one connection the session owns. The diagnostic is "cannot borrow `*db` as mutable more than
/// once at a time", and the fix is always to stop holding the first operator, never to find a
/// way around the borrow.
///
/// # Where an operation lives
///
/// Three cases, and every database operation in this crate is exactly one of them:
///
/// 1. **One resource** — a method on that resource's operator, taking `&mut self`. Most of the
///    crate. `GoalOperator::list`, `TaskOperator::get`.
/// 2. **Several resources** — a free function taking `&mut Db<M>`, reaching each resource by
///    calling `db.goals()`, `db.tasks()` inline, one at a time. It takes the
///    session precisely because it needs more than one resource from it. `tasks`'
///    scope-containment rules are all of this kind.
/// 3. **Several resources, atomically** — the same, but taking `&mut Db<Transactional>`
///    specifically, so calling it non-atomically is a compile error rather than a silent
///    correctness bug. `start`, `fork_flow`, `convert_to_flow`, `set_iteration_done`, the subtree
///    deletes and `tasks::create_task`/`update_task` and their goal counterparts are all of this
///    kind. Such an operation **joins the caller's session and never opens its own**: only the
///    outermost caller decides the transaction boundary, and that is a standing rule the type
///    system does not enforce.
///
/// Which of 2 and 3 applies is decided by the operation's **consistency requirement**, not by
/// counting the statements it writes: any read a later write depends on — a containment check, a
/// cycle search — is a case-3 window, even when the write itself is a single statement.
///
/// Case 1 has a corollary worth stating, because case 3 is where the rules live: when an
/// operation splits into "the SQL" and "the SQL plus its rules", the operator half must be
/// **module-private**. `db.tasks().insert(request)` compiling from another module is a way to
/// write a row with the rules skipped, and the mechanically obvious translation of a legacy call
/// site is exactly that. `tasks` keeps `insert`, `update` and `delete_row` private for this
/// reason; only the case-3 free functions are reachable.
///
/// `flows` extends the same corollary to the second half of the consistency rule: every one of
/// its operations whose write depends on a read it took first — `update`, `delete`, the two item
/// updates, `set_recurrence`, `set_iteration_done`, `fork_flow` — is private on
/// the operator, with a `Db<Transactional>` free function ([`crate::flows::update_flow`] and its
/// siblings) as the only way in. An operator wraps a bare connection and is deliberately
/// mode-agnostic, so it cannot demand a transaction in its signature; only a free function over
/// the session can. What stays on the operator is what reads nothing first: single writes, and
/// multi-statement writes like `set_cycles` whose doc says they are not atomic alone.
///
/// The rule has exactly one exemption, and it is about **consequence, not shape**: a
/// check-then-write may stay an operator method when a **schema constraint independently enforces
/// the invariant the check is testing**, because then a lost race is a constraint error rather
/// than corruption. (`ScopeOperator` used to be the example, probing for a scope row before
/// inserting one; scopes are derived now and have no operator.)
/// `tasks::add_task_dependency` is the counter-example that fixes the boundary: nothing in the
/// schema expresses acyclicity, so two callers can each see no cycle and jointly create one, and
/// it is a free function over `Db<Transactional>`.
///
/// What is **not** sanctioned is reaching a second resource from inside an operator by minting a
/// sibling out of that operator's own connection borrow. It compiles, and it is how the
/// exclusivity this design buys gets quietly given back: the operator's `new` is crate-visible
/// only because this module lives in a different one, not as an escape hatch. An operator method
/// that finds it wants a second resource is case 2 wearing the wrong hat — move it out to a free
/// function over the session.
pub struct Db<M: SessionMode> {
    /// The one connection this session owns, either pooled or with a transaction open on it.
    handle: M::Handle,
    /// The client this session writes as — whose Gestures its Undo operator reads back.
    client: ClientId,
    /// The ambient context's `client` as it was before this session stamped its own over it, to
    /// put back at the commit. `None` when nothing was stamped: a pooled session, a desktop one,
    /// or a read-only one.
    restore_client: Option<String>,
    /// The plan checks of a run of writes, held back to be made once.
    plans: PlanChecks,
    /// The ids the copy now running has written, or `None` outside one: what its walks skip, so
    /// that a copy pasted into what it copies takes that as it stood.
    copied: Option<HashSet<RowId>>,
}

/// What a session knows of its own plan checks (`crate::mindmap::plan_guard`).
#[derive(Debug, Default)]
struct PlanChecks {
    /// The nodes written while checks are held, or `None` when each write checks itself.
    held: Option<Vec<String>>,
    /// How many times the board was audited through this session.
    #[cfg(test)]
    audits: u32,
}

impl<M: SessionMode> Db<M> {
    /// The one connection this session owns, as a plain sqlx executor.
    ///
    /// Private: callers reach the connection only through a resource operator, which is what
    /// keeps SQL out of the rest of the crate.
    fn connection(&mut self) -> &mut SqliteConnection {
        &mut self.handle
    }

    /// MCP access grants, and the node facts access is resolved from.
    pub fn access(&mut self) -> AccessOperator<'_> {
        AccessOperator::new(self.connection())
    }

    /// Agents: their Claims, PINs and accounts' usage, and the server's connect token.
    pub fn agents(&mut self) -> crate::agents::AgentOperator<'_> {
        crate::agents::AgentOperator::new(self.connection())
    }

    /// Block reasons — the reasons a task or goal is blocked.
    pub fn block_reasons(&mut self) -> BlockReasonOperator<'_> {
        BlockReasonOperator::new(self.connection())
    }

    /// The change log and the replicated rows (ADR 0017): see [`crate::replication`].
    pub fn replication(&mut self) -> crate::replication::ReplicationOperator<'_> {
        crate::replication::ReplicationOperator::new(self.connection())
    }

    /// `arlesh-server`'s bearer tokens, kept as digests.
    pub fn server_tokens(&mut self) -> ServerTokenOperator<'_> {
        ServerTokenOperator::new(self.connection())
    }

    /// `arlesh-server`'s push-notification devices and what each was told.
    pub fn push(&mut self) -> PushOperator<'_> {
        PushOperator::new(self.connection())
    }

    /// `arlesh-server`'s pending device pairings.
    pub fn pairing_pins(&mut self) -> PairingPinOperator<'_> {
        PairingPinOperator::new(self.connection())
    }

    /// Commitments — rules held over a window, kept or broken.
    pub fn commitments(&mut self) -> CommitmentOperator<'_> {
        CommitmentOperator::new(self.connection())
    }

    /// Expectations — waits that tasks depend on.
    pub fn expectations(&mut self) -> ExpectationOperator<'_> {
        ExpectationOperator::new(self.connection())
    }

    /// Saved Tabs: named tab setups shared between devices.
    pub fn saved_tabs(&mut self) -> SavedTabOperator<'_> {
        SavedTabOperator::new(self.connection())
    }

    /// Staged answers: drafts of answers not yet sent.
    pub fn answer_drafts(&mut self) -> AnswerDraftOperator<'_> {
        AnswerDraftOperator::new(self.connection())
    }

    /// Aspects, projects, domains and tags.
    pub fn domains(&mut self) -> DomainOperator<'_> {
        DomainOperator::new(self.connection())
    }

    /// Knowledge-base events.
    pub fn events(&mut self) -> EventOperator<'_> {
        EventOperator::new(self.connection())
    }

    /// Flow templates and their items, cycles, recurrences and instances.
    pub fn flows(&mut self) -> FlowOperator<'_> {
        FlowOperator::new(self.connection())
    }

    /// Goals — desired states.
    pub fn goals(&mut self) -> GoalOperator<'_> {
        GoalOperator::new(self.connection())
    }

    /// Free-standing notes attached to other resources.
    pub fn infos(&mut self) -> InfoOperator<'_> {
        InfoOperator::new(self.connection())
    }

    /// Knowledge-base people.
    pub fn people(&mut self) -> PersonOperator<'_> {
        PersonOperator::new(self.connection())
    }

    /// The overlays of derived nodes — what makes a Habit occurrence differ from its template.
    pub fn overlays(&mut self) -> OverlayOperator<'_> {
        OverlayOperator::new(self.connection())
    }

    /// The relations of derived nodes — their differences against their templates.
    pub fn relations(&mut self) -> RelationOperator<'_> {
        RelationOperator::new(self.connection())
    }

    /// Tasks — action items.
    pub fn tasks(&mut self) -> TaskOperator<'_> {
        TaskOperator::new(self.connection())
    }

    /// Knowledge-base threads.
    pub fn threads(&mut self) -> ThreadOperator<'_> {
        ThreadOperator::new(self.connection())
    }

    /// The Undo Journal's ambient context and lifecycle.
    ///
    /// Unlike its siblings this operator owns no board resource: the journal's *rows* are written
    /// by triggers, and what is reachable here is the context those triggers read. See
    /// [`crate::undo`].
    pub fn undo(&mut self) -> UndoOperator<'_> {
        let client = self.client.clone();
        UndoOperator::new(self.connection(), client)
    }
}

impl Db<Transactional> {
    /// Starts a copy run unless one is already under way, answering whether this call did.
    fn begin_copies(&mut self) -> bool {
        let began = self.copied.is_none();
        if began {
            self.copied = Some(HashSet::new());
        }
        began
    }

    /// Runs `copy` as part of the copy run under way, or as one of its own. Whatever it writes
    /// under one run is recorded with [`Self::note_copied`] and left out of what the run copies.
    pub(crate) async fn copying<T>(&mut self, copy: impl AsyncFnOnce(&mut Self) -> T) -> T {
        let began = self.begin_copies();
        let answer = copy(self).await;
        if began {
            self.copied = None;
        }
        answer
    }

    /// Records rows the copy run under way has written.
    pub(crate) fn note_copied(&mut self, ids: impl IntoIterator<Item = RowId>) {
        if let Some(copied) = &mut self.copied {
            copied.extend(ids);
        }
    }

    /// The rows the copy run under way has written.
    pub(crate) fn copied(&self) -> HashSet<RowId> {
        self.copied.clone().unwrap_or_default()
    }

    /// Holds back the plan checks of the writes that follow, until [`Self::release_plan_checks`].
    /// For a run of writes made or refused together, which one audit of the board can judge.
    pub(crate) fn hold_plan_checks(&mut self) {
        self.plans.held = Some(Vec::new());
    }

    /// Takes the nodes whose plan checks were held; the writes that follow check themselves again.
    pub(crate) fn release_plan_checks(&mut self) -> Vec<String> {
        self.plans.held.take().unwrap_or_default()
    }

    /// Adds `written` to the held checks, answering whether they are held.
    pub(crate) fn hold_plan_check(&mut self, written: &[String]) -> bool {
        match &mut self.plans.held {
            Some(held) => {
                held.extend_from_slice(written);
                true
            }
            None => false,
        }
    }

    /// Notes one audit of the board, for the tests that hold a gesture to its number.
    #[cfg(test)]
    pub(crate) fn note_plan_audit(&mut self) {
        self.plans.audits += 1;
    }

    /// How many times the board was audited through this session.
    #[cfg(test)]
    pub(crate) fn plan_audits(&self) -> u32 {
        self.plans.audits
    }

    /// Runs `step` inside a savepoint: when it fails, everything it wrote is taken back and the
    /// transaction carries on as it was before it. For a gesture that tolerates a refusal of one of
    /// its writes — planning ten Tasks of which one cannot take the Plan — without letting that
    /// write half-land.
    pub async fn tolerating<T, E>(
        &mut self,
        step: impl AsyncFnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<Result<T, E>, sqlx::Error> {
        sqlx::query("SAVEPOINT gesture_step")
            .execute(&mut *self.handle)
            .await?;
        let outcome = step(self).await;
        let statement = if outcome.is_ok() {
            "RELEASE gesture_step"
        } else {
            "ROLLBACK TO gesture_step"
        };
        sqlx::query(statement).execute(&mut *self.handle).await?;
        if outcome.is_err() {
            sqlx::query("RELEASE gesture_step")
                .execute(&mut *self.handle)
                .await?;
        }
        Ok(outcome)
    }

    /// Commits everything written through this session and releases its connection.
    ///
    /// Consumes the session, so nothing can be written after the commit. Dropping a
    /// `Db<Transactional>` without calling this rolls the transaction back silently — the one
    /// mistake the type system does not catch.
    ///
    /// ```no_run
    /// # use arlesh_core::database::session::SessionFactory;
    /// # async fn atomically(factory: &SessionFactory) -> Result<(), sqlx::Error> {
    /// let session = factory.begin().await?;
    /// session.commit().await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// A pooled session has nothing to commit, and saying otherwise does not compile — the same
    /// code with `connect` in place of `begin` is rejected:
    ///
    /// ```compile_fail,E0599
    /// # use arlesh_core::database::session::SessionFactory;
    /// # async fn atomically(factory: &SessionFactory) -> Result<(), sqlx::Error> {
    /// let session = factory.connect().await?;
    /// session.commit().await?;
    /// # Ok(())
    /// # }
    /// ```
    // On the two doctests above: the `E0599` on the second is advisory only — rustdoc enforces
    // doctest error codes on nightly and ignores them on stable, verified here by pinning the
    // wrong code and watching the test still pass. What makes the guard non-vacuous is the pair.
    // The blocks differ by exactly one identifier, `begin` versus `connect`, so the second cannot
    // be failing for an unrelated reason while the first still compiles. Keep them one word apart
    // if you edit either.
    ///
    /// A session that stamped its client over the ambient context (see
    /// [`SessionFactory::begin`]) puts the old value back as its last statement, so the context
    /// reads `desktop` again the moment the writer lock is released.
    #[tracing::instrument(skip(self))]
    pub async fn commit(mut self) -> Result<(), sqlx::Error> {
        if let Some(previous) = self.restore_client.take() {
            sqlx::query("UPDATE undo_context SET client = ? WHERE id = 1")
                .bind(previous)
                .execute(&mut *self.handle)
                .await?;
        }
        self.handle.commit().await
    }
}

/// Sole owner of the connection pool, and the only source of [`Db`] sessions.
///
/// Cloning is cheap: the pool is reference-counted, and every clone hands out sessions over the
/// same set of connections.
///
/// Every factory writes as one **client** ([`ClientId`]): the desktop app's is `desktop`, and
/// [`SessionFactory::new`] is that. A factory may instead be **read-only**, for a database opened
/// with SQLite's `mode=ro`; see [`crate::database::open`].
#[derive(Debug, Clone)]
pub struct SessionFactory {
    /// The pool sessions are drawn from. Nothing outside this module may reach it.
    pool: DatabasePool,
    /// The client every session from this factory writes as.
    client: ClientId,
    /// Whether the pool's connections are read-only.
    read_only: bool,
}

impl SessionFactory {
    /// Takes ownership of `pool`, writing as the desktop app. Called once, at bootstrap.
    pub fn new(pool: DatabasePool) -> Self {
        Self::with_client(pool, ClientId::desktop())
    }

    /// Takes ownership of `pool`, writing as `client`.
    pub fn with_client(pool: DatabasePool, client: ClientId) -> Self {
        Self {
            pool,
            client,
            read_only: false,
        }
    }

    /// Takes ownership of `pool`, whose connections are read-only.
    ///
    /// A read-only factory's [`begin`](Self::begin) opens a plain `BEGIN`: the immediate one takes
    /// the writer lock, which a read-only connection cannot have, and is there only to stop a
    /// read-then-write transaction failing to upgrade — which a session that cannot write never
    /// tries.
    pub fn read_only(pool: DatabasePool) -> Self {
        Self {
            pool,
            client: ClientId::desktop(),
            read_only: true,
        }
    }

    /// The client sessions from this factory write as.
    pub fn client(&self) -> &ClientId {
        &self.client
    }

    /// Whether sessions from this factory can write.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Closes every connection, waiting for sessions still out to come back first.
    ///
    /// The app never calls it — its pool lives as long as the process. A host that opens and
    /// closes databases (the Python bindings) does, so a closed database leaves no connection
    /// holding its file open.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// The pool itself, for tests that inspect what the sessions wrote.
    #[cfg(test)]
    pub(crate) fn pool_for_tests(&self) -> &DatabasePool {
        &self.pool
    }

    /// Checks one connection out of the pool, waiting if none is free.
    ///
    /// The resulting session has no transaction open: each statement commits on its own. Use it
    /// for reads and for operations that write at most once.
    #[tracing::instrument(skip(self))]
    pub async fn connect(&self) -> Result<Db<Pooled>, sqlx::Error> {
        let handle = self.pool.acquire().await?;
        Ok(Db {
            handle,
            client: self.client.clone(),
            restore_client: None,
            plans: PlanChecks::default(),
            copied: None,
        })
    }

    /// Checks one connection out of the pool and opens a write transaction on it.
    ///
    /// Everything written through the resulting session lands atomically, or not at all:
    /// [`Db::commit`] applies it, and dropping the session without committing discards it.
    ///
    /// The transaction is **immediate**: the writer lock is taken here, at the `BEGIN`, rather
    /// than at the session's first write. A deferred `BEGIN` — sqlx's default, and what this was
    /// until `Arlesh-odd` — defers the lock to the first write, by which time the session is
    /// holding a read lock and SQLite will refuse the upgrade outright if anyone else is writing.
    /// That refusal is not retryable, so the read-then-write shape every composite operation has
    /// (`load_mindmap` reads thirteen lists before it mints a single scope row) was one
    /// concurrent writer away from failing. See this module's header.
    ///
    /// So `begin` can now **wait**, for as long as another writer holds the lock and no longer
    /// than the busy timeout [`crate::database`] sets. There is no second, read-only entry point
    /// beside it: a session that only reads wants [`Self::connect`], which is what its own doc
    /// already says.
    ///
    /// # Client stamping
    ///
    /// The Undo Journal's triggers stamp every entry with the `client` in the ambient context
    /// (migration 0092), which reads `desktop` whenever no transaction is open. A factory writing
    /// as any other client stamps its own name there as this transaction's first statement, and
    /// [`Db::commit`] puts the old value back as its last. Both happen under the writer lock this
    /// `BEGIN` takes, so no other connection — in this process or another — ever sees the change,
    /// and a rollback undoes it with everything else. This is why a non-desktop client writes only
    /// through `begin`: a pooled write has no transaction to hide the stamp in.
    #[tracing::instrument(skip(self))]
    pub async fn begin(&self) -> Result<Db<Transactional>, sqlx::Error> {
        if self.read_only {
            let handle = self.pool.begin_with("BEGIN").await?;
            return Ok(Db {
                handle,
                client: self.client.clone(),
                restore_client: None,
                plans: PlanChecks::default(),
                copied: None,
            });
        }
        let mut handle = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let restore_client = if self.client.is_desktop() {
            None
        } else {
            Some(stamp_client(&mut handle, &self.client).await?)
        };
        Ok(Db {
            handle,
            client: self.client.clone(),
            restore_client,
            plans: PlanChecks::default(),
            copied: None,
        })
    }
}

impl SessionFactory {
    /// Checks one connection out of the pool and opens a **read** transaction on it: a consistent
    /// snapshot of the board that takes no writer lock and stamps nothing.
    ///
    /// For a derive that writes nothing and runs often (the [`publisher`](crate::mindmap::publisher)
    /// derives after every write and every minute): [`Self::begin`] would hold the writer lock for
    /// the whole derive, so every write waits on it, and would stamp the ambient client twice,
    /// which writes to the file even though nothing is written to the board. Writing through the
    /// session it returns is not what it is for: the transaction is deferred, so a write would
    /// take the lock late, as `begin` was changed to avoid.
    #[tracing::instrument(skip(self))]
    pub async fn begin_read(&self) -> Result<Db<Transactional>, sqlx::Error> {
        let handle = self.pool.begin_with("BEGIN").await?;
        Ok(Db {
            handle,
            client: self.client.clone(),
            restore_client: None,
            plans: PlanChecks::default(),
            copied: None,
        })
    }
}

impl Db<Pooled> {
    /// Copies this session's database, as it stands now, into a new in-memory one of its own, and
    /// gives this session's connection back before the copy is opened.
    ///
    /// For a database with one connection, such as a Replica's: a long read there would make
    /// every write wait for it, and the copy takes milliseconds. Each copy is a new connection:
    /// loading a second one into a connection that has read the first crashes SQLite in its next
    /// prepare.
    #[tracing::instrument(skip(self))]
    pub async fn copy(mut self) -> Result<SessionFactory, sqlx::Error> {
        let bytes = self.connection().serialize(None).await?;
        let client = self.client.clone();
        drop(self);
        // No timeouts: a pool with them leaves a task sleeping for minutes after it is dropped,
        // and a board is copied after every write.
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect("sqlite::memory:")
            .await?;
        pool.acquire().await?.deserialize(None, bytes, true).await?;
        Ok(SessionFactory::with_client(pool, client))
    }
}

/// Writes `client` into the ambient context, and returns the value it replaced.
async fn stamp_client(
    connection: &mut SqliteConnection,
    client: &ClientId,
) -> Result<String, sqlx::Error> {
    let previous: String = sqlx::query_scalar("SELECT client FROM undo_context WHERE id = 1")
        .fetch_one(&mut *connection)
        .await?;
    sqlx::query("UPDATE undo_context SET client = ? WHERE id = 1")
        .bind(client.as_str())
        .execute(&mut *connection)
        .await?;
    Ok(previous)
}

#[cfg(test)]
mod tests;
