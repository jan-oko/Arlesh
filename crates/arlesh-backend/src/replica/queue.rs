//! The writes the Replica has predicted and not yet seen settled (ADR 0017, decision 6).
//!
//! A write is run on the Replica first, so the board changes at once, and then sent to the server,
//! one at a time and in order. While any write is pending the rows the server's events carry are
//! held back; when every pending write has been answered and the events have caught up with the
//! answers, the predictions are taken back and the server's rows applied in one step ([`Syncer::settle`]).
//! A refusal does the same and then tries the writes queued behind it again, from the server's
//! board, saying how many were not made. Nothing is queued across a lost connection.
//!
//! The pure parts (what a write's arguments name, which ids a prediction made) are free functions
//! at the top; the rest is the part of the [`Syncer`] that handles them.

use arlesh_core::board::WriteOrigin;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use arlesh_core::{
    error::WireError,
    nodes::id::RowId,
    replication::{
        replica::{self, JournalRange},
        RowChange,
    },
    tasks::rules::leaf::reads_as_stored,
    undo::model::{GestureId, GestureSummary, StackedGesture},
};
use serde_json::Value;
use tokio::time::Instant;

use super::{source::SourceEvent, stuck, sync::Syncer, BoxFuture};
use crate::{
    http::{read_only_error, ReadOnlyReason},
    revision::BoardRevision,
    sqlite::SqliteBackend,
    Backend,
};

/// What the caller of a write is given when the server answers it: run once the Replica is settled.
pub type Deliver = Box<dyn FnOnce() + Send>;
/// What of an answer is material to whether two runs of a write agree: see [`material`].
pub type View = Value;
/// Runs a write on the local board; `Ok` means it applied, with what it answered. The typed answer
/// goes to the caller the first time it runs: at once for an error, and otherwise through
/// [`Ran::reply`].
pub type LocalFn =
    Arc<dyn Fn(Arc<dyn Backend>) -> BoxFuture<'static, Result<Ran, WireError>> + Send + Sync>;

/// What a write on the local board answered.
pub struct Ran {
    /// The material view, to compare with the server's answer.
    pub view: View,
    /// The whole answer as JSON: the node as the write left it, when it answers one.
    pub answer: Value,
    /// Gives the caller its typed answer.
    pub reply: Reply,
}

/// The caller's answer, held until what the press shows has been sent: it goes out when this is
/// dropped, so no way out of a prediction can leave a caller waiting.
pub struct Reply(Option<Box<dyn FnOnce() + Send>>);

impl Drop for Reply {
    fn drop(&mut self) {
        if let Some(reply) = self.0.take() {
            reply();
        }
    }
}

impl Ran {
    /// Reads both out of a write's typed answer, which `reply` hands to the caller.
    pub fn of<T: serde::Serialize + Send + 'static>(
        answer: T,
        reply: impl FnOnce(T) + Send + 'static,
    ) -> Self {
        Self {
            view: material(&answer),
            answer: serde_json::to_value(&answer).unwrap_or(Value::Null),
            reply: Reply(Some(Box::new(move || reply(answer)))),
        }
    }
}
/// Sends a write to the server; the answer is delivered to the caller when the Replica is settled,
/// and its material view says whether it agrees with the prediction.
pub type RemoteFn = Arc<
    dyn Fn(Arc<dyn Backend>) -> BoxFuture<'static, Result<(Deliver, View), WireError>>
        + Send
        + Sync,
>;
/// Tells the caller a write was refused.
pub type Fail = Box<dyn FnOnce(WireError) + Send>;

/// What a caller asks of the queue.
pub struct Op {
    /// The port method that writes, or empty for a request that is not predicted.
    pub name: &'static str,
    /// The write on the local board, or `None` for one that is not predicted (it waits its turn).
    pub local: Option<LocalFn>,
    /// The write on the server.
    pub remote: RemoteFn,
    /// Tells the caller of a refusal, when it is waiting for the server's answer.
    pub fail: Option<Fail>,
    /// The write's arguments as JSON: what it names.
    pub args: Value,
    /// When the caller asked: the press timing log's `queue_wait` runs from here.
    pub submitted: std::time::Instant,
    /// Set for an undo: what it does with its answer when it cancels an unsent write instead.
    pub undo: Option<UndoAnswer>,
    /// Set for a redo.
    pub redo: bool,
    /// Its place among the changes a stuck warning lists.
    pub entry: stuck::Entry,
}

impl Op {
    /// Whether this is only a request to the server: neither predicted nor an undo or redo. It
    /// changes nothing on the board until the server answers it, so its refusal takes nothing back
    /// and undo looks past it to the newest change (ADR 0023, decision 2).
    fn is_request(&self) -> bool {
        self.local.is_none() && self.undo.is_none() && !self.redo
    }
}

/// An undo that may be answered by cancelling the newest write, unsent.
pub struct UndoAnswer {
    /// Delivers the summary of what was cancelled, or `None` when the press is spent.
    pub answer: Box<dyn FnOnce(Option<GestureSummary>) + Send>,
}

