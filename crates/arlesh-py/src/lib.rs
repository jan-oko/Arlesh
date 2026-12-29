#![deny(clippy::all)]
#![deny(missing_docs)]
//! Python bindings for `arlesh-core`: a second host beside the desktop app.
//!
//! This crate is the narrow native half of the `arlesh` Python package. It speaks JSON across the
//! boundary in both directions — every request is one tagged object ([`request::Request`]), every
//! answer the serde form the desktop frontend already receives — and the Python half turns that
//! into typed calls and pydantic models generated from the same types' JSON Schema
//! ([`schema::document`]). Keeping the native surface to a handful of entry points is what lets
//! the operation table live in one Rust `match` rather than in a hundred PyO3 signatures.
//!
//! Database calls are **async**: each returns an awaitable, run on the Tokio runtime
//! `pyo3-async-runtimes` owns. The pure rules ([`rules`]) do no I/O and are plain calls.
//!
//! A failure crosses as [`NativeError`] carrying a serialised `WireError` — its `kind`, `message`
//! and `details` — which the Python half raises as the exception class for that kind.

mod backend_calls;
mod errors;
mod hold;
mod http_backend;
mod mcp;
mod opening;
mod push;
mod request;
mod rules;
mod schema;
mod shared;
mod snapshot;
mod tokens;

use std::path::PathBuf;
use std::sync::Arc;

use arlesh_core::database::session::SessionFactory;
use arlesh_core::mcp::{events::ExpectationsQuery, ArleshMcp};
use arlesh_core::mindmap::publisher::{BoardPublisher, LocalClock};
use arlesh_core::undo::stacks::UndoStacks;
use pyo3::prelude::*;

use errors::{raise, NativeError};

/// An open database: the factory its sessions come from, and where it lives.
#[pyclass(module = "arlesh._native", frozen)]
struct NativeDatabase {
    /// Hands out every session a call runs in.
    factory: SessionFactory,
    /// The database file, for what lives beside it (its agents' tables).
    path: Arc<PathBuf>,
    /// The MCP endpoint this database serves, while it serves one.
    serving: Arc<tokio::sync::Mutex<Option<mcp::Serving>>>,
    /// This open's Undo and Redo Stacks. The server keeps one write-open per client, so these
    /// are that client's — undo is per device.
    stacks: Arc<UndoStacks>,
    /// What answers the MCP over this database, when it was opened for writing. Built once, so
    /// the one idle connection its calls borrow is started once.
    mcp: Option<ArleshMcp>,
}

impl NativeDatabase {
    /// The board publisher, or the refusal when none was started for this file.
    fn publisher(&self) -> PyResult<BoardPublisher> {
        shared::for_database(&self.path)
            .publisher
            .get()
            .cloned()
            .ok_or_else(|| {
                raise(arlesh_core::error::WireError::not_permitted(
                    "the board publisher was not started",
                ))
            })
    }

    /// The MCP handler, or the refusal of a read-only database.
    fn mcp(&self) -> PyResult<ArleshMcp> {
        self.mcp.clone().ok_or_else(|| raise(mcp::read_only()))
    }

    /// The MCP handler for the session `session_id`: bound to the Agent that session attached as.
    /// A request with no session, or one this process does not know, is an unattached one.
    fn mcp_for(&self, session_id: Option<&str>) -> PyResult<ArleshMcp> {
        let binding = session_id
            .and_then(|id| shared::for_database(&self.path).sessions.get(id))
            .unwrap_or_default();
        Ok(self.mcp()?.for_session(binding))
    }
}

