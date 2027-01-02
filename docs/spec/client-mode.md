# Client Mode

*One area of the [Arlesh design specification](../../SPEC.md).*

The installed app runs in one of two **modes**. **Standalone** uses the local SQLite file, as the
app always has. **Client** makes the app a client of [`arlesh-server`](http-api.md) over HTTP, so
several devices share one board. This is phase 1 of multi-device (Task `9f0`, settled with the user
on 2026-10-30). The decisions and the reasons for them are in
[ADR 0011](../adr/0011-client-mode.md).

## Installing and switching

There is one install per operating system, and both modes are always built in. The SQLite side sits
behind the cargo feature `standalone`, which is on by default.

- **The first-run chooser** asks *This device only* (Standalone) or *Connect to a server* (Client).
- **Settings → Server** switches later. It asks for the server's URL and a token, tests them
  against `/health` and the API version, and then switches, with no reinstall. A server this app
  cannot write to is refused at the test, naming the side to update.
- **Switching restarts the app.** The choice is saved in `mode.json` in the app's data directory,
  and the app relaunches into it, so each run is wholly one mode: a Standalone run holds the
  database and serves the MCP, a Client run does neither, and nothing is torn down in between.
  On Android the restart is `MainActivity.restartApp` (a relaunch through `RestartActivity`), called
  from Rust over JNI; a release build keeps that method by name (`proguard-rules.pro`), and when the
  call fails the person gets an error naming the fix (close and reopen the app), not a silent
  no-op. Switching the backend in place was weighed and not chosen: the database, the MCP
  endpoint, the undo log and the change stream are all set up once at start-up.
- **The top bar carries no mode indicator** (decided with the user, 2026-11-02: it had been *This
  device*, or *Server* with a dot for whether the server is reachable and its URL on hover, and
  the phone's bar already dropped it, [Touch](touch.md)). Where the server cannot be reached, or
  speaks another API version, the *Server unreachable* / version banner (`ServerBanner`, below the
  bar) says so and why the board is read-only; the rest lives on Settings → Server.
- **Settings → Server has a status line**: the mode and, in Client mode, the server's URL, whether
  it answers, when the board was last synced and whether the server's version suits this app.
  **Last synced** is when the board shown was last confirmed to be the server's: a whole board
  taken in, the server's changes applied, or a head (every 15 seconds on a quiet stream) saying the
  server holds nothing more. Nothing confirms it while the server is away, or while writes of this
  device are still unfinished.

The chooser is asked only on a device with no mode saved and no local database. An install from
before Client mode existed has a database and no setting: it is Standalone, and nobody is asked.
Until the chooser is answered the app runs Standalone, which is its first answer.

A device connects either by **pairing** (below) or with a pasted URL and a token issued by
`arlesh-server token add <device>`.

## Pairing a device

*Task 289, settled with the user 2026-11-01.* The server runs on a LAN or a tailnet, so pairing is
deliberately simple, not RFC 8628's device-code flow. A new device gets its own token without anyone
copying one.

1. **The connect screen** takes the server's URL and a **device name**. On Android that is the first
   run (the *Connect to a server* step); on the desktop it is Settings → Server. The name defaults to
   the host name, or the phone's model on Android, and can be edited.
2. The device calls `POST /pair` (no token). The server answers a **six-digit PIN**, valid for ten
   minutes and usable once, and a secret `id`. The device shows the PIN large and keeps the `id`.
3. The device **polls** `POST /pair/poll` with the `id` and the PIN about every five seconds.
   It answers `pending` until the PIN is approved.
4. **Approval** is either the command line, `arlesh-server pin approve <pin> [--name <n>]` (with
   `arlesh-server pin list` showing the PINs waiting), or a signed-in device in **Settings →
   Devices → Approve a device**. Both show the name the device suggested and let the approver change
   it.
5. The next poll answers `approved` with the device's own long-lived token, **exactly once**. The
   device keeps it as any token (the keychain on the desktop, a file on Android) and restarts in
   Client mode, through the same path as *Connect and Restart*.

**The poll carries the request's `id` as well as the PIN.** A six-digit PIN is guessable, and
whoever polls with a PIN would take the token; the `id` is 256 random bits that only the asking
device knows, so a PIN seen or guessed on the network claims nothing. (The user's wording was
*polls with the PIN*; the `id` is added beside it.)

**Names.** A device's name is its client name, which the undo journal records, so it follows the
core's rule: ASCII letters, digits, `.`, `_` and `-`, at most 64. The server reduces any name given
(runs of other characters become one `-`, so *Pixel 8* is `Pixel-8`; an empty result is `device`),
both the one a device suggests and the one an approver types, and answers the result. **Names are
unique**, compared without regard to case: a name already held by a token, or already approved for
another waiting device, gets the next free `-2`, `-3` … suffix. The approval answers the final name.
A name taken in the moment between approval and the poll is suffixed then.

**Safeguards.**

- `POST /pair` is **rate limited per address**: ten requests in ten minutes, then 429
  (`not_permitted`, `details.reason = "rate_limited"`, with `Retry-After`). At most twenty requests
  wait for approval at once (429, `too_many_pending`).
- **An attempt** is a poll that names a known request `id` with a PIN other than that request's.
  The fifth wrong PIN invalidates the request (`pin_invalidated`); before that each answers 403
  `wrong_pin` with `details.remaining`. A right PIN does not reset the count. Approving or looking
  up a PIN that no request holds answers 404 `unknown_pin` and counts for nothing: it needs a token
  (or the command line), so it is no way in.
- A request lasts **ten minutes from its creation**, approved or not. Expired, used and invalidated
  requests are deleted: every call purges the lapsed ones first, so the table holds only live ones.
  A request that is gone answers 404, `details.reason = "unknown_pairing"`, whichever way it went.
- The PIN store is the server-only table `pairing_pins` (migration 0098, beside `server_tokens`):
  not read by the desktop app, not journaled. The poll's `id` is kept as a SHA-256 digest. No token
  is stored there: the token is made, and recorded in `server_tokens`, by the poll that claims it.

**Box builds are pre-bound.** The PIN flow is for real devices, such as the release APK. A branch
build started by `npm run box` (see *Trying it*) is handed its server and token by the launcher and
comes up connected, so it never shows the connect screen or a PIN.

### Settings → Devices

Shown in Client mode. It lists the server's devices with their **name and when each was last seen**
(the current device marked), and lets the user:

- **Approve a device**: type the PIN the other device shows; the page fetches the name it suggested,
  lets it be edited, and approves. The result names the device as it was saved.
- **Revoke** any device **except the current one**, after a confirmation. A revoked token stops
  working at once. The server refuses to revoke the asking device's token (403, `current_device`),
  so a device cannot lock itself out.

*Last seen* is the time of the device's last request, written at most once a minute per device
(`server_tokens.last_seen_at`); a device not seen since the column existed has none.

## The Backend port

The seam is a Rust **Backend port** (`crates/arlesh-backend/src/`). Every Tauri command that reads or
writes the board is a thin adapter that calls the `Backend` the app manages. There are two
implementations:

- **`SqliteBackend`**: the in-process `arlesh-core` over the local file. This is Standalone mode, and
  what the app always was.
- **`HttpBackend`**: reqwest calls to `arlesh-server`. This is Client mode.

The port is split by domain, one trait per command module, and `Backend` is all of them together,
so an implementation that misses an operation does not compile. The frontend keeps its single
`invoke` transport and is otherwise unchanged: it cannot tell which backend answers.

**What stays out of the port** is the shell, which is the same in both modes: windows, tabs, the
tray, close-to-tray, the window session, the local MCP endpoint's settings, and the pure scope
computations (`scope_containing`, `resolve_scope` and the rest), which need no board. Delivering
the board's changes to the windows is the shell's as well: a backend hands each change event to a
callback (`SqliteBackend` from its own publisher, `HttpBackend` from the server's stream), and the
shell emits it to every window. The port's board reads are `current_board` (the latest
publication), `board_fence` and `board_head` (both answered from memory, *Live sync*), and
`load_mindmap`, which derives at a given `now` for Python scripts.

**`now` is the device's.** A read that derives at an instant (the lists, the lifecycles, the
dependency picker) is sent the device's clock in the device's time zone, and so is the board the
windows hold: the Replica derives it on the device (*The Replica*). The server stamps the rows it
writes with its own clock, and its rows replace the Replica's predicted stamps when the write
settles, so a stamp can differ by seconds until then. The server must keep the user's time zone: it is a server setting (`--time-zone`
or `ARLESH_TIME_ZONE`, an IANA name; see [HTTP API](http-api.md), *Running*), and unset it is the server
machine's own zone.

## The Backend crate and Python

*[ADR 0016](../adr/0016-shared-backend-crate-and-python-backends.md). Built: the crate, and
`HttpBackend` from Python. Python's `SqliteBackend` is the existing `arlesh.open` path, not yet the
shared Rust one.*

**The port and both backends live in their own crate, `arlesh-backend`** (`crates/arlesh-backend`),
which the app and the Python package both depend on. It has three cargo features, `sqlite`, `http` and
`replica` (`ReplicaBackend`, which needs the other two); `sqlite` and `http` are on by default. The
app builds the crate with all three, in every build: the Client-mode app keeps a Replica, so Android
too ships the core with SQLite. The app's `standalone` feature now gates only the local-file mode
and the local MCP endpoint. The crate knows nothing of Tauri: it reports a
change of the server's status and a change of the board through callbacks, and the app's callbacks
tell the windows. The change-stream follower runs on a tokio runtime handle its host gives it. What
stays in the app is everything that knows what a window is: `AppBackend`, the commands, `mode.json`,
the token vault, suspend and resume, the local MCP endpoint, windows, tabs and the tray.

**A Python script picks a backend the way the app does.**

