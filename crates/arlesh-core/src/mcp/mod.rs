//! MCP server exposing Arlesh's reads to an agent.
//!
//! A second adapter over the session layer, sibling to the app crate's `commands`: both open a
//! session from the same [`SessionFactory`] and delegate to the same stateless resource operators,
//! and neither depends on the other. The Tauri commands serve the app's own frontend; these tools
//! serve an MCP client — Claude Code, Claude Desktop — over localhost HTTP.
//!
//! # Shape of the surface
//!
//! Nine tools rather than one per command. [`ArleshMcp::snapshot`] returns the whole planning
//! graph in one payload, so the read tools beside it exist only for what it does not carry: scope
//! resolution, the knowledge base, and the handful of per-item and what-if reads. An MCP client
//! pays context for every tool definition it loads, which is why the surface is grouped rather
//! than mirrored.
//!
//! # Reads and writes
//!
//! Three tools write something the user sees. [`ArleshMcp::tasks`] creates, edits, moves,
//! re-statuses and archives Tasks — creating anywhere inside the roots, never under a Task marked
//! Not agentic, and changing only Tasks that read as Agentic. [`ArleshMcp::waits`] raises an
//! agentic wait under one — "the agent is waiting on you" — and [`ArleshMcp::infos`] hangs a note
//! (an Info) under one. [`ArleshMcp::agents`] attaches a session as an Agent and manages its Claim, which is no node;
//! the agents' tables are journaled for the user's own Settings edits and stay off every stack
//! for the agent's. Every other tool, [`ArleshMcp::snapshot`] included, is annotated
//! `read_only_hint = true` and writes nothing. Every write is journaled under the `mcp` source, so none enters the user's Undo Stack.
//!
//! # Ids
//!
//! Every tool that names a node takes its row id or its **short id** — see [`ids`] — and the
//! snapshot sends each node's `short_id` beside its `id`.
//!
//! # Access
//!
//! The MCP sees only the **MCP roots** the user chose, and nothing at all until they choose one:
//! every tool reads the roots afresh, omits what lies outside them from what it returns, and
//! refuses a request naming such a node as `not_permitted`. Private nodes stay hidden inside a
//! root, and only an Agentic Task inside one can be written. The roots themselves are named in
//! the instructions each connection receives. See [`access`] and [`crate::access`].
//!
//! See `docs/superpowers/specs/2026-09-16-mcp-server-design.md`.

mod access;
mod agentic;
mod agents;
mod answers;
mod caller;
mod delegation;
mod detached;
pub mod door;
pub mod endpoint;
pub mod events;
mod flows;
pub mod ids;
mod infos;
mod kb;
mod lookup;
pub mod paging;
pub mod params;
mod relations;
mod result;
mod schema;
mod scopes;
pub mod session;
mod short;
mod snapshot;
mod tasks;
mod wait_list;
mod waits;

use std::sync::Arc;

use chrono::NaiveDateTime;

use rmcp::{
    handler::server::tool::ToolRouter,
    model::{InitializeRequestParams, InitializeResult},
    service::RequestContext,
    tool_handler,
    transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    },
    ErrorData, RoleServer, ServerHandler,
};

use crate::board::{self, Announce};
use crate::database::session::SessionFactory;

/// The default localhost port the MCP endpoint binds to.
pub const DEFAULT_PORT: u16 = 4747;

/// Environment variable overriding [`DEFAULT_PORT`].
pub const PORT_ENV_VAR: &str = "ARLESH_MCP_PORT";

/// Who is calling a handler.
#[derive(Clone, Debug)]
enum Callers {
    /// Every call is the user's own view: the MCP roots, no Claim, nothing to attach. For code that
    /// calls the tools in-process, and the tests that do.
    Anyone,
    /// Every call is made over one session, which must attach as an Agent before it may call
    /// anything but the attach tool, and then sees only its Claim.
    Session(session::Binding),
}