#[pymethods]
impl NativeDatabase {
    /// Runs one request — a JSON object tagged by `op` — and answers its result as JSON.
    fn call<'py>(&self, py: Python<'py>, request: String) -> PyResult<Bound<'py, PyAny>> {
        let factory = self.factory.clone();
        let path = Arc::clone(&self.path);
        let stacks = Arc::clone(&self.stacks);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            request::run(&factory, &path, &stacks, &request)
                .await
                .map_err(raise)
        })
    }

    /// The client this database writes as, or `None` when it was opened read-only.
    /// The board's revision: how many writes have been committed to this database file, through
    /// any open of it in this process, since the process started.
    #[getter]
    fn revision(&self) -> u64 {
        shared::for_database(&self.path).changes.revision()
    }

    /// Who caused the writes after revision `previous` up to `reached`: `"user"`, `"agent"` or
    /// `"time"` (no write at all). The notifier leaves what the user did out of its pushes.
    fn origin_between(&self, previous: u64, reached: u64) -> &'static str {
        match shared::for_database(&self.path)
            .changes
            .origin_between(previous, reached)
        {
            arlesh_core::board::ChangeOrigin::User => "user",
            arlesh_core::board::ChangeOrigin::Agent => "agent",
            arlesh_core::board::ChangeOrigin::Time => "time",
        }
    }

    /// The run of this process: names the board's revisions and publications.
    #[getter]
    fn epoch(&self) -> String {
        shared::for_database(&self.path).changes.epoch().to_string()
    }

    /// Starts the board publisher over this open's factory, once per database file: it derives
    /// the board after every committed write and every minute, and keeps the latest publication
    /// and the last change events for `board_current` and `board_events_after`. Each event also
    /// carries the replicated source rows it changed, with their hash (`source`), for a client's
    /// Replica: the server publishes them, so this turns the change log's capture on.
    fn start_publisher(&self) {
        let shared = shared::for_database(&self.path);
        shared.publisher.get_or_init(|| {
            BoardPublisher::start_with_rows(
                self.factory.clone(),
                shared.changes.clone(),
                Arc::new(LocalClock),
                Arc::new(|_| {}),
                pyo3_async_runtimes::tokio::get_runtime().handle(),
            )
        });
    }

    /// The latest publication, as `(board JSON, head JSON, derived-at)`; waits for the first.
    fn board_current<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let publisher = self.publisher()?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let publication = publisher.current().await;
            let body = publication.json().map_err(publication_failure)?;
            let head = serde_json::to_string(&publication.head()).map_err(publication_failure)?;
            let now = serde_json::to_string(&publication.now).map_err(publication_failure)?;
            Ok((body.to_string(), head, now.trim_matches('"').to_string()))
        })
    }

    /// The change events after publication `after`, each `(seq, JSON)`; waits up to `wait`
    /// seconds for the next one. One `reload` event when the ring no longer holds them all.
    #[pyo3(signature = (after, wait, rows=false))]
    fn board_events_after<'py>(
        &self,
        py: Python<'py>,
        after: u64,
        wait: f64,
        rows: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let publisher = self.publisher()?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let events = publisher
                .after(after, std::time::Duration::from_secs_f64(wait.max(0.0)))
                .await;
            Ok(events
                .into_iter()
                .map(|event| (event.seq, event.wire(rows).into_owned()))
                .collect::<Vec<_>>())
        })
    }

    /// Gives up the change-log capture this process holds, at a clean shutdown.
    fn stop_publisher<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let publisher = self.publisher()?;
        let factory = self.factory.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            publisher.release_capture(&factory).await;
            Ok(())
        })
    }

    /// The device snapshot as JSON: every replicated row, the epoch and revision it is at, where
    /// its rows stand in the change log, their hash and the schema version
    /// (`arlesh_core::replication`). Read in one transaction.
    fn board_snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let factory = self.factory.clone();
        let shared = shared::for_database(&self.path);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            // Before the read: a write that lands during it makes the snapshot look older than it
            // is, never newer.
            let revision = shared.changes.revision();
            let epoch = shared.changes.epoch().to_string();
            arlesh_core::replication::device_snapshot(&factory, &epoch, revision)
                .await
                .map_err(|error| raise(arlesh_core::error::WireError::from(error)))
        })
    }

    /// The latest publication's head as JSON, or `None` before the first.
    fn board_head(&self) -> PyResult<Option<String>> {
        self.publisher()?
            .head()
            .map(|head| serde_json::to_string(&head).map_err(publication_failure))
            .transpose()
    }

    /// Waits until the board's revision is past `after`, and answers it: what `GET /events/changes`
    /// streams.
    fn next_change<'py>(&self, py: Python<'py>, after: u64) -> PyResult<Bound<'py, PyAny>> {
        let shared = shared::for_database(&self.path);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            Ok(shared.changes.after(after).await)
        })
    }

    /// What the long poll of `GET /events/expectations` answers, as JSON: `{revision, epoch,
    /// changes}`, waiting up to `wait` seconds for a change past `after`.
    ///
    /// `agent_token` is the asking agent's own token: the answer then holds only the waits inside
    /// its Claim. A token that is no agent's is refused.
    #[pyo3(signature = (agentic, after, epoch, wait, agent_token=None))]
    fn expectations_poll<'py>(
        &self,
        py: Python<'py>,
        agentic: bool,
        after: Option<u64>,
        epoch: Option<String>,
        wait: Option<u64>,
        agent_token: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let factory = self.factory.clone();
        let streams = shared::for_database(&self.path).streams();
        let mut query = ExpectationsQuery {
            agentic,
            after,
            epoch,
            wait,
            agent: None,
        };
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            if let Some(token) = agent_token {
                query.agent = Some(
                    arlesh_core::mcp::events::agent_of(&factory, &token)
                        .await
                        .map_err(|error| raise(arlesh_core::error::WireError::from_error(error)))?
                        .ok_or_else(|| {
                            raise(arlesh_core::error::WireError::not_permitted(
                                "that is not an agent token",
                            ))
                        })?,
                );
            }
            arlesh_core::mcp::events::poll_answer(&factory, &streams, &query)
                .await
                .map_err(|error| raise(arlesh_core::error::WireError::from_error(error)))
        })
    }

    /// Opens an MCP session and answers its id, which the client sends with every later request.
    fn mcp_open_session(&self) -> PyResult<String> {
        shared::for_database(&self.path)
            .sessions
            .open()
            .map_err(|error| {
                raise(errors::Failure::new(
                    arlesh_core::error::WireErrorKind::Internal,
                    error.to_string(),
                ))
            })
    }

    /// Whether `session_id` is a session this process opened and has not forgotten.
    fn mcp_has_session(&self, session_id: &str) -> bool {
        shared::for_database(&self.path)
            .sessions
            .get(session_id)
            .is_some()
    }

    /// Forgets an MCP session. Answers whether there was one.
    fn mcp_close_session(&self, session_id: &str) -> bool {
        shared::for_database(&self.path).sessions.close(session_id)
    }

    /// Every tool as `tools/list` serves it, as a JSON array.
    fn mcp_tools(&self) -> PyResult<String> {
        serde_json::to_string(&self.mcp()?.tools()).map_err(|error| {
            raise(errors::Failure::new(
                arlesh_core::error::WireErrorKind::Internal,
                error.to_string(),
            ))
        })
    }

    /// The instructions an agent is given on connecting: the guide to the tools, then its roots.
    fn mcp_instructions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mcp = self.mcp()?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move { Ok(mcp.instructions().await) })
    }

    /// The answer to `initialize` for these `params` (JSON), as `{"result": ...}` or
    /// `{"error": ...}`.
    #[pyo3(signature = (params, session_id=None))]
    fn mcp_initialize<'py>(
        &self,
        py: Python<'py>,
        params: String,
        session_id: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mcp = self.mcp_for(session_id.as_deref())?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let params = parse(&params)?;
            Ok(mcp.answer_initialize(params).await.to_string())
        })
    }

    /// The answer to `tools/call` for the tool `name` and `arguments` (a JSON object), as
    /// `{"result": ...}` or `{"error": ...}`; `protocol_version` is the client's own, from the
    /// request, which decides whether the result names its `resultType`. Runs on this database's own connection, so a write
    /// is journaled under its client.
    #[pyo3(signature = (name, arguments, protocol_version, session_id=None))]
    fn mcp_call<'py>(
        &self,
        py: Python<'py>,
        name: String,
        arguments: String,
        protocol_version: Option<String>,
        session_id: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mcp = self.mcp_for(session_id.as_deref())?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let arguments = parse(&arguments)?;
            Ok(mcp
                .answer_call(&name, arguments, protocol_version.as_deref())
                .await
                .to_string())
        })
    }

    #[getter]
    fn client(&self) -> Option<String> {
        if self.factory.is_read_only() {
            return None;
        }
        Some(self.factory.client().to_string())
    }

    /// Serves the MCP endpoint over this database on loopback `host:port` (0 picks a free port),
    /// and answers the port it bound. Refused on a read-only database, on a non-loopback host,
    /// and while this database already serves one.
    #[pyo3(signature = (host, port))]
    fn serve_mcp<'py>(
        &self,
        py: Python<'py>,
        host: String,
        port: u16,
    ) -> PyResult<Bound<'py, PyAny>> {
        let factory = self.factory.clone();
        let path = Arc::clone(&self.path);
        let serving = Arc::clone(&self.serving);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut slot = serving.lock().await;
            if slot.is_some() {
                return Err(raise(
                    errors::Failure::new(
                        arlesh_core::error::WireErrorKind::InvalidRequest,
                        "this database already serves the MCP endpoint",
                    )
                    .with_details(serde_json::json!({ "reason": "already_serving" })),
                ));
            }
            let (bound, running) = mcp::serve(factory, &path, &host, port)
                .await
                .map_err(raise)?;
            *slot = Some(running);
            Ok(bound)
        })
    }

    /// Stops serving the MCP endpoint, if this database serves one.
    fn stop_mcp<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let serving = Arc::clone(&self.serving);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            stop(&serving).await;
            Ok(())
        })
    }

    /// Stops the MCP endpoint, if one is served, then closes every connection once calls still
    /// running have finished.
    /// Empties the journal and clears the ambient Gesture, as the desktop app does at every start:
    /// a Gesture left open by a crash mid-write would otherwise swallow every later write. For the
    /// server's startup only — the server holds the database, so no other writer is mid-Gesture.
    fn reset_undo<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let factory = self.factory.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            arlesh_core::undo::reset_journal(&factory)
                .await
                .map_err(|error| raise(arlesh_core::error::WireError::from_error(error)))
        })
    }

    fn close<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let factory = self.factory.clone();
        let serving = Arc::clone(&self.serving);
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            stop(&serving).await;
            factory.close().await;
            Ok(())
        })
    }
}