```python
import arlesh

async with arlesh.Arlesh(backend=arlesh.HttpBackend(url, token=token)) as board:
    load = await board.board()
    async for change in board.changes():
        load = await board.board()

async with arlesh.Arlesh(backend=arlesh.SqliteBackend("arlesh.db", client="notebook")) as board:
    ...
```

- `arlesh.SqliteBackend(path, *, client=None, force=False)` and `arlesh.HttpBackend(url, *,
  token)` describe a backend and do no I/O. `Arlesh` opens it on `async with` or `await
  ….open()`: the file is opened as `arlesh.open` always has (read-only without a `client`), and a
  server is asked `/health`.
- `Arlesh` implements the existing `arlesh.Database` port, with the same method names, every one a
  coroutine, answering the same pydantic models and raising the same `arlesh.errors`.
  `arlesh.open(path, client=…, force=…)` is a shortcut for an `Arlesh` over a `SqliteBackend`, and
  `arlesh.SqliteDatabase` is another name for `Arlesh`, so existing scripts do not change.
- Over HTTP a script gets what Client mode gets: the revision headers (`board.board_revision`),
  gzip, the version handshake, and the board last loaded, read-only, while the server cannot be
  reached (`board.server_status` says so; a write is refused with `server_unreachable`).
- `board.changes()` is an async iterator over the board's changes: the server's `/events` stream
  over HTTP, the process's own write counter over SQLite. It yields the newest revision only, never a
  backlog, and holds a connection only while someone is iterating.
- One read the port lacks is answered by the Python layer: `get_info`, from the list of infos.
- Operations only a local file has (`serve_mcp`, `stop_mcp`, `reset_undo`, `arlesh.hold`) are
  refused over HTTP with `not_permitted`, `details.reason = "not_in_client_mode"`.
- `await arlesh.pairing.start(url, name)` asks for a PIN to show, and `await
  arlesh.pairing.wait(url, started)` returns the token once a signed-in device approves it. The
  package stores no token.

`arlesh-server` runs on SQLite only, never on an `HttpBackend`: a server over a
server is a relay, which could loop back on itself and would write every device's change as its own
client (see the ADR, decision 8).

## REST parity