/// What reaches the actor besides the server's events.
pub enum Command {
    /// A write, or a request to the server that waits its turn.
    Submit(Op),
    /// Stops (`true`) or starts following the server.
    Pause(bool),
    /// Answers the summary of the newest write that is still unsent, if there is one.
    UnsentTail(tokio::sync::oneshot::Sender<Option<GestureSummary>>),
    /// Answers the board as the server last confirmed it, as a snapshot body.
    Persist(tokio::sync::oneshot::Sender<Option<String>>),
    /// The server answered the write `ticket`, with the newest revision it had stamped by then.
    Answered {
        /// Which write.
        ticket: u64,
        /// The answer to deliver, or the refusal.
        outcome: Result<(Deliver, View), WireError>,
        /// The newest revision the server had stamped.
        stamp: Option<BoardRevision>,
    },
}

/// Why predictions were taken back, for the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    /// The server refused a write.
    Refused,
    /// The connection was lost.
    Unreachable,
    /// The server's answer to a write was not what the Replica showed (it skipped or refused part of it).
    Differed,
    /// The app went to the background with writes not yet sent.
    Suspended,
}

/// Writes that were not made, said once per settle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// How many writes were taken back and not made.
    pub count: usize,
    /// Of the writes taken back on a lost connection, how many had already been sent when it was
    /// lost: the server may have saved them. Not part of `count`.
    pub maybe_saved: usize,
    /// Why.
    pub reason: DropReason,
    /// The nodes of the writes that were not made, or may not have been.
    pub nodes: BTreeSet<String>,
}

/// Told when writes were dropped: the shell turns it into one toast.
pub type OnDropped = Arc<dyn Fn(Dropped) + Send + Sync>;

#[derive(PartialEq, Eq)]
enum State {
    Queued,
    InFlight,
    Answered,
    Refused,
}

struct Pending {
    ticket: u64,
    op: Op,
    seed: RowId,
    range: Option<JournalRange>,
    provisional: HashSet<String>,
    state: State,
    deliver: Option<Deliver>,
    refusal: Option<WireError>,
    refusals_at_enqueue: u64,
    /// The material view of the local answer, to compare with the server's.
    predicted: Option<View>,
    /// The nodes the write changes, which the windows mark until it is finished.
    subjects: BTreeSet<String>,
}

/// What the server said while writes were pending: held until they settle.
#[derive(Default)]
struct Buffer {
    rows: Vec<RowChange>,
    position: i64,
    revision: u64,
    last_hash: Option<String>,
    from_agent: bool,
    needs_snapshot: bool,
}

/// The queue's state.
#[derive(Default)]
pub struct Queue {
    pending: std::collections::VecDeque<Pending>,
    buffer: Buffer,
    mark: i64,
    next_ticket: u64,
    refusals: u64,
    parked: Vec<Op>,
    fence: Option<BoardRevision>,
    waiting_since: Option<Instant>,
    /// Answers that were not what the Replica showed.
    differed: usize,
    /// Undos cancelled locally, whose Redo the server cannot know of.
    cancelled: usize,
    /// The nodes of the write being made on the Replica, when they were shown before it.
    running: BTreeSet<String>,
}

impl Queue {
    /// Where the newest pending operation that is not only a request stands: what undo reaches.
    fn newest_change(&self) -> Option<usize> {
        self.pending.iter().rposition(|item| !item.op.is_request())
    }

    /// Starts the buffer again from `position`, after a snapshot.
    pub fn reset_buffer(&mut self, position: i64) {
        self.buffer = Buffer {
            position,
            ..Buffer::default()
        };
    }

    /// Where the rows heard while writes are pending stand.
    pub fn buffer_position(&self) -> i64 {
        self.buffer.position
    }

    /// Makes the next settle take a whole board.
    pub fn ask_for_snapshot(&mut self) {
        self.buffer.needs_snapshot = true;
    }

    /// Whether any write is pending: the rows the server sends are then held back.
    pub fn holding(&self) -> bool {
        !self.pending.is_empty()
    }
}

/// What an undo of a press that made nothing yet reports: the press is gone, rows touched: none.
fn cancelled_summary() -> GestureSummary {
    GestureSummary {
        gesture: GestureId("cancelled".to_owned()),
        rows: 0,
        inserted: 0,
        updated: 0,
        deleted: 0,
        tables: Vec::new(),
    }
}

/// How many writes were taken back when the Replica gave up on them.
#[derive(Debug, Default, Clone)]
pub struct Abandoned {
    /// Writes never sent.
    pub not_sent: usize,
    /// Writes that were on their way when the connection went: the server may have saved them.
    pub in_flight: usize,
    /// The nodes of both.
    pub nodes: BTreeSet<String>,
}

impl Abandoned {
    /// Every write that was given up on.
    pub fn total(&self) -> usize {
        self.not_sent + self.in_flight
    }
}

/// Every string in `value`, however deep.
pub fn strings_in(value: &Value) -> HashSet<String> {
    let mut found = HashSet::new();
    collect(value, &mut found);
    found
}

fn collect(value: &Value, found: &mut HashSet<String>) {
    match value {
        Value::String(text) => {
            found.insert(text.clone());
        }
        Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
        Value::Object(fields) => fields.values().for_each(|item| collect(item, found)),
        _ => {}
    }
}