/// A publication that cannot be written out.
fn publication_failure(error: serde_json::Error) -> PyErr {
    raise(errors::Failure::new(
        arlesh_core::error::WireErrorKind::InvalidRequest,
        error.to_string(),
    ))
}

/// `text` as JSON.
fn parse(text: &str) -> PyResult<serde_json::Value> {
    serde_json::from_str(text).map_err(|error| {
        raise(errors::Failure::new(
            arlesh_core::error::WireErrorKind::InvalidRequest,
            error.to_string(),
        ))
    })
}

/// Stops the endpoint in `serving`, if there is one.
async fn stop(serving: &tokio::sync::Mutex<Option<mcp::Serving>>) {
    let running = serving.lock().await.take();
    if let Some(running) = running {
        running.stop().await;
    }
}

/// Opens the database at `path`: read-only when `client` is `None`, otherwise for writing as
/// `client` — refused while the desktop app holds it, unless `force`.
#[pyfunction]
#[pyo3(signature = (path, client, force))]
fn open(
    py: Python<'_>,
    path: PathBuf,
    client: Option<String>,
    force: bool,
) -> PyResult<Bound<'_, PyAny>> {
    pyo3_async_runtimes::tokio::future_into_py(py, async move {
        let factory = opening::open(&path, client.as_deref(), force)
            .await
            .map_err(raise)?;
        let mcp = mcp::handler(&factory, &path);
        Ok(NativeDatabase {
            mcp,
            factory,
            path: Arc::new(path),
            serving: Arc::new(tokio::sync::Mutex::new(None)),
            stacks: Arc::new(UndoStacks::new()),
        })
    })
}