Every `Backend` method maps to one REST route in the [existing style](http-api.md#routes). A test
fails if a port method has no route or has no `HttpBackend` implementation.

**People and the knowledge base are out of Client scope.** That means people, events, threads and
knowledge-base links. There are no routes for them, `HttpBackend` refuses those calls as not
available in Client mode (`not_permitted`, `details.reason = "not_in_client_mode"`), and the UI
does not ask for them: a delegate Person is drawn unnamed. Their code and tables stay as they are.

The mapping is `conformance/client-mode.json`, tested from both sides: the app's
`crates/arlesh-backend/src/tests.rs` fails when a port method is in neither its `routes` nor its `standalone_only`,
and the server's `test_server_parity.py` fails when a listed route is not served.

## Live sync

(The agents' wait stream, `GET /events/expectations`, is a long poll that answers JSON, served by the FastAPI server behind the same bearer token (it has no Server-Sent Events form); see [MCP](mcp-server.md), *Being told a wait resolved*.)

*Task `2d9`, [ADR 0020](../adr/0020-changed-nodes-and-board-hash.md). This section describes both
modes: Standalone runs the same path in process.*

**A write answers at once, and its changed nodes follow as an event.** Nothing reloads the whole
board after a write, in either mode. After every committed write, and once a minute for what time
alone changes, the backend's **publisher** derives the board, compares it with the last one it
published, and publishes only what changed: a **publication**, numbered by its **sequence** within
the epoch. Every window of every device applies it to the board it holds. On a server the
publisher is the server's, and the events reach a device on `GET /events/changes`
([HTTP Server](http-api.md#live-sync-eventschanges)), which `HttpBackend` relays to the windows as
the Tauri `board-changed` event; in Standalone the app's own backend runs the same publisher and
emits the same event. The window cannot tell which.

**What a change event says.** `{epoch, seq, revision, now, hash, changes}`:

- `seq` numbers the publication; `revision` counts the committed writes its board holds (at least);
  `now` is the instant it was derived at; `hash` is the [board hash](#the-board-hash) after it.
- `changes` names entries by collection and key: `set` holds `[key, value]` pairs, each a whole
  entry as the board holds it, and `del` holds keys. A collection that did not change is left out.
  A removal is its key in `del`; a move is the moved row set again with its new parent and
  position, beside whatever else the move changed. The views build their trees from rows, so
  nothing more is needed to re-parent a node.
- When the changes would exceed 256 KiB, the event carries `"reload": true` instead, and the window
  does one full load.

```json
{"epoch":"18f3c2a-4d1","seq":57,"revision":42,"now":"2026-11-13T10:15:02","hash":3735928559,
 "changes":{"tasks":{"set":[["task-12",{"id":12,"title":"Write the ADR","status":"done", "…":"…"}]]},
            "lifecycles":{"set":[["task-12",{"node_type":"task","node_id":12,"timing":"current","resolution":"completed","archival":"live","archival_conflict":false}]]},
            "facts":{"set":[["task-14",{"dependency_blocks":[]}]],"del":["task-13"]}}}
```

**The entries.** One collection per field of the board, named as the field. Rows are keyed by `id`;
Tasks, Goals, Commitments and waits by their board key (`task-12`, or `task-<uuid>` for a Habit
occurrence), as `short_ids` and `facts` are; lifecycles and flow instance nodes by
`<node_type>-<node_id>`; Habit entries by `flow_id`; `short_ids` and `facts` by their map keys;
`agent_activity` is one entry. Block reasons travel as one entry per owner
(`<owner_type>-<owner_id>`, all its reasons in order) and Task dependencies as one entry per Task
(`task-<task_id>`, all its edges in order), since neither has a key of its own. Order inside a
collection carries no meaning on the client: an applied entry keeps its place or is appended, and
anything that needs an order reads a field (`position`, `flow_id`).

**The window's rules** (`src/stores/watch-board-changes.ts`, applying with
`src/utils/board-changes.ts`, which knows nothing of where changes come from):

- An event whose `seq` is the one after the window's is **applied**, and the window's hash is then
  compared with the event's.
- At or below the window's `seq`, it is **skipped**.
- More than one past, of **another epoch**, marked `reload`, or carrying no `seq` (a server from
  before changed nodes) makes **one full load**. Events heard during a full load wait for it and
  are applied after it, those it already holds dropped.
- A full load is `load_mindmap`, which answers the **latest publication** as it stands (in Client
  mode `GET /board/current`), stamped with its epoch, `seq`, `revision`, `now` and `hash`. It is
  made for the first view, a gap, an epoch change, a mismatch, and a write that does not settle.

**A writer settles on its write's revision.** The backend keeps a **fence**, the newest revision it
knows a write reached (`board_fence`: in Client mode the highest `X-Arlesh-Revision` of any answer
in the epoch, in Standalone its own count). Where a write's caller used to reload, it now
**settles**: it resolves once the window's board has reached the fence's revision. If that has not
happened within 5 seconds it makes one full load, resolves, and warns in the console.

**The board's `now` is the publisher's.** Every publication is derived at the host's clock, so in
Client mode the windows show the board at the **server's** time, which is why the server must run
in the user's time zone. A window's reads other than the board still send the device's clock.

**One copy per window.** The window holds one copy of the board in `src/stores/use-board-store.ts`;
its views (the list, the filter display, the Mindmap, Steps, the Plan View) derive their trees from
it, and none loads or listens. Every window applies every event, the window that wrote included,
in both modes. An applied event and the pending writes it retires (*When the server answers*,
below) change in one step, so the screen goes from the patched value to the server's with nothing
in between.

### The board hash

Each entry has a **digest**: FNV-1a 32-bit over the UTF-8 bytes of the collection's name, a zero
byte, the key, a zero byte, and the entry's value as compact JSON (the core's `serde_json` on the
publishing side, `JSON.stringify` of the value the window holds on the other; the two agree for
every value the board holds, pinned by `conformance/board-changes.json`). The **board hash** is the
sum of every entry's digest, wrapping at 2^32, and a sum per collection is kept beside it. It covers
the derived board as published, at that publication's `now`, never the stored rows.

- **Every event** is checked: after applying it the window's hash must equal the event's.
- **The head** is the latest publication's `{epoch, seq, revision, hash, sums}`, read with
  `board_head`, which answers from memory (in Client mode from what the stream last said: the
  server sends the head as a `board-head` event in place of each keepalive). A window reads it
  every minute and five seconds after the last event it applied, while it shows the board and is
  visible. Another epoch reloads. A head ahead of the window is noted, and still ahead ten seconds
  or more later means an event was missed: the window reloads, with a warning. A head at the
  window's `seq` with another hash reloads and logs a bug.
- **The whole hash is recomputed** from the values held, not the running sum, when the window
  becomes visible and every ten minutes, and compared the same way.
- **Right after a full load** the computed hash must equal the load's. A difference there can only
  be a defect in the canonical form, so it is logged once and the window stops comparing hashes
  until the app restarts; its sequence checks go on.
- A bug is logged through `report_board_divergence`, which writes an error to the app's log naming
  the window, the epoch, both sequences and hashes, and the collections whose sums differ.

Since a hash is compared only at the same `seq`, and a tick that changes the board is a
publication of its own, time passing never reads as divergence: a window that has not yet applied
the tick is behind, not wrong.

### The source rows (ADR 0017, Task `ccc`)

An event can also say which **source rows** its writes changed, for a client that keeps a Replica of
the board (the stored rows, not the derived nodes above). It is the event's `source`, and **only a
stream that asks for it gets it**: `GET /events/changes?rows=true`. Without `rows`, the event and the
head are byte for byte what apps before the Replica read, so existing clients are unaffected.

```json
"source":{"base":1228,"upto":1234,"hash":"9ac1d0e55b7c2f31",
          "rows":[{"table":"tasks","rowid":7,"seq":1230,"op":"set","image":{"id":"…","title":"Write the ADR","…":"…"}},
                  {"table":"tasks","rowid":9,"seq":1234,"op":"del"}]}
```

- **Rows.** One entry per row that changed since the publication before, as it last became (`set`
  with its after-image) or as gone (`del`), in log order. They include undo and redo, cascaded
  deletions and rows a trigger wrote, because they are written by triggers, not by commands
  ([ADR 0017](../adr/0017-client-board-replica.md), decision 5). A row is named by its table and its
  SQLite `rowid` (see *Why rowid*, below). An update that changes no column of the image logs nothing.
- **Position.** `seq` is the row's place in the **change log**, which is monotonic for the life of
  the database file. `base` is the position of the publication before and `upto` the position after
  this one. A client holding rows at position `p` **applies** an event with `base <= p < upto`
  (skipping rows whose `seq <= p`) and moves to `upto`; an event with `upto <= p` is already held;
  `base > p` means it missed an event and fetches a snapshot. An event whose `base == upto` carries no
  rows, so removing it loses nothing. The last event has no successor to show a gap, so the head
  does: its `source.upto` is ahead of the client's.
- **Hash.** `hash` is the [source hash](#the-source-hash) of every replicated row at `upto`. After
  applying an event the client's own hash must equal it.
- **Full windows.** `full_windows` (optional) is the whole set of full usage windows at that moment,
  outside the hash and the positions ([*The Replica*](#the-replica)).
- **No `source`.** An event with none says the rows cannot be applied: the client fetches a
  snapshot. The publisher sends none when it published no rows (another publisher holds the
  capture), when its hash disagreed with the database's (below), when the rows alone were over
  256 KiB, and when the ring's budget for sources has moved past that event. Only the rows are ever
  dropped for size: the derived `changes` decide `reload` exactly as before, so rows never turn an
  event an old app could apply into a reload.
- **The head** (`board-head`) carries `source: {upto, hash}` of the latest publication, on a
  `?rows=true` stream only.

**The published hash is the database's, not the feed's.** On every turn (each write, and each
minute) the publisher reads the replicated rows in the same write transaction in which it drains the
log, and compares their hash with the one it keeps from the log. A difference means a change the log
never held (a writer that was not the publisher, a lapsed lease, a log emptied by hand): it logs an
error, starts again from the rows, states the **database's** hash on the head and on the event, and
sends that event with no `source`. A Replica that applied the feed faithfully then disagrees with the
head, and fetches a snapshot.

**The capture.** The triggers write the log only while a publisher holds a **lease** on it
(`change_capture.leased_until` in the future, `owner` naming the holder). The server's publisher takes
it (clearing the log and seeding its hash from every row), renews it on every turn, and gives it up
at a clean shutdown. A publisher that finds another's valid lease is refused: it neither drains nor
takes the capture, and publishes no `source`. A publisher without rows (the desktop's Standalone one)
never touches it. A crashed server's lease runs out in 3 minutes, so the log stops growing by itself
and the next publisher starts again from the rows. A writer that is not a publisher is never
captured, which is a row changed behind the feed: the hash catches it.

**Always a full board** (the user, 2026-11-13). The server keeps no history of source rows. The log
is a buffer the publisher empties into each publication, in the transaction that reads it, and a
restart clears it, so nothing accumulates. A missed event, a reconnect, a new epoch, a schema
difference or a hash mismatch are all repaired by fetching the [device
snapshot](http-api.md#device-snapshot-get-boardsnapshot); a Replica never sends `Last-Event-ID`. The
live stream is pulled from the 64-event ring of the derived nodes (ADR 0020), which keeps each
event's `source` while a separate 4 MiB budget lasts, oldest first; an event past it has none, and a
Replica that finds none fetches a snapshot.

**What apps before the Replica pay.** Nothing per event: they do not ask for `rows`, and the ring's
event budget (4 MiB) counts the derived part only. They can see one more event than before when a
publication holds only changed rows and no derived change (a tick that finds rows no announced
write explained, or a resync): an event with empty `changes`, which they apply as nothing. Writes
that change no column of an image publish nothing of their own: an agent's `last_seen_at` (rewritten
by `touch` on every request an agent session makes) is a constant in the image and does not log.

**Revisions and epochs after a restart.** The revision counts committed writes since the server
started and starts again at 0; the epoch names the run (see [HTTP API](http-api.md#revision-on-every-answer-and-gzip)).
The change-log position does **not** restart: it lives in the database file. So after a restart a
client sees a new epoch and fetches a snapshot, and never compares a revision or a position across
epochs. Within an epoch the publisher reads the revision before it drains the log, so an event at
revision `r` holds every row of writes `<= r` and perhaps rows of a write the next revision will
count, which that event then carries empty. The snapshot's `revision` is likewise read before its
transaction: a write landing mid-read makes it look older than it is, never newer, which only costs
a client one redundant event, so it is harmless.

**Which tables.** Every table the undo journal covers, less the server-only ones
(`arlesh_core::replication::UNREPLICATED_TABLES`): the credentials and pairings (`server_tokens`,
`pairing_pins`, `agent_pins`, `agent_pin_failures`, `connect_tokens`), the accounts' usage reports
(`agent_account_usage`), the push registrations (`push_devices`, `push_sent`), the journal and the
change log itself. `answer_drafts` travels (a device shows what it staged); keeping it from agents
is the MCP's job ([ADR 0021](../adr/0021-staged-answers-sent-as-a-batch.md)). `saved_tabs` is the one
table that travels and is not journaled ([ADR 0023](../adr/0023-saved-tabs.md)).

**Stand-ins in `agents`.** `agents.token_sha256` is a credential and is `NOT NULL UNIQUE`, so its
image holds `'redacted:' || id` (unique, deterministic, secret-free) and the row applies under the
**same schema** a device has: no schema difference, no special case for the Replica. `last_seen_at`
is the constant `null`. The hash covers these stand-ins, so both sides agree on them.

**How a Replica applies rows.** With foreign keys off, `INSERT OR REPLACE` by explicit `rowid`, and
`DELETE` by `rowid`; capture stays off on the Replica. A unique key that moves between rows within one
event (two agents swapping names) converges once every row of the event is applied, because a
conflicting row is replaced and then set again by its own entry.

**Why rowid, and what must never be done.** A row is named by its `rowid`, which is implicit on every
table (since 0107 made the keys TEXT): it is what every table has, it survives a changed primary key,
and the triggers can always name it. So nothing may renumber rowids or delete a row without a trigger
seeing it: **no `VACUUM`, no table rebuild outside a migration that regenerates the triggers, no
`INSERT OR REPLACE` / `REPLACE INTO` / `ON CONFLICT REPLACE` against a replicated table, no WITHOUT
ROWID replicated table.** `replication::tests` fails if non-test code issues `VACUUM` or a replacing
insert, or a replicated table is WITHOUT ROWID. `VACUUM INTO` is not a `VACUUM`: it writes another
file and leaves this one alone, and its copy keeps every rowid, which is how `GET /backup` takes its
snapshot ([HTTP Server](http-api.md), *Backup*). (Keying rows by their primary keys instead would
need a per-table key list in the triggers, the snapshot and the digests, and composite keys for the
link tables; it is possible, and not done.)

**Canonical text assumptions.** The image is the text of SQLite's `json_object` over the columns in
`pragma_table_info` order. Server and client must therefore run a SQLite whose `json_object` prints
the same text (integers, escaping, and reals to 15 significant digits) and have the same column order
for every replicated table: one schema version, from the chain or the baseline alike (a test pins the
order for both). A client whose text differed would mismatch on every event and fetch a snapshot each
time.

### The source hash

The **source hash** fingerprints the replicated rows so a client can catch a row that changed behind
the feed (a writer that is not the server's publisher). It is separate from the board hash above,
which covers the derived board.

- **Covers** every row of every replicated table.
- **Canonical form.** A row's image is SQLite's own `json_object('column', value, …)` over the
  table's columns in schema order, less the omitted ones. The change-log triggers and the snapshot
  query write it; a Replica reads its own rows back with `arlesh_core::replication::row_query`.
- **Digest.** FNV-1a 64 over `table`, a zero byte, the `rowid` in decimal, a zero byte and the image
  (UTF-8). The hash is the sum of every row's digest, wrapping at 2^64, as 16 lowercase hex digits.
  A sum, so it is independent of row order and kept current by adding and removing rows.
- **Where it is computed.** `arlesh_core::replication::rules::hash` (the pure part; `board_hash`)
  and `replication::board_hash` (over a database's rows): the server's publisher and a Replica call
  the same code.

**Catching up.** *(Apps before the Replica only: the Replica never asks for missed events, it fetches a snapshot.)* The server keeps its last 64 change events. A stream that reconnects with
`Last-Event-ID` is sent the ones it missed; if they are gone, or the epoch changed, it is sent one
`reload` event. So a dropped connection costs the events, not the board.

**A follower that fails.** The task reading the stream is supervised. If it ends other than by
being stopped (a panic included), it is logged and started again, waiting 1 second and doubling up
to 30, and it announces a `reload` first, because the event it was passing on may be lost. Only one
such task reads the stream at a time, and a deliberate stop (a suspend) is not restarted.

A response over 1 KB is gzipped (the client asks for it, reqwest's `gzip`); the event streams are
not.

## Undo

Undo is **per device**. Each device's token is its own client, so its writes are journaled under its
own name (see [Undo](undo.md), *Clients, and a second writer*). `POST /undo` and `POST /redo` act on
the calling client's stacks only, and today's conflict refusals still apply.

**A Gesture never crosses a request** (ruled by the user, 2026-10-30: *REST should support an
endpoint per gesture*). The ambient Gesture is one row the whole database shares, so one held open
between requests would take in another device's writes, and one left open by a device that died
would take in everyone's. Instead:

- **Every write request is one Gesture** of the calling client: the server opens it, runs the write
  in its own transaction, and closes it, under a per-file write lock so no other client's write
  lands inside it. A lone command is one undo step, as on the desktop.
- **Every gesture that issues several commands on the desktop is its own operation**, with its own
  Backend method and its own route under `/gestures`. The operation runs the whole gesture
  server-side as one request: one transaction, one Gesture, one undo step. The app calls the same
  operation in Standalone mode, so both modes run one implementation (`arlesh_core::nodes::gestures`).
- `HttpBackend` keeps the frontend's `open_gesture` and `close_gesture` on the device, where they
  only pair up; it sends nothing for them (`local` in the parity contract). Since they pair up and
  nothing else, a window that has read that it is a Client does not call them at all
  (`setGestureBracketing`, `src/api/gesture.ts`), so a write is **one** Tauri call, not three.

The gesture operations:

- **Delete nodes** (`POST /gestures/delete-nodes`): a multi-selection or an expanded subtree.
- **The listed-writes gestures**, each `POST /gestures/<name>` with the gesture's writes as its body:
  `paste` (copies or moves), `insert-parent`, `move-node` (a drag, with the clamps it asked about),
  `plan-tasks` (quick plan), `plan-move` (the Plan View), `save-task`, `save-goal`,
  `save-commitment`, `save-project`, `save-wait` (the wait editor's Save and its Create),
  `save-flow` (the Flow and Habit editor, its *Archive & new* included), `save-flow-item`, and
  `new-flow` (a new Flow or Habit), and `archive-nodes` (a hand archive or unarchive of Tasks,
  Commitments and Domains: it admits only their three updates). The writes run in order in one transaction; a later write names
  the node an earlier one made as `{"step": n}`, or the node a Habit fork replaced as
  `{"step": n, "forked": <kind>, "id": <old id>}`. Each gesture admits only the writes it makes,
  and refuses any other before writing. A write marked `may_be_refused` is taken back alone
  inside a savepoint and answered `{"refused": <error>}`: the two plan gestures mark every write,
  so one Task that cannot take the Plan does not stop the others, as before. Every other refusal
  refuses the whole gesture.

The frontend's prompts (the clamp-or-cancel question, the Plan clamp, the reconcile question) are
asked before the request, from reads, so the request carries the answers. Quick dependency is one
write already, and needs no operation of its own.

## The Replica

*Task `ccc`, [ADR 0017](../adr/0017-client-board-replica.md), built in PR 3.* In Client mode the app
keeps **the whole board in memory**, as the same SQLite schema the server has (an in-memory database
of one connection that never closes), and every command is served from it. The shell builds a
`ReplicaBackend` (the `replica` feature of the Backend crate) that implements the whole Backend port:

- **Reads** are answered by a local core over that database, as fast as Standalone's. A window hears
  of a change only from the Replica's own publisher, derived on the device at the device's clock
  (`board-changed` carries the Replica's own epoch, `seq` and hash), so the one event path of
  Standalone serves both modes. The server's derived `changes` are no longer relayed.
- **Writes are predicted.** The app's own command runs on the Replica first, derived values included
  (a lifecycle's resolution, a parent's rollup), so the board changes before the server has been
  asked; the caller is answered from there. The write is then queued and sent to the server, **one at
  a time, in order**. The journal of the Replica (the undo journal's triggers, which already record
  every row a command wrote, cascades and triggers included) is what takes a prediction back.
- **A press shows in three stages.** The node it touched is painted first, before the board is
  derived: the shell emits `board-item {epoch, revision, items: [{id, fields}]}` with the fields of
  each node the command named that are held in a column the write changed, as the command answered
  them. Deleting a Habit occurrence's overlay row (a verdict cleared, a status put back to To Do)
  changes each column the row said something in; its key columns never count, and no other deleted
  row does. A Task's status among them is the one the board will serve, read from the Task's row or from
  the Task and what is beneath it; it is left out for a Task with a Habit beneath, one hung on a
  Habit occurrence, one with something put away above it, and an occurrence with anything beneath
  it. Derived values, a created node (a pasted copy apart, below) and a write
  whose answer carries no node wait for the board. A window paints the fields over its copy without changing that copy, its
  digests or its stamp, and drops them on the first publication of that epoch at or past `revision`.
  What a node is drawn with is its row where both the row and its lifecycle say it: a Commitment's
  verdict is the row's, and a row that says it is archived is drawn archived, whatever the
  not-yet-derived lifecycle holds. What only the derivation says (Timing, Resolution, Overdue,
  coming back from the archive) waits for the board.
  The derived board follows, and then the server's answer, which is derived again only when a row
  ends otherwise than the prediction had it: a press the server only confirms is derived once (see
  *Ids and times* below). A press never waits for an earlier press's derive or
  confirmation, nor for a publisher's board read: each derive reads a copy of the Replica's
  database, taken in a few milliseconds, never the one connection writes are made on. A read a
  window asks for is made on that connection, so **no view asks for a derived read when the board
  changes**: what a view draws comes off the board it holds (the List, Plan and Zen Views take the
  dependency edges from it). A read a gesture asks for (the dependency picker's) can still make a
  press wait.
- **A paste is shown before it is written.** Its write is long enough to be seen, and what it does
  can be told from the gesture's own arguments: the shell emits `board-item`, its nodes marked
  unfinished, and only then runs the write.
  - For a **cut**, the item paints each moved node's new `parent_id`, `parent_type` and `position`.
  - For a **copy**, the item carries whole new rows in `added`, by board collection: each copied
    node and every stored node, Flow and template item beneath it, read off the board last
    published, with what that board says of them (lifecycles, block reasons, dependencies, facts). A
    window holds them beside its board, and drops them on the first publication of that epoch at or
    past `revision`, or at once when that board already holds one. Their ids are the ones the write
    makes: a copy's id is told from the write's seed and the original's id alone (*Ids and times*
    below). Habit occurrences, what is hung on them and derived waits are not among them and come
    with the derived board.

  A write the Replica then refuses is followed by the same item with `withdrawn: true`, and the
  window takes off what it showed. The window ends a cut as it asks for the paste, and brings it back
  if the paste is refused, by the gesture or later by the server (`replica-dropped` names the nodes
  of the writes that were lost), unless something else was cut or copied meanwhile; a copy stays on
  the clipboard either way. A drag is shown once written, as other presses are.
- **The pressed node is drawn before the views are rebuilt.** Rebuilding a view's tree takes long
  enough to be felt, so whatever draws one node (a Mindmap node, a row, a card, its toast) takes
  that node's row from the window's board at once, over the tree it has (a glyph it is given to
  draw is handed that same node), and the views take the
  board after the next frame. A board that only says other things about the nodes already there is
  taken in a React transition, so a key pressed meanwhile is not held up; one that adds or removes a
  node is taken at once; a publication that changes nothing is not taken at all. A step (`Enter`
  again) steps from what is on screen.
- **A change that is not finished is marked.** A small turning ring sits beside each node the user
  changed (on a card, in the card's top corner; in a List row, after its badges and in line with them), from when the change shows until all three stages are done: the server's answer is taken
  in and, if it differs, shown. It is drawn wherever a node is (the five views and their path
  headers, the `Ctrl+O` card and its toast, and the box that answers an agent's wait), by one
  component, takes no room, and stands still where motion is reduced.
  - Which nodes those are is read off the Replica's queue, never kept by the window. The shell emits
    `board-pending {epoch, version, nodes: [{id, until?}]}`, the whole set, whenever it changes, and
    answers `board_pending` to a window that was not listening (asked on load and at every head
    check). A node with no `until` has a write queued; once the queue lets it go, `until` is the
    revision whose board shows the outcome, and the window drops the mark when its board holds it.
    A set of another run of the publisher marks nothing.
  - Only the node the user changed is marked: a created or duplicated node, not what it was made
    under; a moved node, not its new parent; nothing that follows from the change. A spawned wait is
    marked as itself. Where nothing shows before the board is derived (a create, a status that waits
    for the board) the mark comes with what the window can first draw.
  - Writes settle together, so a node changed early in a burst stays marked until the burst is done.
  - A refused or unsendable change is unmarked with the board that takes it back, with its notice.
  - Undo and redo are asked of the server and not predicted, so they mark nothing.
- **Settling.** While any write is pending, the rows the server's events carry are held back. When
  every pending write has been answered and the events have reached the highest revision those
  answers carry (the **fence**; 5 s without it, a snapshot is fetched instead), the predictions are
  replayed away and the held rows applied in one transaction, so the screen never flickers back
  between the answer and its event. Rows a trigger or cascade made come back in those events.
- **A refusal** settles the same way and then runs again, from the server's board and with the same
  seeds, the writes queued behind it; those that no longer apply are dropped. The shell emits one
  `replica-dropped {count, reason}` event, which a window shows as one notice saying how many changes
  were not made. A server refusal of an editor Save is that notice only.
- **A local refusal** (the Replica's own rules refuse the write) sends nothing and touches nothing. That includes a write the Replica answers with a refusal (a status step that says `refused`): it is never sent.
- **An answer that differs.** The material part of the server's answer (its `outcome`, `skipped`, `refused` and `reason` fields, wherever they sit) is compared with the Replica's own; when they differ (the server skipped a draft the Replica showed as sent) the shell emits `replica-dropped {reason: "differed"}`, so the user is never told something was sent when it was not.
- **Whatever ends a session** (a lost connection, a failed refetch, a schema refusal) takes every prediction back and empties the queue before the next connect, so nothing unsent is ever sent later; every caller still waiting is answered. The notice counts what was never sent and, apart, what was on its way (`maybe_saved`): the server may have saved it, and the board shows what it has once it reconnects. A suspend or quit does the same, with `reason: "suspended"`.
- **A lost connection** takes every prediction back, drops what was never sent (nothing is queued
  across a disconnect: the user's ruling that there is no offline queue), reports
  `replica-dropped {reason: "unreachable"}` and leaves the board read-only; the reconnect fetches a
  snapshot, which shows whether an in-flight write landed.
- **Ids and times.** A create carries the id of the row it makes (chosen on the device, a UUID v7 the server
  accepts), so the Replica and the server make the row under the same id. Rows a write makes that its
  arguments never name (a Flow's started copies, a duplicate's children, a spawned wait) get their ids
  from the write's **seed** (a duplicate's from the seed and the id of the node copied, so that it can
  be told before the write): the app puts a fresh UUID in `X-Arlesh-Request-Id` on every write, and
  both the Replica's run and the server's run draw their ids from it, so the two agree whenever
  both ran the same code over the same state, the overlay and wait-check rows of a status, verdict,
  release or check among them. The seed is a UUID v7, so it also carries **when the write was
  pressed**: both runs stamp that instant (done, achieved, released, resolved, verdict and check
  times) and place new rows by it. The server does so only when the instant is at most 10 s old,
  at most 2 s ahead, and in the same Arlesh Day and Part of Day as its own clock; otherwise it
  stamps its own time. Rules that ask what is true now (which occurrence is current, what is
  overdue) read the host's own clock as before. Some writes still differ and are derived twice:
  block reasons, Infos, and the attachment rows written on derived nodes, whose ids and times the
  database makes; anything an older server or app runs; and any write that fell outside the bound.
  When the ids differ, a press that names such a row waits
  until the Replica is settled (the **provisional guard**), so it never names an id the server lacks. An undo while such a press is parked cancels that press (nothing was predicted, nothing is sent). After a local cancel the server never saw, a Redo answers nothing, and the undo status reports the unsent write as the next undo.
- **Press on a node that is not confirmed.** See the guard above.
- **Plan triage, parenting and take-out** are rules of the board, answered by pure Rust commands
  (`plan_triage`, `plan_refusals`, `rule_tables`) from data, and the per-Task `status_blocks` fact
  rides the board; the frontend holds no copy of a rule (no wasm either).
- **The full usage windows** are the one thing the capacity blocks read that is not a replicated row:
  `agent_account_usage` stays on the server, and every report rewrites it. The server sends the
  **set of full windows** instead (those at 100% or more, as `{account, window_kind, resets_at}`), as
  `full_windows` on the device snapshot and on each event's `source`. A Replica replaces its own
  table with the set and derives its board again only when the set differs, so the block lifts by the
  device's clock at the reset with nothing from the server. A server that says nothing of it leaves
  the table as it is. See [*Capacity reaches every window*](agents.md#capacity-reaches-every-window).

### Keeping the Replica in step

Every connect opens `GET /events/changes?rows=true` (never `Last-Event-ID`) and then fetches
`GET /board/snapshot`; the events heard meanwhile wait. A snapshot whose `schema_version` is not the
app's is never installed: the board stays read-only, naming the side to update (`update_app` or
`update_server`). Each event is applied by position (*The source rows*): held, applied, or a gap that
fetches a snapshot; an event of another epoch, or with no `source`, fetches one; after applying, the
Replica's hash must equal the event's, or it fetches one. A `board-head` ahead of the rows for 10 s,
of another epoch, or stating another hash at the position held, fetches one (the row changed behind
the feed); and the Replica checks its own rows against its tracker 5 s after the last event and every
10 minutes. **A gap is always repaired with a whole board**, never by asking for the events again.

### The cache

The board last seen is kept as the snapshot's JSON in `<app data>/replica/<16 hex digits of the url>.json`.
It is written **when the first board of a run arrives and when the app quits normally** (predictions
are taken back first); on Android a suspend counts as the normal quit. At the next start, if the
cache's schema is the app's, it is installed at once and the windows show it **read-only** under a
*Syncing* banner while the app connects and fetches the server's board, which replaces it.

### Undo

See [Undo](undo.md), *Undo with writes pending*. `Ctrl+Z` on a newest write that has not been sent
cancels it locally (its journal range is replayed away and it is sent nowhere); otherwise it waits
until the Replica is settled and is asked of the server, whose rows then arrive as any others. A
press whose awaited write was refused is spent: it answers nothing and sends nothing.

### Where the time of a press goes

One `tracing` line per press on target `arlesh::press` gives the queue wait, the local write and the
publisher's read, derive, diff, serialize and emit; the window adds `ipc_apply_ms` through
`report_press_timing`. The line is logged whatever `RUST_LOG` says. On a phone it goes to the
system log: `adb logcat -s arlesh`, one `press` and one `press applied in the window` per press,
joined by `seq`; a desktop build prints both to standard output. A press that painted its node
first also logs `press item shown` with `item_ms`, the time from the ask to the `board-item` event
being sent, and the window logs `press item taken in and a frame passed in the window` with
`draw_ms`, the time from receiving it to the next frame having passed, and `press_ms`, the time from
the window hearing the last key or pointer press to that same frame; the two lines are joined by
`revision`. These time the window's frames, not the screen: they cannot tell whether that frame
painted the node's new mark, which only a capture of the window shows. A test reads the last presses from `ReplicaBackend::press_timings()`.

## Offline

When the server cannot be reached the windows keep showing the board the Replica holds, **read-only**,
under a *Server unreachable* banner with the time of the last sync. A write is refused, writing
nothing, with `not_permitted` and `details.reason = "server_unreachable"`; nothing is queued. Writes
in flight when the connection drops are taken back (*The Replica*). The change stream reconnecting
fetches a whole board and makes the board writable again.

## A change that gets stuck

A write that never finishes holds everything behind it: later changes look made and are only in
memory. The app says so.

**When.** The running change has not finished after **15 seconds**. A change runs while it is being
made on the Replica, and while it is on its way to the server; the time counts from when it starts,
not from when it was asked for, so a long queue that keeps moving shows nothing. The queue's task
being stuck on anything else (a settle, a snapshot) while a change is not saved counts the same. Only
time the app was awake counts: a laptop that slept has not been stuck all night.

**The strip**, under the top bar in every window, in the place and look of the server banner:
*"4 changes aren't saved yet. Arlesh is stuck on: Paste 1 node"*, with **Show** and **Restart**. It
cannot be dismissed while it is true, and a window opened meanwhile shows it. **Show** lists the
stuck change with how long it has been stuck, and every change waiting behind it, in order, in plain
words: a gesture as the undo names it, a single write with its node's title
(`src/utils/change-names.ts`, pinned to every queued port method and gesture by
`conformance/change-names.json`). A change sent to the server with no answer is listed as *No response
from server - unknown state*, not as waiting: the server may have saved it.

**Leaving.** **Restart** opens a dialog listing what would be lost, with **Copy the list**, **Keep
waiting** (which has the focus; Escape means it) and **Restart**. Quitting asks the same way, only
while the strip is up (*Windows & Tray*). After a restart that lost changes, a toast says how many.
A phone has the same strip and dialog; Android can close the app without asking, so nothing is asked
there on closing.

**When it ends.** If the change finishes, the strip and any open dialog go by themselves; once every
change the strip listed is saved, a toast says so. A change that was refused or lost with the
connection is reported by the notices above instead, and never as saved. Nothing is cancelled,
skipped or retried automatically. A request to the server already times out after 30 seconds, which
is a lost connection: the strip a silent server brings up is gone by then.

**How it watches.** The task that runs the queue is the one that gets stuck, so it cannot be what
notices. The Replica keeps a ledger of unsaved changes beside the queue (`replica/stuck.rs`), which
the queue tells as each change moves, and a thread of its own reads it once a second, taking no
lock a write holds.

**Standalone** has no write queue: each command writes the local database itself, and one that
waits on another's transaction fails after SQLite's five-second busy timeout instead of being
accepted. So Standalone shows no strip.

**Trying it.** A debug build, or one built with the `stuck-hook` feature (a box's phone build),
holds any write whose text has `!stuck` in it: rename a node to `!stuck` and it never finishes on
the device; `!stuck-server` is never sent, as if the server did not answer (until the 30-second
timeout of a real request, which this hold does not have). A number after it, `!stuck 40`, lets it
through after that many seconds. A release build has none of this.

## Shared and local state

- **Shared, on the server:** the board, the [saved tabs](tabs.md#saved-tabs), and the agents with their Claims and accounts, which have their own routes (`/agents`).
- **Local to each device:** preferences, and the window and tab session: which tabs are open, which are
  pinned, and which Saved Tab each is linked to.

**Saved tabs** ([ADR 0023](../adr/0023-saved-tabs.md)) travel with the board, as one of its collections, so
they are in the device snapshot, the change events and the cache, and open with no connection. Writing
one is **not predicted**: it takes its turn and is answered by the server, and the window shows it
once answered, saying a save is under way until then. Another window of the same device hears of it with the server's event.

- A refusal is said in a toast and the list stays as it was. It is not counted among the changes the Replica
  took back, and it does not spend a waiting `Ctrl+Z`.
- A saved-tab write is never what `Ctrl+Z` undoes, sent or unsent.
- Before the first board the list is **unknown**, not empty: no tab is unlinked and nothing is greyed.

## MCP

In Client mode the app serves **no** MCP endpoint, and Settings → Agents shows no endpoint section;
the MCP roots and the agents there are the server's. Agents talk to the server's `/mcp` directly. This is
the [HTTP Server](http-api.md)'s *the app serves none*.

**Agents** (2026-11-07, Task `7a0`; see [Agents](agents.md)). `/mcp` no longer takes a device token: every
session connects with the server's one low-privilege **connect token** (`arlesh-server connect-token`),
then attaches as an Agent with a one-time PIN. Settings → Agents lists the server's Agents, their Claims,
accounts and usage, and asks for PINs, apart from the Devices list; the Agents are the server's, shared
by every device. Pairing stays device-only: its six-digit PIN and an agent's eight-digit PIN are
different things. Although the app serves no MCP endpoint in Client mode, it still serves the **loopback
PIN door** (`POST /agents/pin`, loopback only, no `Origin`), which forwards the request to the server with
the device's token, so an agent on the same machine can attach without anyone copying a PIN.

## Tokens on the device

The token is kept in the OS keychain through the `keyring` crate (the macOS Keychain, the Windows
Credential Manager, the Secret Service on Linux), filed under the server's URL. If no keychain is
available, Settings → Server says so and offers to keep the token in `server-token` in the app's
data directory, readable by its owner only (mode 0600); it is not stored until the user ticks that.

## Android

The Android app (Task `3d6`) is the Client-mode app on a phone, built with the cargo `standalone`
feature **off**: it has no local-board mode and no local MCP endpoint, and agents use the server's
`/mcp`; it does ship the core with SQLite, for the Replica. It ships as `arlesh-android-arm64.apk` on the GitHub release, signed with the project's
release key; there is no Play Store.

- **First run** goes straight to *Connect to a server*. There is no Standalone option, and the
  setting cannot be dismissed until a server is chosen.
- **The token** is kept in `server-token` in the app's private storage, which no other app can read.
  Android has no keychain the `keyring` crate reaches, so the vault always uses the file there and
  asks for no consent.
- **One window.** No tabs to tear off, no tray, no close-to-tray: those commands answer with the
  single window (`commands/mobile_shell.rs`).
- **System back** closes the topmost sheet; otherwise leaves the stepped-into node; otherwise goes
  up a scope in the Plan View; and only at the root leaves the app. It never deselects.
- **Foreground only.** When the app is suspended the change stream is dropped, so no connection is
  held in the background, and the board the server last confirmed is written to the cache (a phone
  never quits, so a suspend is the normal quit; writes still pending are taken back first). When
  it resumes the Replica connects again and takes **a whole board in**, never the events missed
  (*The Replica*).
- **The soft keyboard** shrinks the page (the activity pads its content by the keyboard's inset),
  so sheets resize above it. Enter confirms in the editors, as on the desktop.
- **Box builds** (`com.atai.arlesh.box.*`, from `npm run box`) are handed their server and token by
  the launcher and start connected; the release app takes no such input (*Trying it*).
- **The touch layout** is a separate Task (`201`); this one only builds and wires the platform.

## Running the server

*Decided with the user 2026-11-04.* Every release (a `dev` → `master` merge, or a `vX.Y.Z` tag)
ships the server two ways, both on the GitHub release or in ghcr.io:

- **The container image** `ghcr.io/jan-oko/arlesh-server`, for linux/amd64 and linux/arm64, tagged
  `latest`, the version and `sha-<short>`. It runs as a non-root user, keeps the database on the
  volume `/data` (`ARLESH_DATABASE_URL=sqlite:////data/arlesh.db`), listens on `0.0.0.0:4750`
  inside the container, and has a `HEALTHCHECK` on `/health`. Built from `docker/server.Dockerfile`.
- **Python wheels** for linux x86_64 and aarch64 (manylinux), on the release page:
  `pip install "arlesh-<version>-…whl[server]"`, then `arlesh-server --db ~/arlesh.db`.

```sh
docker run -d --name arlesh-server -p 4750:4750 -v arlesh-data:/data \
  ghcr.io/jan-oko/arlesh-server:latest

# the first token, printed once (or pair a device, below)
docker exec arlesh-server arlesh-server token add phone
```

```yaml
# compose.yaml
services:
  arlesh-server:
    image: ghcr.io/jan-oko/arlesh-server:latest
    restart: unless-stopped
    ports:
      - "4750:4750"
    volumes:
      - arlesh-data:/data
volumes:
  arlesh-data:
```

The server reads `ARLESH_DATABASE_URL` (default `sqlite:////data/arlesh.db`) and `ARLESH_SERVER__PORT`
(default 4750, the port inside the container); `ARLESH_DATABASE_URL_FILE` takes the URL from a file
(a Docker secret) instead. The `/data` folder must be writable by uid 10001.

Then `docker compose exec arlesh-server arlesh-server token add phone`, and paste the URL and the
token into Settings → Server. To **pair** instead, enter only the URL on the new device, which shows
a PIN, and run `docker exec arlesh-server arlesh-server pin approve <pin> --name phone`
(`pin list` shows those waiting). An existing `arlesh.db` is seeded by copying it into the volume
(*Data*, below). The image speaks plain HTTP and binds every interface: put it behind a tailnet, a
LAN you trust or a TLS proxy, or pass `--tls-cert` and `--tls-key` (mount them and add the flags
after the image name). The image is private until the package is made public in GitHub's package
settings; `docker login ghcr.io` with a token that can read packages until then.

## Versions

`/health` reports `api_version`, an integer bumped only on a breaking change, and the build commit.
It became 2 when ids became UUIDs (ADR 0017): every id on the wire is a string, so an older app and a
newer server, or the reverse, cannot read each other's rows.
On a mismatch the app goes read-only and says which side to update. `/health` is checked when the app
starts following the server and on every reconnect of the change stream, so a server upgraded
underneath a running app is noticed. A route the server lacks answers 404 with `details.reason =
"unknown_route"`, which the window shows as a refusal of that one action rather than a failure of
the board.

The sync surface (Task `ccc`, PR 2) did not bump it either: `source` on events, `source` on the
head and `GET /board/snapshot` are additive, and an app that does not know them ignores them. What
it does need is a **schema version** (migration 0111 added the change log), and ADR 0017 decision
13 says client and server must share one: the snapshot carries `schema_version`, the newest migration
the server has applied, and a Replica compares it with its own.

Saved tabs (ADR 0023) do not bump it. Migration 0113 changes the schema version, so an app and a server on
either side of it do not share a board until the other is updated, server first. Between two builds on
one schema, a saved setup keeps any view or filter the older build does not know.

Changed nodes (ADR 0020) did not bump it: they are additive both ways. An app that knows only
revisions reloads on each `board-changed` and ignores `board-head`; an app on a server without
`GET /board/current` gets `unknown_route`, loads `/board?now=` instead, with no sequence or hash, and
then treats every event as a signal to reload.

## Data

There is no sync between a device's local database and a server. A device switched to Client keeps
its local database untouched, and switching back finds it as it was. A server is seeded by copying
`arlesh.db` into its volume.

## Trying it: branch instances

`npm run box -- …` (the single-file Python tool `scripts/box.py`, run with `uv run --script`, stdlib
only) runs a branch's server as well as its app, so any app branch can be tried against any server
branch — the version handshake included:

```
npm run box -- server start 9f0-client-mode                 # arlesh-server from that worktree
npm run box -- run 201-client-gaps desktop --server 9f0-client-mode
npm run box -- run some-app desktop --standalone            # the local board, no server
npm run box -- run 201-client-gaps pixel                    # the Android build on a registered phone
npm run box -- stop all                                     # apps and servers
```

`run <branch> [<target>]` builds only when the worktree changed (a hash of `HEAD` plus the
uncommitted diff, per branch and OS, kept in `$XDG_STATE_HOME/arlesh/box/`), installs on an Android
device only when that device lacks this build or the package, and always launches. The target is
`desktop` (this machine, built in) or a name registered with `devices add <name> --os
android|desktop [--host host[:port]] [--serial S] [--ssh [user@]host[:port]]`; the registry is per user, in
`$XDG_CONFIG_HOME/arlesh/box-devices.json`, never in the repo. Without a target, `run` reuses the last
one.

**A box app gets no notifications unless asked** (user, 2026-12-30). Before every Android launch
`run` takes `POST_NOTIFICATIONS` back from the box package (`pm revoke`, which also undoes a grant an
earlier run left), so it posts none; the app asks for the permission only from Settings →
Notifications, never at launch, so it does not nag either. `run --notifications` grants it instead,
and that launch registers the push token. Both act on `com.atai.arlesh.box.*` only, never the release
app. A run without the flag also takes back a permission allowed by hand. Android before 13 has no
such permission: the revoke is a note there, and the box app is not silenced by box.

**Settings file.** `box` reads `$XDG_CONFIG_HOME/arlesh/box.env` (beside `box-devices.json`, never in
the repo) before any subcommand, so the Firebase step and every `box server` it starts inherit it. A
missing file does nothing. The format is `KEY=value` per line; blank lines and `#` comments are
ignored; an `export ` prefix and surrounding single or double quotes are accepted; `$HOME`, `${HOME}`
and a leading `~` in a value are expanded. A variable already set in the real environment wins over
the file. A malformed line stops box with its line number, never its value, and values are never
logged. Keys it is for: `ARLESH_BOX_FIREBASE_PROJECT`, `ARLESH_FCM_CREDENTIALS_FILE`, and where they
apply `ARLESH_BACKUP_TOKEN` and `ARLESH_BOX_SEED_URL`.

**An Android `run` uses the CI build when one matches, and every box APK is signed with one shared
key** (decided with the user, 2026-11-02):

- *Source.* For an Android target, if the worktree is clean (no uncommitted or untracked,
  non-ignored changes), `HEAD` equals `origin/<branch>`, and a successful `bundles.yml` run (box
  mode, `workflow_dispatch`) exists for exactly that commit with its artifact
  `arlesh-box-<segment>-<sha7>-android-apk`, `run` downloads that APK (`gh run download`) instead of
  building, then installs, pre-binds and launches as usual. Otherwise it builds locally. `--local`
  forces the local build. `--ci` uses CI regardless: with no build for `HEAD` it triggers
  `bundles.yml` with `box=true, publish=false` on the branch, waits with progress output, then
  downloads; on a dirty or unpushed tree it is an error that says why. Without `gh` on `PATH` or
  authenticated, `run` builds locally with a one-line notice and `--ci` fails. The download is cached
  per commit in `$XDG_STATE_HOME/arlesh/box/ci/`, so a rerun does not fetch again; `clean <branch>`
  removes it. The built stamp of a CI APK is `ci:<stamp>`, so a local and a CI build of one commit
  are never taken for each other. `run` prints which source it used. Desktop targets always build
  locally (`--ci` there is an error).
- *Signing.* `keystore init` generates a box-only keystore at `$XDG_CONFIG_HOME/arlesh/box.keystore`
  (alias `arlesh-box`, 10000 days; a debug-grade key for `com.atai.arlesh.box.*`) under a random
  password (`secrets.token_urlsafe(24)`) made in memory. The password lives only in the
  environment, as `ARLESH_BOX_KEYSTORE_PASSWORD`: locally in `box.env` (which box loads at startup;
  created with mode 600, an existing line updated in place, the value never printed) and in CI as a
  repo secret of the same name. The command also sets two repo secrets with `gh secret set`, values on
  stdin: `ARLESH_BOX_KEYSTORE_B64` (the keystore, base64) and `ARLESH_BOX_KEYSTORE_PASSWORD`. keytool
  and apksigner are given the variable's name (`-storepass:env`, `--ks-pass env:`), never its value
  and never a file, so it is on no command line. `init` refuses to replace an existing keystore
  without `--force`, and warns that replacing the key means every installed box app has to be
  reinstalled. GitHub secrets cannot be read back, so `box.env` is the copy of record. `keystore
  rotate-password` gives the existing key a new random password with `keytool -storepasswd` and
  `-keypasswd` (the same key, so installed box apps stay update-compatible; the old password comes
  from the environment), then updates `box.env` and both secrets. `keystore migrate [-y]` moves a
  password out of the old `box.keystore.password` file into `box.env` and deletes the file, after a
  prompt. There is no other source: an Android build without the box keystore, or without the
  variable, stops and says to run `keystore init` or to put the variable in `box.env`; there is no
  fallback to `~/.android/debug.keystore`. `bundles.yml` in box mode needs both repo secrets (only
  the signing step reads them, the password through its environment; nothing echoes them) and fails
  with a message naming the fix when either is missing.
- *Mismatch.* `adb install` failing with `INSTALL_FAILED_UPDATE_INCOMPATIBLE` stops `run` with a
  message that names the cause and offers `--reinstall`, which uninstalls the box app first (box
  re-provisions the token anyway). Nothing is uninstalled without the flag.

**Every worktree has its own `node_modules`.** Box runs `npm ci` in a worktree when its `node_modules`
is missing or its `package-lock.json` differs from the one it was installed from (the lockfile's hash
is kept in `node_modules/.arlesh-lock-stamp`, so deleting the folder also forces a reinstall). It is
checked before every desktop or Android build and when a worktree is created. Nothing is shared with
the main checkout: an `npm ci` there cannot pull dependencies (or Vite's `.vite` cache) out from under
another box's running dev server, and a branch that adds a devDependency gets it. A worktree made by
an older box, whose `node_modules` is a symlink to the main checkout's, has the link removed and is
installed on its next run. `prune` removes the folder with the worktree (it is git-ignored).

**A branch needs no worktree made by hand.** `run`, `server start`, `server token` and `server pin`
create `.claude/worktrees/<dir>` when it is missing: `git fetch origin <branch>`, then `git worktree
add -b <branch> --track origin/<branch>` (a local branch of that name is used as it is, with a notice
if it is behind or has diverged), with its own `node_modules` (above). A branch that exists neither
locally nor on origin is an error; the tool never makes a branch off master. `<dir>` is the branch
with `/` replaced by `-` (`qa/2026-11-round` is `qa-2026-11-round`), through one helper that also names
the instance, the server and the Android package. Either spelling is accepted: `qa-2026-11-round` is
mapped to `qa/2026-11-round` when that folder holds it, and a folder holding an unrelated branch is an
error that names the branch to use. `list` shows the branch beside the directory when they differ.

**`run` never builds a stale commit.** Before choosing between a CI and a local build it fetches
`origin/<branch>`. A worktree that is behind and clean is fast-forwarded (`git merge --ff-only`) and
`run` says so; one that is behind and dirty, or has diverged, is refused with the reason and the
fix, unless `--stale-ok` builds the current `HEAD` anyway. A worktree that is ahead (unpushed)
builds locally as before. `--server <branch>`'s worktree is never touched.

**Finding an Android device.** The first look is `adb devices -l`, for a transport that is already
connected: an `adb-<serial>-…._adb-tls-connect._tcp` (mDNS auto-connect) transport by serial, an
`ip:port` transport by any address the registered host resolves to (`phone.local` matches by its LAN
address), and, with a serial known and nothing else matching, each transport's
`adb shell getprop ro.serialno`. A matched transport is used as it is. Otherwise the phone is
discovered: `adb mdns services`, then, when that is empty (adb's mdns shares port 5353 with avahi,
systemd-resolved and Chromium) or missing, `avahi-browse -rpt _adb-tls-connect._tcp` (the IPv4 `=`
lines, with the TXT `serial=`). Discovery matches by serial first, then by address. The wireless
debugging port changes on every toggle, so the port is always the discovered one.

The hardware serial is stored in the registry the first time a device is connected, read with
`adb shell getprop ro.serialno` (over Wi-Fi `get-serialno` answers with the transport name); an address
or transport name is never stored. `devices add <name> --os android --serial <serial>` registers it up
front, so a tailnet name can be matched by serial alone.

*Off the LAN / tailnet hosts.* adbd listens on every interface, so when the host resolves to a tailnet
address (100.64.0.0/10) and discovery gives a port, box connects to `<tailnet-ip>:<port>` first, then
to the LAN address. On the first run with no serial known, nothing can match the LAN listing, so box
tries `adb connect <tailnet-ip>:<port>` for each discovered port (at most three, each bounded to 8 s): a
connect that answers proves it is the same phone, and its serial and port (`last_port`) are stored.
With no discovery at all (off the LAN there is no mDNS), box tries the registered `host:port`, then
`host:<last_port>`. When all of that fails the error says to run `adb tcpip 5555` once over USB (or
from Termux) and register `host:5555`, which does not change. Box never pairs.

*Termux/SSH fallback (opt-in).* `devices add <name> --os android --host … --ssh [user@]host[:port]`
(Termux sshd listens on 8022). When adb cannot reach the device and `--ssh` is set, `run` builds or
fetches the APK as usual, `scp`s it to `~/storage/downloads/arlesh-<branch>.apk` and runs
`ssh … termux-open` on it, which opens Android's installer for the person to confirm. It needs sshd
with the key authorised, `termux-setup-storage` run once, and Termux:API. `ssh` and `scp` run with
`BatchMode=yes` and never prompt. Over this path the app cannot be pre-bound to a server (that needs
the `am start` extras, which need adb), nothing is recorded as installed, and box says so, and how to
pair adb (`adb pair <host>:<pairing port>`).

The server URL handed to the app is this machine's tailnet address (`tailscale ip -4`) or, without one,
its LAN address.

**Server lifecycle.** `server start` records `server.pid` only once the server answers, so a failed
start (the database held by another writer, say) leaves the previous record alone and prints the pid
that holds `data/arlesh.db.lock` (from `lsof`, else `fuser`), with `box server stop <branch>` or
`kill <pid>`. `server stop` SIGTERMs the server's process group (it starts in its own session), waits
up to 10 s, SIGKILLs the group, then does the same to anything still holding the lock, and checks the
port and the lock are free. arlesh-server itself bounds uvicorn's graceful shutdown
(`timeout_graceful_shutdown`, 5 s) and ends `/events` streams as soon as shutdown begins, so a
connected desktop no longer keeps a stopped server alive. Children started inside a worktree's project
run without `uv run --script`'s `VIRTUAL_ENV`, which made uv warn on every start.

**Every `run` comes up already connected**, on desktop and Android alike, to the branch's own server
(started if it is not up; the first start in a fresh worktree builds arlesh-py and says so).
`--server <other>` picks another branch's server and `--standalone` opts out: the desktop instance
runs on the local board, the Android build opens unbound on its connect screen. A server runs its
worktree's own code (its bindings built into that worktree's venv) on its own port, over a seed
database, seeded once and kept (*Seeding from the server*, below). `list` shows the servers and
targets too.

**Seeding from the server.** The production database lives on the arlesh-server, so a local desktop
copy goes stale and box seeds from the server instead, through `GET /backup`
([HTTP Server](http-api.md), *Backup*): an admin-only route behind `ARLESH_BACKUP_TOKEN`, which box
only ever reads from.

- `box seed set <url>` reads the backup token from stdin (or a hidden prompt on a terminal, never an
  argument) and writes it and the URL into `box.env` as `ARLESH_BACKUP_TOKEN` and
  `ARLESH_BOX_SEED_URL`, like the keystore password: the local environment box loads at startup, where
  a variable already set in the shell wins. The files an earlier box kept (`box-seed-url`,
  `box-seed.token`) are still read and are removed by the next `seed set`. `box seed show` says what is set and where from, and never
  prints the token.
- When both are set, the first seeding of an invocation downloads the snapshot into
  `$XDG_STATE_HOME/arlesh/box/seed/` (mode 0600, removed when box exits) and both seeds, the server's
  database and the desktop instance's, copy from it. A download that fails (unreachable, 401 for a
  wrong token, 404 for a server with no `/backup`, an answer that is not SQLite) stops with that
  reason and changes nothing; a redirect is not followed, so the token goes only where the URL says.
  `--local-seed` (on `run` and `server start`) uses the local desktop copy instead. With nothing
  configured the local copy is used, with a one-line note that the seed is local.
- `box reseed <branch> [-y]` downloads a fresh snapshot first, then (after `Proceed? [y/N]`; `-y`
  skips it, and with no terminal and no `-y` it refuses) stops that branch's server and desktop
  instance, moves each database aside as `<db>.prev` (with its WAL files; an earlier `.prev` is
  replaced), puts the snapshot in its place and starts again what was running. The server's tokens
  were in the old database, so a restarted desktop instance bound to that server is given a new one;
  other apps and phones connected to it need `run` again.
- **A seed carries no credentials.** Production's login tokens must not live in a branch's databases,
  so box empties, on the seed copy only (never the source, and before any instance or server opens
  it), every table that holds a credential: `server_tokens` (the device/server token hashes) and
  `pairing_pins` (pairing PINs and their approval state). It does so for a server snapshot, for the
  local-copy fallback and in `reseed`, then vacuums with `secure_delete` so no row lingers in free
  pages. A seed whose schema predates a table skips it. Box issues its own tokens for the apps it
  binds (`token add` on the branch's server), so a seeded server starts with none and provisioning
  works as for a fresh one.
- **Schema check.** If the snapshot's newest applied migration (`_sqlx_migrations`) is above the
  branch's newest file in `crates/arlesh-core/migrations/`, box warns that the branch is older than the
  server and that its app will refuse the database.

**The token's client name is the box device name**: the registry name (`pixel`), or `desktop` for
this machine, reduced to the server's name alphabet. A client holds one token and its text is never
stored, so a run re-mints (`token revoke`, then `token add`) unless the connection still holds: the
instance was bound to this server at this URL, the server still lists the client, no other
instance has taken that client's token since (box keeps who holds it in its state file) and the app
has data on the device. `--force` always re-mints. Two branches sharing a device name on one
server therefore take the token from each other, and the one that lost is re-bound on its next
`run`. The token is never printed.

- **Desktop.** The instance gets a `mode.json` and a `server-token` file (0600) in its own data
  directory before it launches.
- **Android.** A phone cannot reach loopback, so the server must listen publicly: a server that is up
  on loopback is restarted on `0.0.0.0` with a notice (the port, database and tokens are kept; every
  request still needs a token). The URL is this machine's tailnet address when it has one (`tailscale ip -4`; Tailscale routes over the LAN when it can), otherwise its LAN address. The URL and token are handed to the app
  with no PIN flow: `run` force-stops the app and starts it with
  `adb shell am start -n <pkg>/com.atai.arlesh.MainActivity --es arlesh_box_url … --es
  arlesh_box_token …`. `MainActivity` reads the extras **only when its applicationId starts with
  `com.atai.arlesh.box.`**, so the release app ignores them and no intent can bind it to a server,
  and leaves them in `box-provision.json` in the app's private data directory. Before the mode is
  read, the Rust startup (`client_mode::provision`, Android only) validates the file (an `http(s)`
  URL, a non-empty token), keeps the token as *Connect and Restart* does (the token file), saves
  Client mode and deletes the file, so the first run is already connected and no restart is needed.
  A bad file is deleted and ignored. When the app is already bound to that URL with a live token,
  `run` only launches it. No JNI is involved, so R8 has nothing to strip.
- A token in `adb shell` argv is visible to `ps` on the phone for an instant. That is acceptable
  for a debug box build on the developer's own phone, and the reason the release app takes no extras.

More of the tool, for trying pairing and the phone build:

- `server start <name> --public` binds `0.0.0.0` (the server's `--host`) and prints the LAN and
  tailnet URLs a phone can reach.
- `server pin <name> approve <pin> [--name <d>]` and `server pin <name> list` run
  `arlesh-server pin approve|list` against that server's database. They are for pairing real
  (non-box) devices, such as the release APK; box builds are pre-bound.
- An Android `run` builds a debug-signed APK that installs beside the real app as
  `com.atai.arlesh.box.<branch>`, labelled "<slug> (Arlesh)" (user, 2026-12-30: an app drawer cuts
  a long label short, so what tells the box apart comes first; a leading short id of 8 or more hex
  characters is dropped, a branch with none keeps its whole name, and a change of label rebuilds and
  reinstalls) (the two files that carry the name
  are patched for the build and restored; the backups live under `$XDG_STATE_HOME/arlesh/box/backups/`,
  never beside the files, because the resource merger rejects a stray `strings.xml.box-orig`). Firebase, per branch, when
  `ARLESH_BOX_FIREBASE_PROJECT` is set (`--no-firebase` skips it).
- **A CI box APK** (`bundles.yml`, dispatched with `box` on, from the branch to test) is the same
  app built by GitHub Actions for a machine that cannot build Android: `box.py ci-patch <branch>`
  applies the same patch, it is signed with a debug key generated in the job (never the release
  key), and the artifact is `arlesh-box-<segment>-<sha>-android-apk`. It is **not pre-bound**: no
  `am start` extras are sent, so it opens on the connect screen. Pair it with a PIN
  (`server pin <name> approve <pin>`). `box run` has no install-only or provision-only mode, so
  binding an installed app to a server the box way means building it locally.
- `clean <branch>` also removes that branch's Firebase app and uninstalls the package from the
  registered Android devices.
- **`list` is driven by open PRs, `prune` by their absence.** `list` asks `gh pr list --state open`
  on origin's repository and prints one row per open-PR branch: PR number, title, base and draft
  flag; the worktree (if any) and whether it is ahead of or behind origin; the desktop and Android
  build (`fresh` when the recorded stamp equals the worktree's current one, `stale` when not, `-`
  when never built); each device's installed build (`fresh` or `stale`); the server (port) and
  whether an app instance is running. After a separator come `dev`, `master` and every worktree with
  no open PR, marked "no open PR (prunable)". `--json` prints the same rows. Without an
  authenticated `gh`, `list` says so in one line and shows the plain worktree table.
- `prune [<device>] [-y | --dry-run]` prints its plan, then asks `Proceed? [y/N]`; anything but `y`/`yes`
  aborts with nothing changed. `-y`/`--yes` applies without asking; `--dry-run` only prints. With no
  terminal on stdin and no `-y`, it prints the plan and exits non-zero ("re-run with -y to apply"),
  never blocking on input. It plans
  every worktree whose branch has no open PR except: the main checkout, `dev`, `master`, the
  current directory's worktree, a detached one, and any with uncommitted changes ("kept: dirty") or
  unpushed commits ("kept: N unpushed commits"; no `origin/<branch>` counts every commit that is
  on no remote). For each it stops the branch's server and app, runs the `clean <branch>` cleanup
  (Firebase app, device installs, cached CI APK and state), then `git worktree remove` (never
  `--force`). The local branch is deleted only when it is merged into `origin/dev` or `origin/master`,
  or `gh pr list --state merged --head <branch>` finds a PR; otherwise it is kept and the output says
  so. Remote branches are never deleted. Box apps in Firebase or on a device whose worktree is
  gone are listed in the plan and pruned too. Without `gh`, box cannot know which PRs are open,
  so it skips the worktree part and the data below, and prunes only those apps.
- **`prune` removes the data box keeps per branch; `clean` does not.** Per branch box keeps: the
  server's directory `<instances>/.servers/<branch>/` (database, logs, port, pid, host), the app
  instance's directory `<instances>/<branch>/` (data, config, logs, port, pids, the kept binary and
  APK), its entries in `state.json` (build stamps, install and provisioning records, the token
  holders of its server) and its cached CI APKs in `$XDG_STATE_HOME/arlesh/box/ci/`. `prune` deletes
  all of it for each worktree it removes, once `git worktree remove` has succeeded, and for the
  leftovers of branches pruned earlier: any such directory, entry or APK whose branch has no
  worktree (anywhere, the main checkout included) and no open PR. **Only for merged branches**: the
  branch is merged into `origin/dev` or `origin/master`, or its PR was merged (the test that decides
  "local branch: delete"). A leftover's branch is found from the local and origin refs whose name
  maps to its folder name, else the name is looked up as a PR head; a closed unmerged PR or none is
  "not merged". An unmerged branch keeps its data ("kept: not merged"); `prune --all-data` also
  takes those, each marked "(unmerged)" in the plan, and a cached CI APK whose branch is unknown.
  The plan lists each path with its size and the total, under the same prompt, `-y` and `--dry-run`.
  A worktree that stays (open PR, `dev`, `master`, dirty, unpushed, current directory, or one
  `git worktree remove` refused) keeps its data. Data goes only after the branch's server and app
  stopped: a server or app still alive (its pid, or any holder of its database lock) is not deleted
  under, a failed kill keeps the pid file, and a leftover whose app is running is listed as kept.
  Just before each deletion prune re-reads the open PRs and the worktrees and keeps the data of a
  branch that has gained either. No data is removed when `gh` fails, answers with something that is
  not a list of PRs, or with a list as long as its limit (200: it may be cut), or when `state.json`
  cannot be read (it is never replaced by an empty one). A directory is box's only if it holds the
  integer `port` file box writes into each instance and server directory; anything else under the
  instances directory is never listed or removed, whatever `ARLESH_INSTANCES` points at. Each path
  is built from the branch's name alone, must be a plain child of the instances or state directory
  and not a symlink, or it is refused. A deletion that fails partway prints "partly removed" with
  what is left, keeps that branch's `state.json` entries and makes prune exit non-zero. `clean`
  removes only the binary, APK, CI APKs and build stamps and keeps the data. Shared caches (the
  cargo target, sccache, `box.env`, the keystore, the device registry) are never touched.

## Not in phase 1

Postgres (later, through portable SQL), offline writes, and the server's container image.
