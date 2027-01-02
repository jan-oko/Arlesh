# Undo

*One area of the [Arlesh design specification](../../SPEC.md).*

Ctrl+Z reverses a **Gesture** — one thing the user did — and Ctrl+Shift+Z reapplies it. There is
**one stack for the whole app**, not one per view or window: there is one board and one history of
changes to it, and a per-view stack could undo past another view's newer edit. Both stacks are
**session-scoped** and empty on launch.

That answer was already the right one when a second window arrived, and it is why a
[board-changed](window-tray.md) event needs to do nothing to the stacks at all. The stacks live in
backend memory, one pair for the whole application, so an edit made in one window is on the same
stack a Ctrl+Z in another window pops — which is exactly what the paragraph above asks for. Ctrl+Z
anywhere reverses the most recent thing the user did anywhere; a new Gesture in one window clears
the Redo Stack another was about to use, for the same reason it clears it within one window. The
board-changed event carries the board's changed nodes and nothing more, and a window applying it
neither pushes nor pops anything.

One consequence is worth saying out loud. The **name** a Gesture was opened with is held
frontend-side, keyed by Gesture id, because only the frontend knows the user called it "paste 5
nodes" — so it is held in the window that opened it. Undoing that Gesture from *another* window
finds no name and falls back to the row counts: "Undid: update 1 item" rather than "Undid: paste 5
nodes". The step reversed is the right one and the toast still says something true; it says less.
Moving the names into the backend would mean giving a Gesture id a sentence the database has
nowhere to put, which is the trade this design already declined.

## The journal

The record undo works from is a **row-level journal written by SQL triggers**, not by the commands.
Three triggers per journaled table — insert, update, delete — write a `undo_journal` row carrying
the changed row's **before image**, its **after image**, or both, as JSON. Rows are journaled, so
undo speaks in rows: it restores what a row was, not what the user meant by changing it. That is
why the toast names the gesture ("Undid: delete 4 items") rather than describing column changes.

The alternative — an inverse per command — was rejected because there are 83 mutating commands and
an inverse is an obligation met 83 times and again by every command written afterwards, while a
trigger cannot be forgotten by a command that does not know it exists. ADR 0006 weighs that against
whole-database snapshots and `sqlite3session` changesets, and says why neither is available here.