/// Makes `name`, an IANA time zone name, the zone this process reads its wall clock in: what the
/// board is derived at, writes are stamped with and the publisher ticks by. Refused for a name no
/// zone has. `None` goes back to the machine's own zone.
#[pyfunction]
fn set_time_zone(name: Option<&str>) -> PyResult<()> {
    let Some(name) = name else {
        arlesh_core::clock::clear_time_zone();
        return Ok(());
    };
    arlesh_core::clock::set_time_zone(name).map_err(|error| {
        raise(errors::Failure::new(
            arlesh_core::error::WireErrorKind::InvalidRequest,
            error.to_string(),
        ))
    })
}

/// Runs one pure rule — a JSON object tagged by `rule` — and answers its result as JSON.
/// Runs one call on `arlesh-server`'s token table in the database at `path`, and waits for it:
/// the token store's way in, which is not a coroutine. See [`tokens`].
#[pyfunction]
fn token_call(py: Python<'_>, path: PathBuf, request: String) -> PyResult<String> {
    py.detach(move || tokens::run(&path, &request))
        .map_err(raise)
}

/// Runs one call on `arlesh-server`'s push-notification tables in the database at `path`, and
/// waits for it. See [`push`].
#[pyfunction]
fn push_call(py: Python<'_>, path: PathBuf, request: String) -> PyResult<String> {
    py.detach(move || push::run(&path, &request)).map_err(raise)
}