/// The MCP tool handler. Holds a [`SessionFactory`] and a way to say the board changed — every
/// tool opens its own session per call, exactly as a command does.
#[derive(Clone)]
pub struct ArleshMcp {
    factory: SessionFactory,
    /// Told after the one tool that writes has committed, so an open window catches up.
    ///
    /// A closure rather than an `AppHandle`, so that nothing in this module has to know what a
    /// window is — an agent's write is not made *in* a window, and every window needs telling.
    announce: Announce,
    /// What time it is, for the writes and the short-id reads that derive the board. The wall
    /// clock, unless a test fixes it with [`ArleshMcp::with_clock`].
    clock: Clock,
    tool_router: ToolRouter<Self>,
    /// Who is calling: anyone, in-process, or one session that must attach.
    callers: Callers,
    /// What a tool call needs of a connection when none is behind it — see [`detached`].
    detached: Arc<std::sync::OnceLock<detached::Detached>>,
    /// The child agent this one call runs as, when it carried a `sub_token`. Set on a clone made
    /// for that call alone: the session's [`session::Binding`] is never changed by it.
    acting: Option<crate::agents::model::AgentId>,
}

/// A source of the current local time.
type Clock = Arc<dyn Fn() -> NaiveDateTime + Send + Sync>;

impl ArleshMcp {
    /// Builds a handler over `factory`, combining the per-resource tool routers.
    ///
    /// Each tool module declares its own router so that a tool lives in one file with the types it
    /// needs; they are summed here, which is also the single place a new tool has to be added.
    pub fn new(factory: SessionFactory) -> Self {
        Self {
            factory,
            detached: Arc::default(),
            acting: None,
            // Silent until [`ArleshMcp::announcing`] says otherwise, so a handler built by a test
            // — which has no windows — needs no ceremony to stand up.
            announce: board::silent(),
            clock: Arc::new(crate::clock::now),
            callers: Callers::Anyone,
            tool_router: Self::flattened(
                Self::snapshot_router()
                    + Self::scopes_router()
                    + Self::kb_router()
                    + Self::tasks_router()
                    + Self::flows_router()
                    + Self::waits_router()
                    + Self::infos_router()
                    + Self::agents_router(),
            ),
        }
    }

    /// This handler for sessions that must **attach** as an Agent before they may call anything
    /// but the attach tool, and then see only their Claim. What an endpoint serves; the bare
    /// [`ArleshMcp::new`] is the in-process, unrestricted one.
    pub fn requiring_attachment(self) -> Self {
        self.for_session(session::Binding::default())
    }

    /// This handler for the one session `binding` belongs to. Every call over it is that session's:
    /// unattached until it attaches, then the Agent it attached as.
    pub fn for_session(mut self, binding: session::Binding) -> Self {
        self.callers = Callers::Session(binding);
        self
    }

    /// `router` with every tool's input schema flattened to one object — see [`schema`].
    fn flattened(mut router: ToolRouter<Self>) -> ToolRouter<Self> {
        for route in router.map.values_mut() {
            schema::flatten_tool(&mut route.attr);
            schema::add_sub_token(&mut route.attr);
        }
        router
    }

    /// Every registered tool as `tools/list` serves it: name, description and input schema.
    pub fn tools(&self) -> Vec<rmcp::model::Tool> {
        self.tool_router.list_all()
    }

    /// Gives this handler somewhere to send a board change.
    ///
    /// Separate from [`ArleshMcp::new`] rather than an argument to it, because it is the running
    /// app's business and no test's: every integration test builds a handler over a pool, and
    /// none of them has a window to tell.
    pub fn announcing(mut self, announce: Announce) -> Self {
        self.announce = announce;
        self
    }

    /// Fixes the time this handler's writes and short-id reads derive the board at.
    ///
    /// For tests: a Habit's occurrences are derived up to "now", so a test naming one needs the
    /// board derived at the instant its fixture assumes.
    pub fn with_clock(mut self, clock: impl Fn() -> NaiveDateTime + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    /// The current time, by this handler's clock.
    fn now(&self) -> NaiveDateTime {
        (self.clock)()
    }

    /// The names of every registered tool.
    ///
    /// Exists so a test can catch a router dropped from the sum in [`ArleshMcp::new`] — a tool
    /// that silently stops being served is otherwise invisible until an agent asks for it.
    pub fn tool_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .tool_router
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect();
        names.sort();
        names
    }