**Not every table is journaled.** Derived and materialised rows are excluded, or undo would fight
the code that regenerates them. The exclusion list is part of the design rather than an
optimisation, and today it is the journal's own two tables, the server's device tokens and pairing
PINs, and the operational state of the agents — their PINs and failed PINs, the accounts' usage
reports and the connect token (`undo::EXCLUDED_TABLES`). The [saved tabs](tabs.md#saved-tabs) are on it
too, for another reason: they are the user's, but not the board's, so `Ctrl+Z` leaves them alone and the
toast after an update or a removal offers its own **Undo**. (Scopes are not rows at all;
see [*Scopes are derived*](time-scopes.md).) Everything else on the board is journaled, including the link and dependency tables that a
foreign-key cascade removes without any command naming them.

A table added later is **not journaled until its triggers are written**, and that is the one
obligation this design does not remove. It is guarded by a test that enumerates the schema from
`sqlite_master`, fails when a table that is not on the exclusion list has no triggers, and fails
again when a *column* of a journaled table is missing from its triggers —
`scripts/generate-undo-triggers.sh` writes the replacements.

## Gestures

A Gesture is not a command: pasting five nodes issues five commands and is one Ctrl+Z. The boundary
is therefore **opened by the caller**, through the `open_gesture` and `close_gesture` commands, and
the frontend is the layer that knows which commands belong together. Opens **nest and join** — a
nested open joins the gesture already running rather than starting a second, the same rule ADR 0004
gives transactions — so the intended shape is a gesture around every invoked command plus an
explicit outer gesture around the runs that belong together.

This is the weak seam in the design, and it fails in one direction only:

- a multi-command gesture that forgets its outer open **degrades to per-command undo**;
- a write made with no gesture open at all is journaled **ungrouped** and is never offered as an
  undo step.

Nothing here can make Ctrl+Z reverse something the user did not ask about; the cost of forgetting
is a change that undo declines to touch. The seam narrows on its own as command logic moves into
Rust, after which most gestures are one backend call and the protocol is vestigial.

On the frontend, that shape is one module: `src/api/gesture.ts` is the only file that imports
Tauri's `invoke`, and everything in `src/api/` goes through its wrapper, which opens a Gesture
around **every** command. A lone command is therefore its own undo step without anyone remembering
to ask for it — the same argument the trigger journal makes against per-command obligations — and
a lint rule refuses a direct import so a new api file cannot quietly fall outside the stack. Runs
that belong together are wrapped once more, by `withGesture(name, run)`, which opens the outer
Gesture the per-command opens then join: a paste, a multi-select delete, an insert-parent (a create
and a move), and a drag reparent that clamps scoped descendants before moving. Both wrappers close
their Gesture in a `finally`, because a command that throws having already written something must
still be a step the user can reverse.

`withGesture`'s `name` is the human name of the Gesture, and it is set when the Gesture opens
because only the frontend knows the user called it "paste 5 nodes". The backend has nowhere to put
it — a Gesture id is minted by the database and the summary it returns carries counts and table
names, not a sentence — so the names are held frontend-side, keyed by Gesture id, and read back
when an undo returns that id.

### An editor's Save

An editor's Save is **one Gesture, and all or nothing**. A Task save issues an update, a set of
block reasons, one call per tag added or removed, one per dependency added or removed, and the
staged clear of the `bd` link — so it used to be several undo steps, and *how many* depended on
which fields the user happened to have touched. It is one press now, under a name of its own:
**edit a task**, **edit a goal**, **edit a commitment**, **edit a project**. The Gesture is opened
by the editor rather than by the save handler behind it, because the staged `bd` clear is the
editor's own call and belongs inside the same boundary; the clamp-or-cancel prompt a narrowed
Time Scope raises stays outside it, having written nothing yet and being a wait of indefinite
length.

All-or-nothing is the part the protocol did not already have. `withGesture` closes in a `finally`,
which **commits**: a paste that got five nodes in and was refused the sixth has done five things
the user can see, and one Ctrl+Z over them is the right answer. A form is not like that. Its fields
are one thing the user filled in, so a save that writes the title and the tags and is then refused
a dependency leaves a state nobody asked for, and "one undo step containing a half-save" answers
the wrong question. So a save that throws **aborts**: `abort_gesture` closes the Gesture and
replays its entries in reverse through the same engine Ctrl+Z uses — one transaction, foreign keys
deferred, applied whole or not at all — and then drops those entries from the journal. The
reversal is written with journalling suppressed, so entries left behind would have the journal
asserting changes the board no longer carries, with nothing after them to say they were taken back.

An aborted Gesture reaches **neither stack**. It is not an undo step, because there is nothing left
to undo; and it does not clear the Redo Stack, because the board never moved on, so a redo the user
still had is still theirs. The one exception is a reversal that itself fails: the writes stand, and
the Gesture is then put on the Undo Stack after all — a change the user can still take back by hand
is better than one stranded outside both stacks — and the error says so.

A **nested** abort takes nothing back, because the outermost open owns the boundary and a caller
inside someone else's Gesture cannot declare the whole of it failed. Nothing reaches an editor save
from inside another Gesture, so that is the shape written down rather than a case with behaviour of
its own. The refusal itself is reported the way [the Mindmap's refusal policy](mindmap-view.md)
requires: the editor stays open and names the backend's own reason on its save error line, beside
the fields that would answer it. And a save that changed nothing writes nothing, so it closes a
Gesture with no user entries and — as for every such Gesture — no press is ever spent on it.

## What the user sees

**Every press says something.** A Gesture that comes back raises the app's existing anchored
notice, naming what was reversed: **"Undid: paste 5 nodes"** from the name the Gesture was opened
with, or **"Undid: update 1 item"** from the row counts when nobody named it. A redo says
**"Redid: …"** of the same phrase — the toast names the Gesture, not the direction of travel. The
board then settles the way every other mutation ends: its changed nodes arrive as an event
([Client Mode](client-mode.md#live-sync), *Live sync*).

The other two outcomes also speak, and the three must not look alike:

| outcome | undo | redo | board changes |
|---|---|---|---|
| applied | `Undid: paste 5 nodes` | `Redid: paste 5 nodes` | yes |
| empty stack | `Nothing to undo` | `Nothing to redo` | no |
| refused apply | `Couldn't undo: …` | `Couldn't redo: …` | no |

An **empty stack** is not a failure: nothing was wrong, there was simply nothing there, and the
message is a statement of fact about the board. A **refused apply** is a failure — the whole replay
runs in one transaction, so the board is untouched and the Gesture is **still on the stack**, and
the same press will work once whatever blocked it is gone. The anchored notice has one class and
one tone, with no severity channel of its own, so the wording is the only thing holding those two
apart: the refusal names a reason after a colon and says something could not be done, while the
empty stack states a fact and carries no reason because there is none.

Only a Gesture that was actually applied redraws anything. `undo_status` exists to label and
disable a control and is never consulted before a keystroke; the backend handles an empty stack
itself, so asking first would buy nothing but a round trip and a window for the answer to go stale.

> An earlier draft of this design had the empty stack produce nothing at all, on the reasoning that
> Ctrl+Z with nothing to undo is not a mistake and should not flash like one. That was revised in
> review: a press that produces no response at all is indistinguishable from a dead key or a
> shortcut that never registered, which is a worse failure than the one the silence avoided. The
> distinction the silence was protecting is now carried by the wording instead.

Both bindings are declared in the shared hotkey registry for **both views**, so the cheat-sheet
lists them without being told twice, and they are suppressed exactly as every other view binding
is — inside a text field, where Ctrl+Z means the field undo the browser already gives, and behind
any modal or inline editor, through the same input-capture registry. `Ctrl+Y` is a hidden alias of
the redo binding: dispatchable, but not a second cheat-sheet row.

## Agents and Claims

Claim management is undoable (the user, hand-testing #196, 2026-11-08). The `agents` and
`agent_accounts` tables are **journaled** (migration 0102), so every change the user makes in
Settings → Agents — pausing, resuming or releasing a Claim, locking or unlocking an agent or an
account, removing an agent — goes through the ordinary command door, is one Gesture on the user's
stack, and Ctrl+Z / Ctrl+Shift+Z reverse and reapply it. The Settings modal holds the keyboard, so
it carries its own undo binding (the same Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y) that is active while
it is open and defers to the browser's own undo inside an input, a textarea or an editable field.
After an undo or redo the Agents section reads again.

*Why rows rather than a command.* The journal is trigger-written row images, so putting the two
tables in it costs two sets of triggers and no new mechanism; a per-command inverse is the
obligation ADR 0006 turned down. A removed agent comes back with its row, and its token digest
sits in the session-scoped journal only (it is truncated at launch), never in a new place.

*What stays out.* PINs, failed PINs, usage reports and the connect token are operational state, not
choices to take back, and stay excluded.

*Agents' own writes.* An agent's attach, claim, lock and usage report are journaled under source
`mcp` like its board writes, and stay off every stack (below).

*Child Agents* (Task `077`, [ADR 0019](../adr/0019-child-agents-and-sub-claims.md)). A child
Agent is an `agents` row, journaled like any (migration 0106 adds `parent_id` to the triggers); the
user can pause, resume, release and remove one in Settings, each a Gesture. A child is removed by
database triggers when its parent is deleted or the Task its sub-Claim names is set Done, inside the
write that causes it, so the removal joins that write's Gesture: Ctrl+Z on removing the parent, or
on setting the Task Done, brings the child back too. The triggers are guarded on
`undo_context.suppressed`, as `mcp_roots_forget_*` are, so a replay restores and removes rows from
the journal alone and never twice. A child restored by undo is put back **Paused** (the statement
that re-inserts an `agents` row with a `parent_id` writes `claim_paused = 1`), so it reads Active
again only when its subagent resumes. A child removed by an **agent's** write (an agent set its Task
Done) was journaled under `mcp`, which is on no stack, so the user's Ctrl+Z does not bring it back;
the mod registers the subagent afresh when it starts again.

*Overlap after an undo.* Undo restores the row as it was, which can leave two active Claims
overlapping when another agent claimed the subtree meanwhile. The Claim rules already tolerate it:
the older Claim keeps its place and the younger is shadowed until the overlap goes
([Agents](agents.md)), so undo needs no check of its own.

## Sending staged answers

*Task `de16`, [ADR 0021](../adr/0021-staged-answers-sent-as-a-batch.md), decision 6.* Answers to
agents can be staged as drafts (`answer_drafts`, migration 0110, a journaled table) and sent
together ([Resources § Staged answers](resources.md#staged-answers)). **Sending is one Gesture**:
one command in Standalone, one request in Client mode. Its entries are the releases of the waits it
sent and the deletes of the drafts it read. **One `Ctrl+Z`** replays them in reverse: each draft is
re-inserted from its before image, so the answers are **staged again**, and each wait goes back to
pending with no answer, so its Task reads Review again, marked staged. **Redo** sends the batch
again. Nothing in the engine is new for it.

- **Staging and unstaging are Gestures of their own**, as every command is. The field's Send on text
  that was not staged yet is **two** Gestures, stage then send. That way the first `Ctrl+Z` returns
  the current answer to staged with the rest, and does not take it out.
- **Per device.** The device that sent the batch holds the step, even for drafts staged elsewhere.
- **Agents are told.** Undoing the send reopens every wait in one transaction. Each agent that raised
  one gets **one** "reopened" notification for all of its waits, as it got one for the send
  ([MCP § Being told a wait resolved](mcp-server.md#being-told-a-wait-resolved)).
- **Stale drafts** (their wait already released or gone) were deleted by the send too, so the undo
  brings them back. They mark nothing, and the next send skips them and names them again.
- The toast reads **"Undid: send 3 answers"**, from the name the frontend gave the Gesture.

## Sources, and not undoing undo

Every entry carries the **source** of its write. An MCP write is journaled but never enters the
user's stack: an agent's write is not something the user did, and Ctrl+Z reversing it
would be indefensible. The journal stays a faithful history; the stack is a history of *the user*.
The source is an enum rather than a boolean and the column carries no CHECK constraint, so a third
source later is a code change and not a migration.

Applying an undo or a redo is itself a write, and would be caught by the same triggers. The journal
therefore carries a **suppression** flag the undo path sets for the duration of its own
transaction. Both the flag and the source live in a single ambient row every connection shares; what
makes that safe is that setting either is a write, so the transaction that sets it holds SQLite's
single writer lock until it commits.

The database runs in **WAL** journal mode, which leaves that argument standing. WAL changes how a
reader and a writer coexist — a reader takes a snapshot instead of waiting — not how two writers
do: SQLite still admits one write transaction at a time, database-wide, and that is the whole of
what the flag relies on. No second write can be in flight to be journalled under someone else's
flag, and a concurrent reader is no loophole either — it reads the last committed snapshot, so it
sees the flag clear, and it writes no journal entries to mis-attribute in any case.

What did have to change is *when* the lock is taken. A transaction the session factory opens is now
**immediate**, holding the writer lock from its `BEGIN` rather than from its first write. Before
that, a transaction that read anything before setting the flag could be refused the upgrade to
writer outright — the failure `Arlesh-odd` reported. It is the same claim as above, made true from
one statement earlier.

The journal is truncated at startup and capped at a fixed number of gestures, so a long session
cannot grow it without bound. An ungrouped entry counts as one gesture for that cap.

## Clients, and a second writer

The desktop app is not the only program that writes the database: the Python bindings
(`crates/arlesh-py`) open the same file, and a service built on them will. So every entry also
carries the **client** that wrote it — the program the write came through (migration 0092). The app
writes as `desktop`; every other writer must name itself when it opens the database for writing
(letters, digits, `.`, `_` and `-`, at most 64). There is no user part yet: that comes with
multi-device.

**Client and source are two axes, not one.** The source says *who acted* — a person or an agent.
The client says *which program carried it*. The MCP endpoint is served by the desktop app, so an
agent's write is source `mcp` from client `desktop`; a script's write is source `user` from its own
client. The app's Ctrl+Z takes only entries that are **both** source `user` and client `desktop`. A
script writing while one of the app's Gestures happens to be open is journaled under that Gesture's
id, exactly as an agent's write is, and the client column is what keeps it off the app's stack.
There is no undo for any other client yet: it arrives with multi-device.

The ambient context's client reads `desktop` whenever no transaction is open. A writer under any
other name stamps its name over it as the **first** statement of its own write transaction and puts
`desktop` back as the **last**, under the writer lock that transaction holds from its `BEGIN` — the
same argument the source and the suppression flag rest on, and it holds across processes because
SQLite's writer lock is the file's, not a connection's. A rollback restores it with everything else.
Every write from a non-desktop client therefore runs in a transaction, even a single statement. One
trigger on the journal stamps each new entry from the context, so the generated per-table triggers
are unchanged and a table added later is stamped without anyone regenerating anything.

**The app holds the database while it runs**: an operating-system lock on `arlesh.db.lock` beside
it. It is a lock rather than the file's existence, so a crash leaves nothing stale behind. Another
writer that finds it held is refused unless it insists (`force`), because the app's windows would
show a board the script had changed behind them and its stack would hold Gestures whose rows had
moved. Reading is never refused. The check is made once, when the database is opened.

**Opening from outside the app** follows the app's own rules for the schema:

- A **write-open** runs any pending migrations, as the app does at startup.
- A **read-only open** never migrates. A schema that is behind this build is refused, because a
  reader may not change the file and the build cannot read an older shape.
- A schema **newer** than the build — a migration it does not know — is refused either way.

## The two stacks

The Undo Stack and the Redo Stack live in **backend memory**, one pair for the whole application,
beside the session factory — not in the frontend, which has several views onto one board and would
give each of them a private history, and not in the database, which would outlive the session they
are scoped to. Launching Arlesh is an empty history; nothing has to clear them.

A Gesture reaches the Undo Stack when `close_gesture` ends it, carrying **only its `user` journal
entries from the `desktop` client** (see *Clients, and a second writer*). The filter is per entry rather than per Gesture, because the ambient context is one row
for the whole application: an agent writing while the user's Gesture happens to be open is
journaled under that Gesture's id, and the `source` column is what tells the two apart. A Gesture
that wrote nothing the user can undo never reaches a stack at all, so a press is never spent on a
step with no effect.

**Undo** takes the Gesture on top of the Undo Stack and applies the inverse of each of its entries
in reverse order — the inverse of an insert is a delete of that row, of a delete an insert of the
before image at its **original rowid**, and of an update a write of the before image back over
every column — then moves the Gesture to the Redo Stack. **Redo** does the same in the other
direction. Restoring by rowid is why the feature is row-level rather than command-level: a deleted
goal that comes back at a new id comes back as an orphan, with its children, tags, dependencies and
block reasons pointing at nothing. Since ids became UUIDs (ADR 0017) a row's id is a TEXT column and
no longer its rowid, but the journal never read the id column: `row_id` is the SQLite rowid, the
after and before images carry the TEXT id like any other column, and a restored row goes back at its
original rowid under its original id. The triggers are unchanged for it (migration 0109 recreates them
after the table rebuild drops them).

It is **one transaction**, with journalling suppressed and foreign keys deferred to the commit. The
deferral is what lets a subtree be rebuilt in whatever order it was taken apart — what has to hold
is the end state, not every step towards it — and a violation that is real still fails at the
commit and rolls the whole thing back. There are exactly two outcomes: the Gesture is applied
whole, or nothing changed and the user is told which Gesture could not be applied, with it still on
the stack to try again.

**A new user Gesture empties the Redo Stack**, so redo can never reapply rows onto a board that has
moved on. An MCP write does not, because it never enters either stack.

Undo with an empty stack is a **no-op** on the backend, not an error: a keystroke with nothing to act on is
not a mistake the user made. (The frontend still answers it with *Nothing to undo* — see *What the user sees*.) `undo` and `redo` return what they applied, or nothing; `undo_status`
reports what each press would do so a control can be labelled and disabled, and is never a
precondition for calling them.

## Undo with writes pending

In Client mode every board write is predicted on the device's Replica and queued in order for the
server ([Client Mode](client-mode.md), *The Replica*; [ADR 0017](../adr/0017-client-board-replica.md)).
The queue is Rust's, not the window's, and `Ctrl+Z` asks it first:

- **The newest write is still queued** (not sent): it is **cancelled locally**. Its range of the
  Replica's journal is replayed away, the undo notice names it as it names any undone Gesture, and
  nothing is sent. Each further press cancels the next queued write the same way.
- **Otherwise** the press **waits** until the Replica is settled, then undoes on the server as above,
  from this device's own stack. The write that was in flight is by then the newest Gesture there; the
  undo's rows arrive as any other and nothing is predicted.
- **The write it waited for was refused:** the refusal already took the change back, so the press
  is **spent on it** and nothing is sent (it answers "nothing to undo"). Sending it would undo the
  Gesture before, which the user did not ask about.

A cancelled write never reached the server, so it is on neither stack and cannot be redone.
`Ctrl+Shift+Z` always waits until the Replica is settled and then asks the server.