/// The stack each of the bindings' runtime workers gets.
const WORKER_STACK_BYTES: usize = 16 * 1024 * 1024;

#[pyfunction]
fn rule(request: &str) -> PyResult<String> {
    rules::run(request).map_err(raise)
}

/// The JSON Schema of every type the API takes or returns, as one document of `$defs`.
#[pyfunction]
fn json_schema() -> PyResult<String> {
    serde_json::to_string_pretty(&schema::document())
        .map_err(|error| pyo3::exceptions::PyRuntimeError::new_err(error.to_string()))
}

/// The native module, imported as `arlesh._native`.
#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    // The core's writes are deep async call chains, and a gesture runs several inside one future;
    // in a debug build their frames overflow tokio's default 2 MiB worker stack (a segfault, not
    // an error). The desktop app's runtime is Tauri's; this is the bindings' own.
    let mut runtime = tokio::runtime::Builder::new_multi_thread();
    runtime.enable_all().thread_stack_size(WORKER_STACK_BYTES);
    pyo3_async_runtimes::tokio::init(runtime);
    module.add_class::<NativeDatabase>()?;
    module.add_class::<hold::NativeHold>()?;
    module.add_class::<http_backend::NativeHttpBackend>()?;
    module.add_function(wrap_pyfunction!(open, module)?)?;
    module.add_function(wrap_pyfunction!(http_backend::connect, module)?)?;
    module.add_function(wrap_pyfunction!(http_backend::pair_start, module)?)?;
    module.add_function(wrap_pyfunction!(http_backend::pair_poll, module)?)?;
    module.add_function(wrap_pyfunction!(hold::hold, module)?)?;
    module.add_function(wrap_pyfunction!(set_time_zone, module)?)?;
    module.add_function(wrap_pyfunction!(rule, module)?)?;
    module.add_function(wrap_pyfunction!(token_call, module)?)?;
    module.add_function(wrap_pyfunction!(push_call, module)?)?;
    module.add_function(wrap_pyfunction!(snapshot::snapshot_database, module)?)?;
    module.add_function(wrap_pyfunction!(json_schema, module)?)?;
    module.add("NativeError", module.py().get_type::<NativeError>())?;
    Ok(())
}