    /// The instructions an agent is given on connecting: the fixed guide to the tools, then the
    /// MCP roots this connection can see.
    ///
    /// Read per connection rather than cached, so a root added or removed — or retitled — is in
    /// the next session's instructions without anything having to say it changed. A failure to
    /// read the roots is logged and said in the text rather than failing the handshake: an agent
    /// told nothing about its roots still gets the tools, and every tool reads the roots afresh
    /// anyway.
    pub async fn instructions(&self) -> String {
        let base = self.get_info().instructions.unwrap_or_default();
        let roots = match self.roots_instructions().await {
            Ok(roots) => roots,
            Err(error) => {
                tracing::warn!(error = %error, "could not read the MCP roots for the instructions");
                "MCP ROOTS: could not be read just now. Every tool still applies them; a request \
                 naming a node outside them is refused as not_permitted."
                    .to_string()
            }
        };
        format!("{base}\n\n{roots}")
    }

    /// The handshake's answer to `request`, the same one a connected client is given: the
    /// negotiated protocol version, the capabilities, and the [`instructions`](Self::instructions).
    ///
    /// Public so a host that speaks the protocol itself — the Python server — answers `initialize`
    /// with the Rust server's own words.
    pub async fn initialize_result(
        &self,
        request: &InitializeRequestParams,
    ) -> Result<InitializeResult, ErrorData> {
        let mut result = self.negotiate_initialize(request)?;
        result.instructions = Some(self.instructions().await);
        Ok(result)
    }

    /// Runs the tool `name` with `arguments` exactly as a connected client's `tools/call` would,
    /// and answers what that call answers: a result (a domain failure is a result with
    /// `is_error`), or a protocol error (an unknown tool).
    ///
    /// For a host that speaks the protocol itself. The tools never read the connection they are
    /// called over, so none is needed — see [`detached`].
    pub async fn call(
        &self,
        name: &str,
        arguments: Option<rmcp::model::JsonObject>,
    ) -> Result<rmcp::model::CallToolResponse, ErrorData> {
        let mut request = rmcp::model::CallToolRequestParams::new(name.to_owned());
        request.arguments = arguments;
        let context = self
            .detached
            .get_or_init(detached::Detached::start)
            .context();
        <Self as ServerHandler>::call_tool(self, request, context).await
    }

    /// What a connection is told of its own view: the MCP roots in-process; over a session, how to
    /// attach, or — once attached — who it is and the Claim that is its whole view.
    async fn roots_instructions(&self) -> Result<String, crate::error::AppError> {
        let mut db = self.factory.connect().await?;
        if let Callers::Session(binding) = &self.callers {
            let nodes = db.access().catalogue().await?;
            let view = match binding.agent() {
                Some(id) => crate::agents::service::view(&mut db, id).await?,
                None => None,
            };
            return Ok(access::agent_instructions(&nodes, view.as_ref()));
        }
        let nodes = db.access().catalogue().await?;
        let roots = db.access().roots().await?;
        let stored: Vec<_> = nodes
            .iter()
            .map(crate::access::model::CatalogueNode::stored)
            .collect();
        let map = crate::access::resolve::AccessMap::resolve(&stored, &roots);
        Ok(access::roots_instructions(&nodes, &roots, &map))
    }
}