/// The fields of an answer that say what a write came to rather than what it made: an outcome, a
/// refusal, a list of what was skipped. Collected from anywhere in the answer's JSON, in order, so
/// that two runs of a write can be compared without every answer type being compared by hand (ids
/// and clocks differ between the Replica and the server and are not material).
pub fn material(answer: &impl serde::Serialize) -> View {
    const KEYS: [&str; 5] = ["outcome", "skipped", "refused", "reason", "may_be_refused"];
    fn walk(value: &Value, found: &mut Vec<Value>) {
        match value {
            Value::Object(fields) => {
                for (key, inner) in fields {
                    if KEYS.contains(&key.as_str()) {
                        found.push(serde_json::json!({ key: inner }));
                    } else {
                        walk(inner, found);
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    if let Ok(value) = serde_json::to_value(answer) {
        walk(&value, &mut found);
    }
    Value::Array(found)
}

/// Whether the Replica's own run of a write refused it though it did not fail: an answer that says
/// `outcome: refused`. Such a write is never sent.
pub fn refused_locally(view: &View) -> bool {
    view.as_array().is_some_and(|fields| {
        fields
            .iter()
            .any(|field| field.get("outcome") == Some(&Value::String("refused".to_owned())))
    })
}

/// Whether `args` name any of `ids`: a press on a node whose id a prediction may have made
/// differently from the server.
pub fn names_any(args: &Value, ids: &HashSet<String>) -> bool {
    !ids.is_empty() && strings_in(args).iter().any(|text| ids.contains(text))
}

/// The ids a prediction made that its arguments did not name: the ones the server may have made
/// differently.
pub fn provisional_ids(inserted: Vec<String>, args: &Value) -> HashSet<String> {
    let named = strings_in(args);
    inserted
        .into_iter()
        .filter(|id| !named.contains(id))
        .collect()
}

impl Syncer {
    /// Tells the windows the unfinished nodes, when the queue holds other ones than it did. Read
    /// off the queue itself, so no way a write leaves it can leave its node marked.
    pub(super) fn publish_pending(&mut self) {
        let Some(local) = self.shared.local.borrow().clone() else {
            return;
        };
        let parked = self.queue.parked.iter().flat_map(|op| {
            // Not run yet: what it changes is what it names.
            super::subjects::subjects(op.name, &op.args, &Value::Null)
        });
        let queued = self
            .queue
            .pending
            .iter()
            .flat_map(|item| item.subjects.iter().cloned())
            .chain(self.queue.running.iter().cloned())
            .chain(parked)
            .collect();
        let publisher = local.publisher();
        let fence = publisher.fence();
        let published = publisher.head().map(|head| head.revision);
        let Some(told) = self
            .pending
            .update(queued, &fence.epoch, fence.revision, published)
        else {
            return;
        };
        *self
            .shared
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = told.clone();
        (self.on_pending)(&told);
    }

    /// Handles one command.
    pub(super) async fn on_command(&mut self, command: Command) -> Result<(), WireError> {
        let _busy = self.shared.watch.busy();
        let handled = self.handle(command).await;
        self.publish_pending();
        handled
    }

    async fn handle(&mut self, command: Command) -> Result<(), WireError> {
        match command {
            Command::Submit(op) => {
                self.submit(op).await;
                Ok(())
            }
            Command::Pause(paused) => {
                self.paused = paused;
                if paused {
                    let count = self
                        .abandon_pending(&read_only_error(ReadOnlyReason::ServerUnreachable))
                        .await;
                    if count.total() > 0 {
                        (self.on_dropped)(Dropped {
                            count: count.not_sent,
                            maybe_saved: count.in_flight,
                            reason: DropReason::Suspended,
                            nodes: count.nodes,
                        });
                    }
                }
                Ok(())
            }
            Command::UnsentTail(reply) => {
                let _ = reply.send(self.unsent_tail().await);
                Ok(())
            }
            Command::Persist(reply) => {
                self.abandon_pending(&read_only_error(ReadOnlyReason::ServerUnreachable))
                    .await;
                let _ = reply.send(self.confirmed_body().await);
                Ok(())
            }
            Command::Answered {
                ticket,
                outcome,
                stamp,
            } => self.answered(ticket, outcome, stamp).await,
        }
    }

    /// Why a write cannot be made now, if it cannot.
    fn refusal(&self) -> Option<WireError> {
        if self.live {
            return None;
        }
        Some(read_only_error(self.down_reason))
    }

    async fn submit(&mut self, mut op: Op) {
        if let Some(error) = self.refusal() {
            if let Some(fail) = op.fail.take() {
                fail(error);
            }
            return;
        }
        if op.undo.is_some() && !op.redo && self.cancel_unsent(&mut op).await {
            return;
        }
        if op.redo && self.queue.cancelled > 0 {
            // The write that was cancelled never reached the server, which cannot redo it.
            self.queue.cancelled -= 1;
            if let Some(undo) = op.undo.take() {
                (undo.answer)(None);
            }
            return;
        }
        if op.local.is_some() {
            self.queue.cancelled = 0;
        } else if !self.queue.holding() {
            self.start_hold().await;
        }
        let provisional: HashSet<String> = self
            .queue
            .pending
            .iter()
            .flat_map(|item| item.provisional.iter().cloned())
            .collect();
        if names_any(&op.args, &provisional) {
            self.queue.parked.push(op);
            return;
        }
        match op.local.clone() {
            Some(local) => self.predict(op, local).await,
            None => self.enqueue(
                op,
                arlesh_core::nodes::new_id::new_row_id(),
                None,
                HashSet::new(),
                None,
                BTreeSet::new(),
            ),
        }
        self.send_next();
    }

    /// A buffer for the rows the server says while writes are pending, starting where the Replica
    /// stands now, at the revision it has applied.
    fn fresh_buffer(&self) -> Buffer {
        let applied = self.shared.applied.borrow();
        Buffer {
            position: self.position,
            revision: if applied.epoch == self.epoch {
                applied.revision
            } else {
                0
            },
            ..Buffer::default()
        }
    }

    /// Begins a hold for a request that is not predicted: the rows heard from now on wait for it.
    async fn start_hold(&mut self) {
        if let Ok(mark) = replica::journal_mark(&self.factory).await {
            self.queue.mark = mark;
            self.queue.buffer = self.fresh_buffer();
        }
    }

    /// Applies the rows held back once no write is pending any more.
    async fn apply_held(&mut self) {
        let buffer = std::mem::take(&mut self.queue.buffer);
        let mark = self.queue.mark;
        if matches!(self.apply_settled(mark, buffer).await, Ok(true)) {
            self.announce();
        }
        self.queue.buffer = self.fresh_buffer();
    }

    /// Runs the write on the local board, and queues it for the server when it applied.
    async fn predict(&mut self, mut op: Op, local: LocalFn) {
        let Some(backend) = self.shared.local.borrow().clone() else {
            if let Some(fail) = op.fail.take() {
                fail(read_only_error(ReadOnlyReason::Syncing));
            }
            return;
        };
        // The write is made and painted in several steps: the board is not read between them.
        let _held = backend.publisher().hold_copies();
        let Ok(after) = replica::journal_mark(&self.factory).await else {
            return;
        };
        if !self.queue.holding() {
            self.queue.mark = after;
            self.queue.buffer = self.fresh_buffer();
        }
        let queue_wait = op.submitted.elapsed();
        op.entry.writing();
        let seed = arlesh_core::nodes::new_id::new_row_id();
        let ahead = self.show_ahead(&backend, &op, seed);
        let shown_after = ahead.as_ref().map(|_| op.submitted.elapsed());
        let written = std::time::Instant::now();
        let outcome = super::seeded(seed, local(Arc::clone(&backend) as Arc<dyn Backend>)).await;
        let write = written.elapsed();
        self.queue.running.clear();
        let Ok(through) = replica::journal_mark(&self.factory).await else {
            return;
        };
        let range = (through > after).then_some(JournalRange { after, through });
        let ran = match outcome {
            Ok(ran) if !refused_locally(&ran.view) => ran,
            _ => {
                // A local refusal, as an error or as an answer that says so: nothing is sent, and
                // whatever it half-wrote is taken back.
                if let Some(range) = range {
                    let _ = replica::cancel(&self.factory, range).await;
                }
                if let Some(mut shown) = ahead {
                    shown.withdrawn = true;
                    (self.on_item)(&shown);
                }
                if !self.queue.holding() {
                    self.apply_held().await;
                }
                return;
            }
        };
        let inserted = match range {
            Some(range) => replica::inserted_ids(&self.factory, range)
                .await
                .unwrap_or_default(),
            None => Vec::new(),
        };
        let provisional = provisional_ids(inserted, &op.args);
        let item = match range {
            Some(range) => self.paint(&backend, range, &op.args, &ran.answer).await,
            None => false,
        };
        let asked = shown_after.or_else(|| item.then(|| op.submitted.elapsed()));
        super::press::announce(&self.shared, &backend, queue_wait, write, asked);
        // Answered once the window has the item and the write is counted, so a caller that asks for
        // the fence next is told this write's.
        drop(ran.reply);
        let subjects = super::subjects::subjects(op.name, &op.args, &ran.answer);
        self.enqueue(op, seed, range, provisional, Some(ran.view), subjects);
    }

    /// Tells the window the node the write just made to `range` touched, ahead of the board. `false`
    /// when there is nothing that can be shown without deriving it.
    async fn paint(
        &mut self,
        backend: &SqliteBackend,
        range: JournalRange,
        args: &Value,
        answer: &Value,
    ) -> bool {
        let Ok(written) = replica::written_columns(&self.factory, range).await else {
            return false;
        };
        let named = strings_in(args);
        let statuses = if written.contains("status") {
            self.statuses(backend, answer, &named).await
        } else {
            HashMap::new()
        };
        let items = super::paint::painted(answer, &named, &written, &statuses);
        if items.is_empty() {
            return false;
        }
        let fence = backend.publisher().fence();
        (self.on_item)(&super::paint::ItemPaint {
            epoch: fence.epoch.to_string(),
            // The revision the write is about to be counted at.
            revision: fence.revision + 1,
            items,
            added: serde_json::Map::new(),
            withdrawn: false,
        });
        true
    }

    /// Shows what can be told of `op` before it is written under `seed` (where a cut's nodes go,
    /// [`super::paint::moved`]; what a copy's paste makes, [`super::paint::copied()`]), its nodes
    /// marked unfinished, and answers what was shown.
    fn show_ahead(
        &mut self,
        backend: &SqliteBackend,
        op: &Op,
        seed: RowId,
    ) -> Option<super::paint::ItemPaint> {
        if op.name != "run_gesture" {
            return None;
        }
        let items = super::paint::moved(&op.args);
        let copies = backend
            .publisher()
            .latest()
            .and_then(|publication| super::paint::copied(&op.args, seed, &publication.load))
            .unwrap_or_default();
        if items.is_empty() && copies.added.is_empty() {
            return None;
        }
        let fence = backend.publisher().fence();
        let shown = super::paint::ItemPaint {
            epoch: fence.epoch.to_string(),
            // The revision the write will be counted at.
            revision: fence.revision + 1,
            items,
            added: copies.added,
            withdrawn: false,
        };
        self.queue.running = super::subjects::subjects(op.name, &op.args, &Value::Null);
        self.queue.running.extend(copies.roots);
        (self.on_item)(&shown);
        self.publish_pending();
        Some(shown)
    }

    /// What the board will serve as the status of each Task `named` names in `answer`, for those
    /// it can be told for without deriving the board: a stored Task is read as a press reads it, and
    /// a Habit occurrence shows its own when the board last published nothing beneath it.
    async fn statuses(
        &mut self,
        backend: &SqliteBackend,
        answer: &Value,
        named: &HashSet<String>,
    ) -> HashMap<String, Value> {
        let published = backend.publisher().latest();
        // The clock the board is published by.
        let now = chrono::Local::now().naive_local();
        let mut found = HashMap::new();
        for (text, task) in super::paint::tasks_in(answer, named) {
            let status = if task.id.stored().is_some() {
                replica::served_status(&self.factory, &task.id, now)
                    .await
                    .unwrap_or_default()
            } else {
                published.as_ref().and_then(|publication| {
                    let load = &publication.load;
                    let parents = (load.tasks.iter().map(|node| &node.parent_id))
                        .chain(load.goals.iter().map(|node| &node.parent_id))
                        .chain(load.commitments.iter().map(|node| &node.parent_id))
                        .chain(load.expectations.iter().map(|node| &node.parent_id));
                    let has_beneath = parents.into_iter().any(|parent| parent == &task.id);
                    reads_as_stored(&task, has_beneath).then_some(task.status)
                })
            };
            if let Some(status) = status.and_then(|status| serde_json::to_value(status).ok()) {
                found.insert(text, status);
            }
        }
        found
    }

    fn enqueue(
        &mut self,
        op: Op,
        seed: RowId,
        range: Option<JournalRange>,
        provisional: HashSet<String>,
        predicted: Option<View>,
        subjects: BTreeSet<String>,
    ) {
        let ticket = self.queue.next_ticket;
        self.queue.next_ticket += 1;
        self.queue.pending.push_back(Pending {
            ticket,
            op,
            seed,
            range,
            provisional,
            state: State::Queued,
            deliver: None,
            refusal: None,
            refusals_at_enqueue: self.queue.refusals,
            predicted,
            subjects,
        });
    }

    /// Sends the first queued write, when none is on its way and none has been refused.
    pub(super) fn send_next(&mut self) {
        if self
            .queue
            .pending
            .iter()
            .any(|item| matches!(item.state, State::InFlight | State::Refused))
        {
            return;
        }
        let refusals = self.queue.refusals;
        let Some(item) = self
            .queue
            .pending
            .iter_mut()
            .find(|item| item.state == State::Queued)
        else {
            return;
        };
        if item.op.undo.is_some() && item.refusals_at_enqueue != refusals {
            // The write this undo was waiting for was refused: the press is spent.
            let ticket = item.ticket;
            if let Some(undo) = item.op.undo.take() {
                (undo.answer)(None);
            }
            self.queue.pending.retain(|item| item.ticket != ticket);
            self.send_next();
            return;
        }
        item.state = State::InFlight;
        let (ticket, seed, send) = (item.ticket, item.seed, Arc::clone(&item.op.remote));
        let watched = item.op.entry.handle();
        if let Some(watched) = &watched {
            watched.sending();
        }
        let remote = Arc::clone(&self.remote);
        let commands = self.commands_tx.clone();
        tokio::spawn(async move {
            let outcome = super::seeded(seed, send(Arc::clone(&remote))).await;
            // Noted here and not by the queue's task, which may be too stuck to read the answer.
            if let Some(watched) = watched {
                watched.answered(match &outcome {
                    Ok(_) => stuck::Outcome::Saved,
                    Err(error) if is_unreachable(error) => stuck::Outcome::Unknown,
                    Err(_) => stuck::Outcome::Refused,
                });
            }
            let stamp = remote.board_fence().await;
            let _ = commands.send(Command::Answered {
                ticket,
                outcome,
                stamp,
            });
        });
    }

    async fn answered(
        &mut self,
        ticket: u64,
        outcome: Result<(Deliver, View), WireError>,
        stamp: Option<BoardRevision>,
    ) -> Result<(), WireError> {
        if let Some(stamp) = stamp {
            self.note_fence(stamp);
        }
        let Some(item) = self
            .queue
            .pending
            .iter_mut()
            .find(|item| item.ticket == ticket)
        else {
            return Ok(());
        };
        match outcome {
            Ok((deliver, view)) => {
                item.state = State::Answered;
                item.deliver = Some(deliver);
                if item.predicted.as_ref().is_some_and(|shown| *shown != view) {
                    self.queue.differed += 1;
                }
            }
            Err(error) if is_unreachable(&error) => {
                return self.lose_connection(error).await;
            }
            Err(error) => {
                item.state = State::Refused;
                item.refusal = Some(error);
                if !item.op.is_request() {
                    self.queue.refusals += 1;
                }
            }
        }
        // The wait for the events to catch up runs from the newest answer, not the first of a burst.
        self.queue.waiting_since = Some(Instant::now());
        self.send_next();
        self.try_settle().await
    }

    fn note_fence(&mut self, stamp: BoardRevision) {
        if stamp.epoch != self.epoch {
            self.queue.buffer.needs_snapshot = true;
        }
        let newer = match &self.queue.fence {
            Some(held) if held.epoch == stamp.epoch => held.revision < stamp.revision,
            _ => true,
        };
        if newer {
            self.queue.fence = Some(stamp);
        }
    }

    /// Takes in an event while writes are pending: its rows wait for the settle.
    pub(super) fn hold_event(&mut self, event: SourceEvent) {
        use arlesh_core::replication::rules::apply::{decide, Decision};
        let buffer = &mut self.queue.buffer;
        if event.epoch != self.epoch {
            buffer.needs_snapshot = true;
            return;
        }
        let Some(delta) = event.source else {
            buffer.needs_snapshot = true;
            return;
        };
        match decide(buffer.position, delta.base, delta.upto) {
            Decision::Gap => buffer.needs_snapshot = true,
            Decision::Held => {}
            Decision::Apply { skip_through } => {
                buffer
                    .rows
                    .extend(delta.rows.into_iter().filter(|row| row.seq > skip_through));
                buffer.position = delta.upto;
                buffer.last_hash = Some(delta.hash);
            }
        }
        buffer.revision = buffer.revision.max(event.revision);
        buffer.from_agent |= event.origin.as_deref() != Some("user");
    }

    /// Settles when every write is answered and the events have reached the answers.
    pub(super) async fn try_settle(&mut self) -> Result<(), WireError> {
        if !self.queue.holding() {
            return Ok(());
        }
        let busy = self
            .queue
            .pending
            .iter()
            .any(|item| matches!(item.state, State::InFlight));
        let refused = self
            .queue
            .pending
            .iter()
            .any(|item| item.state == State::Refused);
        let unfinished = self
            .queue
            .pending
            .iter()
            .any(|item| item.state == State::Queued);
        if busy || (unfinished && !refused) {
            return Ok(());
        }
        let caught_up = self.queue.fence.as_ref().is_none_or(|fence| {
            fence.epoch == self.epoch && self.queue.buffer.revision >= fence.revision
        });
        let waited = self
            .queue
            .waiting_since
            .is_some_and(|since| since.elapsed() >= self.timings.settle_wait);
        if !caught_up && !self.queue.buffer.needs_snapshot && !waited {
            return Ok(());
        }
        if !caught_up {
            self.queue.buffer.needs_snapshot = true;
        }
        let settled = self.settle().await;
        self.publish_pending();
        settled
    }

    /// Called every tick: a settle that has waited too long fetches a whole board.
    pub(super) async fn settle_on_tick(&mut self) -> Result<(), WireError> {
        self.try_settle().await
    }

    /// Takes every prediction back and applies what the server said, in one step; delivers each
    /// answer; and tries again, from the server's board, the writes queued behind a refusal.
    async fn settle(&mut self) -> Result<(), WireError> {
        let buffer = std::mem::take(&mut self.queue.buffer);
        let mark = self.queue.mark;
        let held = self.hold_board();
        let applied = self.apply_settled(mark, buffer).await;
        let changed = *applied.as_ref().unwrap_or(&true);
        if let Err(error) = applied.map(|_| ()) {
            // The predictions are still on the board and nothing says what the server holds: take
            // them back and leave the queue empty, so nothing unsent can be sent after a reconnect.
            self.live = false;
            self.down_reason = ReadOnlyReason::ServerUnreachable;
            self.give_up_pending(&error).await;
            return Err(error);
        }
        self.unchecked = true;
        self.ahead_since = None;
        self.queue.fence = None;
        self.queue.waiting_since = None;
        let items: Vec<Pending> = self.queue.pending.drain(..).collect();
        let mut refused = 0usize;
        let mut lost = BTreeSet::new();
        let mut queued = Vec::new();
        for mut item in items {
            match item.state {
                State::Answered => {
                    if let Some(deliver) = item.deliver.take() {
                        deliver();
                    }
                }
                State::Refused => {
                    // A refused request took nothing back: only its caller is told.
                    if !item.op.is_request() {
                        refused += 1;
                        lost.extend(item.subjects.iter().cloned());
                    }
                    if let (Some(fail), Some(error)) = (item.op.fail.take(), item.refusal.take()) {
                        fail(error);
                    }
                }
                State::Queued | State::InFlight => queued.push(item),
            }
        }
        self.queue.mark = replica::journal_mark(&self.factory).await.unwrap_or(0);
        self.queue.buffer = self.fresh_buffer();
        let mut dropped = refused;
        let replayed = !queued.is_empty();
        for item in queued {
            let subjects = item.subjects.clone();
            if !self.replay(item).await {
                dropped += 1;
                lost.extend(subjects);
            }
        }
        // Rows that are as the prediction left them are a board already derived, or about to be.
        if changed || replayed || dropped > 0 {
            self.announce();
        }
        drop(held);
        if dropped > 0 {
            (self.on_dropped)(Dropped {
                count: dropped,
                maybe_saved: 0,
                reason: DropReason::Refused,
                nodes: lost,
            });
        }
        let differed = std::mem::take(&mut self.queue.differed);
        if differed > 0 {
            (self.on_dropped)(Dropped {
                count: differed,
                maybe_saved: 0,
                reason: DropReason::Differed,
                nodes: BTreeSet::new(),
            });
        }
        self.send_next();
        for op in std::mem::take(&mut self.queue.parked) {
            self.submit(op).await;
        }
        Ok(())
    }

    /// Runs a queued write on the settled board again, with its own seed. `false` when it no
    /// longer applies there.
    async fn replay(&mut self, mut item: Pending) -> bool {
        let Some(local) = item.op.local.clone() else {
            item.state = State::Queued;
            self.queue.pending.push_back(item);
            return true;
        };
        let Some(backend) = self.shared.local.borrow().clone() else {
            return false;
        };
        let after = replica::journal_mark(&self.factory).await.unwrap_or(0);
        item.op.entry.writing();
        let outcome = super::seeded(item.seed, local(backend as Arc<dyn Backend>)).await;
        let through = replica::journal_mark(&self.factory).await.unwrap_or(after);
        let range = (through > after).then_some(JournalRange { after, through });
        if outcome.is_err() {
            if let Some(range) = range {
                let _ = replica::cancel(&self.factory, range).await;
            }
            return false;
        }
        item.range = range;
        item.provisional = match range {
            Some(range) => provisional_ids(
                replica::inserted_ids(&self.factory, range)
                    .await
                    .unwrap_or_default(),
                &item.op.args,
            ),
            None => HashSet::new(),
        };
        item.state = State::Queued;
        self.queue.pending.push_back(item);
        true
    }

    /// Replaces the predictions with the buffered rows, or with a snapshot when the buffer cannot
    /// be applied. `false` when every row ends as the prediction had it.
    async fn apply_settled(&mut self, mark: i64, buffer: Buffer) -> Result<bool, WireError> {
        if buffer.needs_snapshot {
            let snapshot = self.fetch_snapshot().await?;
            replica::settle_with_snapshot(&self.factory, mark, &snapshot.snapshot)
                .await
                .map_err(|error| WireError::internal(error.to_string()))?;
            self.reseed(&snapshot);
            self.unconfirmed = false;
            self.agent_origin = true;
            self.source.confirmed_current();
            return Ok(true);
        }
        let changed = replica::settle_compared(&self.factory, mark, &buffer.rows)
            .await
            .map_err(|error| WireError::internal(error.to_string()))?;
        let after = self.tracker.advance(buffer.rows);
        self.position = buffer.position.max(self.position);
        self.note_revision(&self.epoch.clone(), buffer.revision);
        if buffer.last_hash.is_some_and(|hash| hash != after.hash) {
            tracing::error!("the settled rows do not hash as the server said; fetching a snapshot");
            self.needs_snapshot = true;
        } else {
            self.source.confirmed_current();
        }
        self.agent_origin = buffer.from_agent;
        self.unconfirmed = false;
        Ok(changed)
    }

    /// The connection is gone: every prediction is taken back, nothing unsent is kept, and the
    /// board is read-only until the next snapshot says what the server holds.
    pub(super) async fn lose_connection(&mut self, error: WireError) -> Result<(), WireError> {
        self.give_up_pending(&error).await;
        self.source.reachable(false);
        Err(error)
    }

    /// Takes everything pending back after the connection (or the session) ended on `error`, and
    /// says once how many writes were not sent and how many may have been saved.
    pub(super) async fn give_up_pending(&mut self, error: &WireError) {
        self.live = false;
        if self.fetched_once {
            self.down_reason = ReadOnlyReason::ServerUnreachable;
        }
        let count = self.abandon_pending(error).await;
        if count.total() > 0 {
            (self.on_dropped)(Dropped {
                count: count.not_sent,
                maybe_saved: count.in_flight,
                reason: DropReason::Unreachable,
                nodes: count.nodes,
            });
        }
        self.publish_pending();
    }

    /// Takes every pending write back, applying the rows already heard, and tells each caller still
    /// waiting that it was refused with `error`. When the rows cannot be put right the Replica is
    /// marked unconfirmed, so the cache never keeps a prediction as the board.
    pub(super) async fn abandon_pending(&mut self, error: &WireError) -> Abandoned {
        let mut count = Abandoned::default();
        if !self.queue.holding() && self.queue.parked.is_empty() {
            return count;
        }
        let buffer = std::mem::take(&mut self.queue.buffer);
        let mark = self.queue.mark;
        let rows = if buffer.needs_snapshot {
            Vec::new()
        } else {
            buffer.rows
        };
        if self.queue.holding() {
            if let Err(failure) = replica::settle(&self.factory, mark, &rows).await {
                tracing::error!(error = %failure, "predictions could not be taken back");
                self.unconfirmed = true;
            }
        }
        // The rows applied were not run through the tracker: the next look at them is a snapshot.
        self.needs_snapshot = true;
        self.unchecked = true;
        let items: Vec<Pending> = self.queue.pending.drain(..).collect();
        for mut item in items {
            match item.state {
                State::Queued => count.not_sent += 1,
                State::InFlight => count.in_flight += 1,
                State::Answered | State::Refused => {}
            }
            if matches!(item.state, State::Queued | State::InFlight) {
                count.nodes.extend(item.subjects.iter().cloned());
            }
            if let Some(fail) = item.op.fail.take() {
                fail(error.clone());
            }
            if let Some(undo) = item.op.undo.take() {
                (undo.answer)(None);
            }
        }
        for mut op in std::mem::take(&mut self.queue.parked) {
            count.not_sent += 1;
            if let Some(fail) = op.fail.take() {
                fail(error.clone());
            }
        }
        self.queue.fence = None;
        self.queue.waiting_since = None;
        self.queue.differed = 0;
        if let Some(local) = self.shared.local.borrow().clone() {
            local.record_write(WriteOrigin::User);
        }
        count
    }

    /// The press on undo while the newest write is still unsent: cancels it on the Replica and
    /// sends nothing. `false` when it has to go to the server instead.
    async fn cancel_unsent(&mut self, op: &mut Op) -> bool {
        // The newest press is the newest change queued, whatever requests follow it: a press parked behind the provisional guard may be newer
        // than anything queued, and it has predicted nothing, so cancelling it needs no rollback.
        let newest_parked = self
            .queue
            .parked
            .iter()
            .enumerate()
            .filter(|(_, parked)| parked.local.is_some())
            .max_by_key(|(_, parked)| parked.submitted)
            .map(|(index, parked)| (index, parked.submitted));
        let tail = self.queue.newest_change();
        let newest_queued = tail.map(|index| self.queue.pending[index].op.submitted);
        if let Some((index, submitted)) = newest_parked {
            if newest_queued.is_none_or(|queued| submitted > queued) {
                let mut parked = self.queue.parked.remove(index);
                if let Some(fail) = parked.fail.take() {
                    fail(WireError::invalid_request(
                        "the action was undone before it was made",
                    ));
                }
                self.queue.cancelled += 1;
                if let Some(undo) = op.undo.take() {
                    (undo.answer)(Some(cancelled_summary()));
                }
                return true;
            }
        }
        let Some((index, tail)) =
            tail.and_then(|index| Some((index, self.queue.pending.get(index)?)))
        else {
            return false;
        };
        let (State::Queued, Some(range)) = (&tail.state, tail.range) else {
            return false;
        };
        let Ok(entries) = replica::cancel(&self.factory, range).await else {
            return false;
        };
        self.queue.pending.remove(index);
        self.queue.cancelled += 1;
        self.unchecked = true;
        let summary = StackedGesture::new(GestureId("cancelled".to_owned()), entries)
            .map(|gesture| gesture.summary());
        if let Some(undo) = op.undo.take() {
            (undo.answer)(summary);
        }
        if let Some(local) = self.shared.local.borrow().clone() {
            local.record_write(WriteOrigin::User);
        }
        if !self.queue.holding() {
            // Nothing is pending any more: the rows held back apply now.
            self.apply_held().await;
        }
        true
    }

    /// The summary of the newest write that is still unsent, for the undo status.
    pub(super) async fn unsent_tail(&mut self) -> Option<GestureSummary> {
        let tail = self.queue.pending.get(self.queue.newest_change()?)?;
        let (State::Queued, Some(range)) = (&tail.state, tail.range) else {
            return None;
        };
        let mut db = self.factory.connect().await.ok()?;
        let entries = db
            .undo()
            .entries_between(range.after, range.through)
            .await
            .ok()?;
        StackedGesture::new(GestureId("unsent".to_owned()), entries)
            .map(|gesture| gesture.summary())
    }
}

fn is_unreachable(error: &WireError) -> bool {
    error.details().and_then(|details| details.get("reason"))
        == Some(&serde_json::json!(ReadOnlyReason::ServerUnreachable))
}

#[cfg(test)]
mod tests;
