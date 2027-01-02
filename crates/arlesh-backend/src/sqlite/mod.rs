//! [`SqliteBackend`]: the [`Backend`](super::Backend) port served in-process, by the core over the
//! local SQLite file — the app as it has always run (Standalone mode).
//!
//! Each method is what its command did before the port existed, moved here unchanged: it opens a
//! session from the [`SessionFactory`], calls the domain, and commits.

use arlesh_core::board::WriteOrigin;
use std::sync::Arc;

use arlesh_core::{
    board::Announce,
    database::session::SessionFactory,
    mcp::events::ChangeFeed,
    mindmap::publisher::{BoardPublisher, LocalClock, Sink},
    undo::stacks::UndoStacks,
};

mod access;
mod agents;
mod block_reasons;
mod commitments;
mod domains;
mod expectations;
mod flows;
mod gestures;
mod infos;
mod knowledge_base;
mod mindmap;
mod node_gestures;
mod push;
mod saved_tabs;
mod tasks;
mod undo;

/// The in-process backend over the local database.
pub struct SqliteBackend {
    /// The sole owner of the pool: every operation reaches the database through a session it
    /// hands out.
    factory: SessionFactory,
    /// The Undo and Redo Stacks, session-scoped: in memory, empty at every start.
    stacks: UndoStacks,
    /// Derives the board after every write this backend records and every minute, and tells the
    /// sink what changed (ADR 0020).
    publisher: BoardPublisher,
}

impl SqliteBackend {
    /// A backend over `factory`, with its stacks.
    ///
    /// Starts a board publisher on `runtime` over a feed of its own: `sink` is told each change
    /// event, which the shell turns into the windows' `board-changed`. The backend records a write
    /// itself where it knows one happened (a Gesture that wrote, undo and redo, the writes the
    /// journal does not see); an MCP write is recorded through [`Self::write_recorder`].
    pub fn new(
        factory: SessionFactory,
        stacks: UndoStacks,
        sink: Sink,
        runtime: &tokio::runtime::Handle,
    ) -> Self {
        let publisher = BoardPublisher::start(
            factory.clone(),
            ChangeFeed::new(),
            Arc::new(LocalClock),
            sink,
            runtime,
        );
        Self {
            factory,
            stacks,
            publisher,
        }
    }

    /// A backend like [`Self::new`] over a database with one connection: its publisher reads
    /// each board from a copy of it, so a write never waits for a read. What a Replica answers
    /// from.
    pub fn reading_copies(
        factory: SessionFactory,
        stacks: UndoStacks,
        sink: Sink,
        runtime: &tokio::runtime::Handle,
    ) -> Self {
        let publisher = BoardPublisher::start_reading_copies(
            factory.clone(),
            ChangeFeed::new(),
            Arc::new(LocalClock),
            sink,
            runtime,
        );
        Self {
            factory,
            stacks,
            publisher,
        }
    }

    /// A backend like [`Self::new`] that also publishes the source rows each write changed, on a
    /// clock of the caller's: what a server stand-in in a test is.
    pub fn with_rows(
        factory: SessionFactory,
        stacks: UndoStacks,
        clock: Arc<dyn arlesh_core::mindmap::publisher::Clock>,
        sink: Sink,
        runtime: &tokio::runtime::Handle,
    ) -> Self {
        let publisher = BoardPublisher::start_with_rows(
            factory.clone(),
            ChangeFeed::new(),
            clock,
            sink,
            runtime,
        );
        Self {
            factory,
            stacks,
            publisher,
        }
    }

    /// Tells the publisher a write by `origin` committed, so the board is derived and published
    /// again. For a Replica, which writes its database itself and announces it here.
    pub fn record_write(&self, origin: WriteOrigin) {
        self.publisher.record_write(origin);
    }

    /// The publisher this backend announces through.
    pub fn publisher(&self) -> &BoardPublisher {
        &self.publisher
    }

    /// The session factory over the database.
    pub fn factory(&self) -> &SessionFactory {
        &self.factory
    }

    /// What tells the publisher a write committed, for a writer that is not a command: the MCP
    /// endpoint hands it to every write an agent makes.
    pub fn write_recorder(&self) -> Announce {
        let publisher = self.publisher.clone();
        Arc::new(move |_origin: Option<&str>| {
            publisher.record_write(arlesh_core::board::WriteOrigin::Agent)
        })
    }
}

#[cfg(test)]
mod tests;