// `instructions` is what an agent reads before it calls anything, so it points at the snapshot,
// says the snapshot is paged — an agent that stops after one page silently sees a fraction of the
// board — and names the one thing the payload does not make obvious: windows are scope IDs. The
// MCP roots are appended per connection by `initialize` below, since they are the user's to change.
#[tool_handler(
    router = self.tool_router,
    name = "Arlesh",
    instructions = "Arlesh's task-management and knowledge-base data, limited to the MCP roots the user has opened to you (listed at the end). You may create tasks (arlesh_tasks.create — anywhere inside the roots except under a task marked Not agentic; what you create is always Agentic) and edit, re-status and move Agentic tasks (arlesh_tasks.update/set_status/move) and archive and unarchive Agentic tasks (arlesh_tasks.archive and unarchive; a stored task archived by hand takes its whole subtree with it, and a Habit occurrence is archived as the app archives one); set_status is a compare-and-set naming the status you last saw. create and update also set a task's time_scope, plan, on_scope_exit, asynchronous, block_reasons, tags and prerequisites (dependencies on create; add_/remove_dependencies and add_/remove_tags on update) — record \"X after Y\" as X's dependency on Y; an update lands whole or not at all. arlesh_waits raises a wait under an Agentic task — a question when you need the user (\"the agent is waiting on you\"), a review (raise_review: title, summary, optional links of {label, url} and hand_tests, a list of what the user can try by hand) when you hand finished work back for their verdict, or with question: false when you wait on something else, like CI — releases it (a question only with the answer, e.g. one you got by asking the user yourself; a review only with the verdict, approved or changes_requested, and the note the user gave you in your own session — never your own verdict) and reads it with get (a review carries review: {links, hand_tests, verdict} — after approved merge the PR and set the task done, after changes_requested fix it and raise a new review) (get_many reads several, and says gone for one that no longer exists). arlesh_waits.watch takes the ids of waits you want to hear about, checks that each is an agentic wait you can see and returns their current states; it changes nothing. If your session says Arlesh notifications are on, rely on them: waits you ask, raise (a review included) or watch notify you when they are released, reopened, archived or deleted, so do not poll get and do not sleep. Otherwise do not wait on a wait: nothing will wake you, so ask the question where your conversation can carry the answer too. arlesh_infos.create hangs a note (an Info: a one-line body and optional details) under an Agentic task — e.g. to keep a long title's full wording when you shorten the title. arlesh_agents is your identity: until your session attaches (with a one-time PIN) it is the only tool you may call; once attached you see only the subtree you claimed (arlesh_agents.claim, pause, resume, release), and arlesh_agents.lock marks you at capacity — your claimed Agentic tasks then read blocked (block reason \"Agents at capacity\") so Start offers none — until arlesh_agents.unlock; the usage of your account's plan limits is reported with arlesh_agents.report_usage. Everything else is read-only. Every node comes back with id, short_id and full_id; name one by any of them, as a string — its row id, or a prefix or suffix (3+ characters) of its full id such as the short_id (a new node's short id is the end of its id); an id matching several nodes is refused as ambiguous_id, listing them. When writing, a parameter left out means unchanged and null means clear. An Agentic task carries an agentic_brief (priority \"MW\", \"A\", \"B\" or \"C\", most urgent first, or null; spec, design, acceptance, notes): read it before working the task; a task with no spec cannot be claimed. The user writes a task's details as Infos (notes) under it: arlesh_tasks.get returns them as `infos`, and every task in the snapshot carries `info_count` — read a task's Infos before you work it. An Agentic task's status is todo, on_agent, review, doing or done: claim one with set_status todo -> on_agent, finish it with done; to hand it to the user, raise a question with arlesh_waits.ask or a review with arlesh_waits.raise_review — it reads review until the user answers, then on_agent again (or todo, if you asked before claiming it — a question under a todo task reads review too, and set_status expected then names review); doing means the user is on it. You never set doing or review. Start with arlesh_snapshot.load — `now` is optional and defaults to the current time; add `agentic: {}` (or `{\"max_priority\": \"A\"}`) for just the Agentic tasks: the whole planning graph — tasks, goals, flows, domains, dependencies and derived lifecycles. It is PAGED: a response carries what fits plus next_cursor, and you must keep calling with that cursor until it is null or you will only have seen part of the board. A section missing from a page is one you have not reached yet; an empty section arrives as []. Narrow with `sections` when you know what you need. Tasks and goals carry their windows as boundary scope IDs, not dates: resolve them with arlesh_scopes.resolve_many. The other tools cover what the snapshot omits; each tool's description lists its operations and the parameters each takes. Details: a node's origin says whether it is a Habit occurrence (id a UUID), a commitment's verdict is recorded, never inferred, and a parent under a domain-table row is named project (a Project) or domain (any other subtype)."
)]
impl ServerHandler for ArleshMcp {
    /// A tool call: turned away unless the session has attached (the attach tool excepted), and
    /// otherwise the tool's own answer.
    async fn call_tool(
        &self,
        mut request: rmcp::model::CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, ErrorData> {
        let sub_token = match take_sub_token(&mut request) {
            Ok(token) => token,
            Err(refusal) => return refusal.map(Into::into),
        };
        if let Some(refusal) = self.admit(&request.name) {
            return refusal.map(Into::into);
        }
        self.note_activity().await;
        let acting_as_child;
        let handler = match sub_token {
            None => self,
            Some(token) => match self.as_child(&token).await {
                Ok(child) => {
                    acting_as_child = child;
                    &acting_as_child
                }
                Err(refusal) => return refusal.map(Into::into),
            },
        };
        let tcc = rmcp::handler::server::tool::ToolCallContext::new(handler, request, context);
        let response = handler.tool_router.call(tcc).await?;
        Ok(handler.explain_to_child(response).await)
    }

    /// The handshake, with the MCP roots added to the instructions — see
    /// [`ArleshMcp::instructions`].
    async fn initialize(
        &self,
        request: InitializeRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, ErrorData> {
        context.peer.set_peer_info(request.clone());
        self.initialize_result(&request).await
    }
}

/// The name of the argument every tool takes to run as a child agent.
pub(super) const SUB_TOKEN: &str = "sub_token";

/// Takes `sub_token` out of the call's arguments, before anything else reads them: the tools'
/// own parameter types do not know it. Refused `invalid_request` when it is not a string.
fn take_sub_token(
    request: &mut rmcp::model::CallToolRequestParams,
) -> Result<Option<String>, Result<rmcp::model::CallToolResult, ErrorData>> {
    let Some(value) = request
        .arguments
        .as_mut()
        .and_then(|arguments| arguments.remove(SUB_TOKEN))
    else {
        return Ok(None);
    };
    match value {
        serde_json::Value::String(token) => Ok(Some(token)),
        _ => Err(result::refused("sub_token must be a string")),
    }
}

/// The port the endpoint binds to when no setting is saved: [`PORT_ENV_VAR`] when set and
/// parseable, else [`DEFAULT_PORT`]. The running app also honours the user's saved port — see
/// [`endpoint::McpEndpoint`].
pub fn port() -> u16 {
    endpoint::env_port().unwrap_or(DEFAULT_PORT)
}

/// The handler an endpoint serves: tools over `factory`, and counting every
/// write into the `streams`' feed after the host's own `announce`.
///
/// An agent's write is a change to the board, and every device following `/events/changes` has to
/// hear of it. Public so a host that speaks the protocol itself builds the same handler the
/// router serves.
pub fn handler(
    factory: SessionFactory,
    announce: Announce,
    streams: &events::EventStreams,
) -> ArleshMcp {
    let feed = streams.feed.clone();
    let announce: Announce = Arc::new(move |origin: Option<&str>| {
        announce(origin);
        feed.bump(crate::board::WriteOrigin::Agent);
    });
    ArleshMcp::new(factory)
        .announcing(announce)
        .requiring_attachment()
}

/// Builds the axum router serving the MCP endpoint at `/mcp`.
///
/// Public so that a host other than the desktop app — the Python bindings, under the FastAPI
/// server — can serve the same endpoint over its own listener.
pub fn router(
    factory: SessionFactory,
    announce: Announce,
    streams: events::EventStreams,
) -> axum::Router {
    // `allowed_hosts` already defaults to loopback only. `allowed_origins` defaults to empty,
    // which *disables* Origin validation rather than enforcing it — so a page in the user's
    // browser could POST here. `enforce_origin_validation` rejects any request that carries an
    // Origin at all, which a browser always does and an MCP client never does.
    let config = StreamableHttpServerConfig::default().enforce_origin_validation();

    let handler = handler(factory.clone(), announce, &streams);
    let served = events::routes(factory, streams, true);

    // One handler per `rmcp` session, each with a binding of its own: a session attaches once, and
    // its subagents, which share the connection, are covered by it.
    let service = StreamableHttpService::new(
        move || Ok(handler.clone().for_session(session::Binding::default())),
        Arc::new(LocalSessionManager::default()),
        config,
    );

    served.nest_service("/mcp", service)
}
