# ADR 0023: saved tabs and pinned tabs

Status: proposed, 2027-01-02 (Task `5eb`). The behaviour was ruled by the user and is not reopened
here (*Ruled*, below). This ADR settles how it is built. *Open questions* lists what the rulings do
not cover. Build order: [the plan](../superpowers/plans/2027-01-02-saved-tabs.md).

## Context

A tab's setup (its place, view, filters and the rest) lives in one window's strip, in that device's
browser storage (`src/stores/tab-persistence.ts`). Closing the tab loses it, and no other device has
it. The user wants to save a setup under a name, reopen it on any device, and pin the tabs they
always keep.

**Ruled (the user; the Task's Spec is the whole text).**

- A **Saved Tab** holds the place, view, both filter sets, branch direction, Plan scope kind, Steps
  card size, opened Habit histories and the Zen strips. It is shared through the server and is in
  the backups.
- A scope filter on the current day, week, month or season is saved as *the current one*, and opens
  on the current one. Any other stays fixed. The save field says which, and lets the user switch.
- A **linked** tab shows a dot only once it differs. Its name counts; opened Habit histories do not.
  The saved setup changes only on Update. Closing drops the changes without asking.
- When another device updates a Saved Tab, an open linked tab that still matched follows. One that
  was changed there stays as it is and keeps its dot.
- The list is in the user's own order, by drag, with new ones last. A deleted place is greyed and
  revives when the delete is undone. An archived place opens normally.
- Update and delete show a toast with **Undo**. `Ctrl+Z` stays for the board only.
- A **pinned** tab belongs to one device, sits first and asks before it closes, however it is
  closed. Closing its window does not ask.
- Agents cannot see saved tabs. Names may repeat.

What the code gives us:

- `parseTabState` (`tab-persistence.ts:177`) rebuilds a stored setup field by field, so a shape from
  another build cannot leave a hole. It also drops what it does not know.
- A small table already travels as a collection of the app's board and is hidden from agents:
  `answer_drafts` ([ADR 0021](0021-staged-answers-sent-as-a-batch.md)). Only `mindmap::board` fills
  it; the MCP reads through `load_blocked`.
- The Replica's port has a kind for a write only the server answers, `remote`
  (`crates/arlesh-backend/src/replica/ports.rs:7`): it takes its turn in the queue, predicts nothing
  and is refused at once when the server is out of reach.
- A user write to a journaled table goes on the Undo Stack (`undo/mod.rs`, `close_gesture`). A table
  on `EXCLUDED_TABLES` does not, and its writes clear no Redo.
- A Client-mode app whose schema differs from the server's installs no snapshot and is read-only
  ([Client Mode](../spec/client-mode.md#versions)).

## Decisions

### 1. One table, with the setup kept as text the core does not interpret (migration 0113)

```sql
-- crates/arlesh-core/migrations/0113_saved_tabs.sql
CREATE TABLE saved_tabs (
    id         TEXT PRIMARY KEY NOT NULL,   -- a UUID the saving window chose
    name       TEXT NOT NULL CHECK (trim(name) <> ''),
    place_kind TEXT,                        -- 'task', 'goal', 'domain', 'habitrun', ...
    place_id   TEXT,                        -- NULL with place_kind: the whole board
    setup      TEXT NOT NULL CHECK (json_valid(setup)),
    position   INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    CHECK ((place_kind IS NULL) = (place_id IS NULL))
);
-- then its three change_log triggers, as scripts/generate-undo-triggers.sh change prints them.
-- No undo_journal triggers: the table is on undo::EXCLUDED_TABLES (decision 8).
```

It is a rowid table, which the change log needs.

**The setup** is a JSON object: `view`, `filter`, `listFilter` and `expandedHabitGroupIds`, spelled as
a restored tab spells them, less `subtreeRootId` (the place has its own columns). It is stored and
sent as a **string**, so the board hash never depends on how a number inside it is printed.

**The core checks the envelope, not the contents** (`saved_tabs/rules.rs`, pure): the name is not
blank and at most 500 characters; the place has both parts or neither; the setup parses as a JSON
object of at most 256 KiB. Anything else is `invalid_request`, and nothing is written. It never looks
at a view or a filter field, so a server older than the app stores what the app means.

**The frontend reads it with the restored tab's parser.** An unknown view reads as the Mindmap, an
unknown preset as its fallback, a malformed scope as none.

**Writing keeps what this build cannot read.** `writeSetup(stored, tab)` walks the fields this build
knows. Where the stored field already reads as the tab's value, the stored text is kept; otherwise the
tab's value replaces it. Fields, pill dimensions and keys it does not know are copied unchanged. So an
older app that shows an unknown view as the Mindmap shows no dot, and updating the name or a filter
there does not lose the view. Choosing another view there and updating does replace it, which is what
the user asked for.

**A field's meaning never changes.** A new meaning takes a new field, and a new field's default is how
the app behaved before it existed. That is why there is no format number.

*Rejected.* **A column per field**: a migration for each new filter pill, and every one a schema
mismatch between app and server. **The core validating views and filters**: an older server would
refuse, or strip, a newer app's setup. **Refusing to open a setup with an unknown field**: a restored
tab does not, and one unknown pill would make the Saved Tab useless.

### 2. The list travels with the app's board; its writes go to the server and are shown once it answers

**Reading.** `MindmapLoad` gains `saved_tabs`, filled only by `mindmap::board`. It is a collection of
ADR 0020 (`Collection::SavedTabs`, `"saved_tabs"`, one entry per row keyed `saved-<id>`), hashed and
diffed like the others in Rust and TypeScript, with cases in `conformance/board-changes.json`. The
table is replicated, so it is in the device snapshot, the change-log rows, the Replica and its cache.
Nothing else is needed for the modes:

| Mode | How the list arrives | Writes |
| --- | --- | --- |
| Standalone | the window's board, from the local file | local |
| Client, connected | the Replica's board, and the server's change events | sent to the server |
| Client, offline or read-only | the cached board | refused, as every write; opening still works |

**Writing.** A new port, `SavedTabsPort`, with the kind `remote` on the Replica: `create_saved_tab`,
`update_saved_tab`, `delete_saved_tab` and `move_saved_tab`. `SqliteBackend` records the write with the
publisher itself (`record_write`), as it does for MCP access and agents (`sqlite/access.rs:59`),
because the journal does not see it. The Python server already counts every writing request
(`arlesh-py/src/request.rs:971`).

| Method | Route | Tauri command |
| --- | --- | --- |
| `create_saved_tab` | `POST /saved-tabs` | `create_saved_tab` |
| `update_saved_tab` | `PATCH /saved-tabs/{id}` | `update_saved_tab` |
| `delete_saved_tab` | `DELETE /saved-tabs/{id}` | `delete_saved_tab` |
| `move_saved_tab` | `POST /saved-tabs/{id}/move` | `move_saved_tab` |

**Shown once answered.** One window store, `use-saved-tabs-store`, holds the board's rows and this
window's writes, and every surface draws from it. Nothing of a write is drawn before the server answers
it: a message says *Saving “X”…* meanwhile, and the row it concerns reads *Saving…*. The answered row is
then laid over the list until the board that holds it is published. A refusal, or a lost connection,
says *Not saved* with the reason and leaves the list and the tab's link as they were. A connection that
drops after the server has saved can say so too; the row then appears with the next board, and no tab
is linked to it. One write of a Saved Tab is out at a time. Other windows and devices hear the
confirmed row.

**The store tells "no list yet" from "an empty list".** The board store drops its board when no view is
mounted. The list then stays as it was last heard, and before the first board it is *unknown*:
nothing is greyed, no link is judged broken, and the menu says the list is loading.

**Two small repairs to the Replica's queue** (`replica/queue.rs`), both for an operation that is
neither predicted nor an undo or redo:

- Its refusal counts today as a prediction that was taken back (line 913) and spends a waiting undo
  (lines 786 and 730). A refused save is neither, so both counts skip it.
- `cancel_unsent` cancels a parked board write only when it is newer than anything queued (line 1114
  on). A save queued after it would hide it, and the undo would reach the server first and take back an
  older Gesture. The comparison leaves such operations out.

The rest already holds: `Ctrl+Z` after a saved-tab write finds no prediction at the tail
(`cancel_unsent`, line 1114), so it takes its turn and undoes the board's last Gesture on the server,
and Redo is kept because only a predicted write clears `cancelled` (line 463).

*Rejected.* **A route, cache and event of its own**: a second sync path with its own offline copy,
reconnect and ordering, for a list that is a few kilobytes. **Predicting the writes on the Replica**
(the kind `write`): a prediction is taken back through the undo journal, so the table would have to be
journaled, its entries kept off the Undo Stack by a third write source, and `cancel_unsent`, the unsent
tail and the Redo count all taught to step over them. The cost of doing without is that a save shows one
round trip after the press.
**Showing the write early from the window's store**, taken back on a refusal: a second, small optimistic
lane for a write made a few times a day. **Browser storage**: per device.

### 3. The order is a dense integer, and a move names its neighbours

`position` orders the list, with `id` breaking a tie. Create takes the largest plus one. A move sends
`{after, before}`, the ids of the rows it was dropped between, either of them `null` at an end. The
core reads the order, places the row after `after` if that is still there, else before `before`, else
last, and rewrites the positions that changed, in one transaction.

The server takes one write at a time, so two devices that reorder at once both succeed: moves of
different rows both hold, and for the same row the later one wins. No device ever holds an order the
server does not.

*Rejected.* **Sending a position**: it is stale as soon as another device moves something. **Sending
the whole order**: the later device would undo the earlier one's move and drop a row it had not heard
of. **Fractional positions**: they save rewriting a few rows, and add a rebalancing rule.

### 4. The place is a node's kind and id, with no foreign key

The app names any node by its display key, `<kind>-<id>`. The row stores the two halves, split at the
first `-`. Whole board is both `NULL`.

- **Deleted.** Nothing cascades and nothing is written. A row is *gone* when a whole board is loaded
  and holds no node of that key. Undoing the delete brings the node back with its id, and the row is
  live again by itself.
- **Archived** nodes are still on the board, so the row is live and opens normally.
- **A derived node** (a Habit occurrence, a wait's check) is judged like any other: it is gone once the
  board no longer derives it. A **folded run of Habit history** (`habitrun`) is not a node: it is live
  while its Habit is, and opening it falls back as `use-subtree-nav` already does.
- **An open linked tab whose place is deleted** falls back as any tab does today. It then differs, so it
  has a dot. *Back to saved* answers with the deleted-place dialog. Following another device never
  moves a tab to a place that is gone.

*Why two columns outside the setup.* The server can name the place without reading the setup, and the
Replica holds a write whose arguments name an id that is not settled yet by comparing whole strings
(`names_any`, `queue.rs`), which an id inside the setup's text would hide from it.

*Rejected.* **A foreign key**, or a table of node references: a derived node has no row, and a cascade
would delete what the ruling wants greyed and revived. **Storing a "gone" flag**: a copy of something
the board already says.

### 5. "The current one" is a value of its own, and a live tab remembers that it follows

In the setup, `filter.planScope` is `null`, a fixed scope key, or:

```json
{ "kind": "current", "scope": "week" }
```

`scope` is `day`, `week`, `month` or `season`. A part of day and a date range are always fixed. An older
restored-tab parser reads the value as no scope, because `scopeKeyFrom` refuses a kind it does not know.

In an open tab, `FilterState.planScope` stays a concrete key, so every filter and the conformance corpus
are untouched. Beside it a new optional field, `planScopeFollows`, holds the kind that the tab follows.

- **Set** when a Saved Tab with a current scope is opened or returned to, and when a tab is saved or
  updated with that choice. The concrete key is `keyContaining(kind, currentDateIso(now))`, so the day
  turns at 02:00, as everywhere.
- **Cleared** when the user picks or clears the scope. Picking the saved kind's current scope again in a
  linked tab sets it again, so the dot goes.
- **Re-resolved** when the tab is restored, at 02:00, and when a sleeping window wakes
  (`use-current-scopes`: a timer to the next boundary that waits at most a minute at a time, since a
  suspended machine holds it back, plus `visibilitychange` and window focus).
- **On Update**, a scope equal to the saved *fixed* one stays fixed. Otherwise a current scope becomes
  *the current one*, as on a first save.

**The comparison never looks at the clock.** It compares *follows week* with *follows week*, or a key
with a key. So a rollover changes the concrete key and cannot bring the dot.

*Rejected.* **Resolving the saved scope and comparing keys**: between the turn of the week and the tab
being moved on, or the reverse, the two differ and the dot shows. **A `current` kind inside `ScopeKey`**:
every window, filter and Rust mirror of a key would have to resolve it.

### 6. One pure comparison

`src/utils/saved-tab-setup.ts` holds everything that reads a setup: `readSetup`, `writeSetup`,
`differs` and `resolveScope`. No store, no clock (`now` is a parameter). `differs(tab, saved)` is true
when any of these does:

- **the name**: the tab's own name against the saved one. A tab with no name of its own differs, as a
  save always gives it one;
- **the place**;
- **the view state** (`ViewState`), field by field;
- **both filter sets**, after both sides go through the same reader. A field missing from older data
  therefore equals its default, and the optional pills (`delegatedMode`, `showOnAgent`, `showReview`)
  equal *off*. Tag filters, kinds and pill values are compared as sets, so turning a pill off and on
  again is no change.

Opened Habit histories, selection, folds and pan are not compared. The app-wide settings that the views
add to a filter (`scopeMatch` and the like) are never in either side, because the reader drops them.

The test for a forgotten field is a table of every `TabState` leaf with a changed value, typed so that a
new field does not compile without an entry.

*Rejected.* **Comparing the JSON**: key order, an absent default and the order pills were pressed in
would all show a dot. **Marking the tab changed on each edit**: undoing the edit by hand would leave the
dot on.

### 7. A linked tab keeps the version it last saw

`PersistedTab` gains `saved: { id, base } | null`, where `base` is the whole content (name, place,
setup) of the Saved Tab as this tab last heard it. It is stored with the tab, moves between windows
with it, and survives a restart.

When a **confirmed** row for that id is heard (a change event, the first board after a start, or a
reconnect):

1. If the tab does not differ from `base`, it *matched*: it takes the new name and setup. It keeps its
   own opened Habit histories, which were never part of matching.
2. If it differs, it stays as it is. Only its name follows, and only if it still was the old one.
3. Either way `base` becomes the new row.

So a device that was closed or offline for a week decides exactly as one that was watching, however many
updates it missed. A hidden tab follows as the open one does.

**The dot** is `differs(tab, row)`, where `row` is what the window shows (decision 2), so it goes at the
press of Update. With the list unknown it is `differs(tab, base)`.

**The link outlives its row.** A tab whose row is not in the list reads as an ordinary tab, and nothing
is written. If the delete is undone it is linked again. Opening from the list looks for a linked tab in
the same window only.

*Rejected.* **A version number**: it says the tab missed something, not whether it had been changed
before. **A stored "matched" flag**: it has to be right at every edit and every exit, and a crash leaves
it wrong. **Clearing the link when a row is missing**: a stale cache or an undone delete would lose it.

### 8. Undo from the toast is a second, checked write

`saved_tabs` is on `undo::EXCLUDED_TABLES` and off `UNREPLICATED_TABLES`, the first table in that
position. `Ctrl+Z` and the Redo Stack never meet it.

- **Undo an Update**: `update_saved_tab(id, previous, expected = what Update wrote)`. The core compares
  name, place and setup text with `expected`, in the same transaction. If another write got there first
  it refuses with `details.reason = "changed_since"`, nothing changes, and a toast says so.
- **Undo a delete**: `create_saved_tab` with the same id, name, place, setup and position. Rows at or
  after that position move down if it is taken. If the id exists already, nothing is written and the
  stored row is the answer. Nothing else can conflict: no device can update a deleted row.
- **An ordinary Update** sends no `expected`: the last one wins. An update of a row that is gone is
  refused with `not_found`.
- **The tab that Update was pressed in** keeps its changes when it is undone, and its dot returns. It
  sets its `base` to the previous content before the undo is sent, so decision 7 sees a changed tab and
  leaves it. If the undo is refused, `base` goes back to the row. Other linked tabs follow back.

The toast lives in the window that pressed, for six seconds. `PendingToast` and `StatusToast` gain one
optional action button.

*Rejected.* **A journaled write undone by its Gesture**: it has to be kept off `Ctrl+Z` and cleared from
Redo everywhere a stack is read, and undoing one that is not on top is what the stack refuses.
**Overwriting without checking**: the toast would silently discard another device's update.

### 9. Pins are a field of the tab, and one function keeps them first

`PersistedTab` gains `pinned: boolean`, `false` when absent. The strip is stored per window in the
device's own storage, so pins are per device with no more work, and the field travels with a tab that
moves to another window.

**Order.** `pinnedFirst(tabs)` is a stable partition, used wherever the strip is rebuilt: restoring,
adopting, opening. The rules:

| Event | Where the tab goes |
| --- | --- |
| Pin | last of the pinned group |
| Unpin | first of the others |
| Open (`Ctrl+T`, a Saved Tab, a List option) | after the open tab, but never inside the pinned group |
| Adopt from another window | the same; a pinned tab goes last of the pinned group |
| Drag, or the phone's grip and arrow keys | within its own group; across the boundary nothing moves |

**Closing asks in one place**, `useTabCommands.closeTab`, which every way of closing already goes
through:

| Way | Where |
| --- | --- |
| `Ctrl+W` | `src/App.tsx:94` |
| Middle-click, ×, **Close tab** in the menu | `src/components/TabStrip/TabStrip.tsx:156`, `:191`, `:216` |
| Phone × and **Close tab** | `src/components/PhoneTabs/TabListSheet.tsx:75` |
| The window's last tab | `use-tab-commands.ts:80`: asks, then closes the window |

A pinned tab shows a pin where the × is. Moving or tearing off a tab calls the store's `closeTab`
directly, so it does not ask. Closing a window never reaches it.

*Rejected.* **A separate list of pinned tabs**: two lists to keep in step through every move. **The check
in the store**: a move between windows closes the tab there too, and would ask.

### 10. Versions: nothing new to negotiate

Migration 0113 changes the schema version, and Client mode already compares it. `api_version` stays 2,
because everything here is additive.

| | What happens |
| --- | --- |
| New app, old server | The snapshot's schema is older: the board is read-only and the banner names the server. The list is unknown (decision 2), so nothing is greyed or unlinked. |
| Old app, new server | The same, naming the app. The old app has no saved tabs. |
| Same schema, different builds | Live. An unknown view or field is kept (decision 1). A missing route answers `unknown_route`, shown as a refusal of that one action. |
| An older build opens a strip written by a newer one | Tabs and names are kept. Pins and links are dropped the next time it saves the strip. |

The server must be upgraded first, and the apps after it, as for every migration.

### 11. Agents never see saved tabs, and backups hold them already

The MCP, its snapshot and the wait stream read through `load_blocked`, which never fills
`saved_tabs`; no tool or instruction mentions them. A test asserts both, as one does for drafts. A
device token can read them in `GET /board`, as it can read the whole board.

`GET /backup` and the desktop's backup copy the whole database (`VACUUM INTO`), so the table is in both
with no work. Pins and links are in neither: they are the device's own.

## Names in the code

"Saved tab" today means the strip restored at a restart. It becomes **restored tab** in the docs and the
code, before the feature is built:

| Now | Then |
| --- | --- |
| `SAVED_FILTER_FALLBACK`, `SAVED_LIST_FILTER_FALLBACK` | `RESTORED_FILTER_FALLBACK`, `RESTORED_LIST_FILTER_FALLBACK` |
| `upgradeSavedKey`, `upgradeSavedNodeKey`, `upgradeSavedTagId` | `upgradeStoredKey`, `upgradeStoredNodeKey`, `upgradeStoredTagId` (both kinds of tab use them) |
| `migratedNodeId(tree, savedId)` | `migratedNodeId(tree, storedId)` |
| `SAVED_TAB_FALLBACK` and the test names in `tab-persistence.test.ts` and `use-filter-store.test.ts` | `RESTORED_TAB_FALLBACK`, "a restored tab ..." |
| comments in `filter-tree.ts`, `legacy-row-id.ts`, `crates/arlesh-core/src/nodes/table.rs` | "restored tab" |

## Consequences

- A table can now be replicated and not journaled. The trigger script's one exclusion list becomes two.
- Saving needs the server in Client mode, as every write does. Opening does not.
- The board payload grows by the list: about 1 KB for each Saved Tab.
- Each new `TabState` field must be added to the reader and to the table test of decision 6.

## Open questions

For the user. The recommendation is what the plan builds unless it is overruled.

1. **When the week turns with a tab open on "always the current week"**, does it move to the new week by
   itself? *Recommended: yes.* Otherwise a pinned weekly tab stays on last week with no dot to say so.
2. **Update when nothing but opened Habit histories differs.** There is no dot, yet a restart-like reopen
   would miss them. *Recommended: Update is available and saves them.*
3. **Update when nothing differs at all.** The Task's idea is a greyed Update; the mock lets it be pressed
   and answers "is up to date". *Recommended: greyed in the menus; `Ctrl+D` answers with that toast.*
4. **An Update's Undo after another device updated it too.** *Recommended: refuse, and say "“X” was
   changed on another device since. Nothing was undone."*
5. **A setup holding a view or filter this app is too old to know.** *Recommended: open with the default in
   its place and no notice, as a restored tab does. Nothing is lost.*
6. **An open linked tab whose place is deleted** goes to the whole board, as any tab does, and shows the
   dot. Undoing the delete does not bring the tab back by itself; *Back to saved* does. *Recommended:
   keep this.*
