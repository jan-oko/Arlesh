# Saved and pinned tabs: the build

The plan behind [ADR 0023](../../adr/0023-saved-tabs.md), for Task `5eb`, on branch
`01a2d32d-saved-tabs` (PR #269). Behaviour: [Tabs](../../spec/tabs.md#saved-tabs),
[Pinned tabs](../../spec/tabs.md#pinned-tabs), [the touch layout](../../spec/touch.md#tabs-in-the-touch-layout).
The approved mock is `~/.cache/arlesh/mocks/saved-tabs.html`; where it and the spec differ, the spec wins.

Each slice ends in its own commit and push, with CI green. Load the `solid` skill before code and
`translating-ui` before strings. Run only the named tests, with `CARGO_INCREMENTAL=0` and `-j 3`. Merge
`origin/dev` in before slice 1: PR #268 changes the clipboard and may touch `PendingToast`.

## Order

| Slice | What | Needs | Can run on its own |
| --- | --- | --- | --- |
| 0 | Rename "saved tab" to "restored tab" in the code | – | first, it is small |
| 1 | Pins: the store, and the desktop | 0 | **yes** (frontend only) |
| 2 | Pins on the phone, and the hold menu | 1 | **yes** (frontend only) |
| 3 | The table, rules, operations and board collection | – | **yes** (Rust, and the board's TS) |
| 4 | The port, HTTP, Tauri and Python | 3 | with 1, 2, 5 |
| 5 | The pure setup module | 0 | **yes** |
| 6 | The scope that follows the current one | 5 | with 1 to 4 |
| 7 | The window's list, links and following | 1, 4, 5, 6 | no |
| 8 | Desktop: save, menu, dot, toasts | 7 | no |
| 9 | Reordering the saved list | 8 | no |
| 10 | Phone: the submenu, and saving from the hold menu | 2, 8, 9 | no |
| 11 | Help, the model map, and the last checks | all | no |

Two agents could take 1-2 and 3-4, and meet at 7. Both would touch `tab-persistence.ts` only in slices 1
and 7. Nothing the user can see half-works in between: slices 3 to 7 add no control.

## Slice 0: restored tab

The renames in the ADR's *Names in the code*, and nothing else.

- **Files:** `src/stores/tab-persistence.ts` and its test, `src/stores/use-filter-store.test.ts`,
  `src/utils/legacy-row-id.ts`, `src/utils/legacy-node-id.ts`, `src/utils/filter-tree.ts` (comments),
  `crates/arlesh-core/src/nodes/table.rs` (a comment).
- **Proof:** the existing tests under their new names. `git grep -in "saved tab" -- src crates` finds
  nothing.

## Slice 1: pins on the desktop

- **Files**
  - `src/utils/pinned-tabs.ts` (new, pure): `pinnedFirst(tabs)`, `insertionIndex(tabs, activeId,
    pinned)`, `canMove(tabs, from, to)`.
  - `src/stores/tab-persistence.ts`: `PersistedTab.pinned`; absent or malformed reads `false`.
  - `src/stores/use-tabs-store.ts`: `Tab.pinned`, `setPinned(id, pinned)`; `initialTabs`, `openTab`,
    `adoptTab` and `moveTab` go through the pure module (the restore path through
    `readPersistedTabs`, which puts the pinned tabs first). Everything that builds a `PersistedTab`
    by hand (`openWindow` in `use-tab-commands.ts`, test helpers) gains the field.
  - `src/stores/use-pin-close-store.ts` (new): the id waiting for an answer, like
    `use-quit-confirm-store.ts`.
  - `src/hooks/use-tab-commands.ts`: `closeTab` asks for a pinned tab; `confirmClose` does what it did.
    `tearOffTab` and `moveTabToWindow` keep calling the store's `closeTab`.
  - `src/components/PinnedTabConfirm/PinnedTabConfirm.tsx` (new): `WarningConfirmModal`, mounted in
    `App.tsx` beside `QuitConfirm`.
  - `src/components/TabStrip/`, `src/components/TabContextMenu/`: the pin icon, the full label, the
    gap, the two entries. The desktop's drag stops at the boundary in the store's `moveTab`
    (`use-tab-drag.ts` is the phone's, and is slice 2's).
  - `src/components/ActionIcon/`: a `pin` drawing, used by both layouts.
- **Proof**
  - `pinned-tabs.test.ts`: every row of the ADR's order table, and that `pinnedFirst` is stable.
  - `tab-persistence.test.ts`: a strip without the field; a stored strip with a pinned tab out of place.
  - `use-tabs-store.test.ts`: open beside a pinned tab, adopt a pinned tab, move across the boundary,
    pin and unpin.
  - `use-tab-commands.test.ts`: `closeTab` (`Ctrl+W`) asks; confirming the last tab closes the window; moving and tearing off do not ask and stay
    pinned; a move that fails gives back a pinned tab; `Ctrl+W` while the question is open does nothing.
  - `PinnedTabConfirm.test.tsx`: middle-click and the menu ask; Cancel and Android's back keep the tab.
- **i18n** (`common.json`): `pinTab` "Pin tab", `unpinTab` "Unpin tab", `tabPinned` "Pinned",
  `pinnedCloseHeading` "Close the pinned tab “{{name}}”?", `pinnedCloseConfirm` "Close tab".
- **Changelog:** `changelog.d/added/0610-pinned-tabs.md`.

## Slice 2: pins on the phone, and the hold menu

- **Files:** `src/components/PhoneTabs/TabHoldMenu.tsx` (new), `TabListSheet.tsx`, `TabListRow.tsx`,
  `TabGrip.tsx`, `src/stores/use-tab-list-store.ts` (which row's menu is open),
  `src/hooks/use-tab-drag.ts` and `src/utils/touch/tab-drag.ts` (a drag stays in its group),
  `BottomSheet.tsx` (a tap elsewhere closes the menu only), `WarningConfirmModal.module.css` (the
  question draws over the sheet),
  `src/utils/touch/gesture-list.ts` with the same rows in `docs/spec/touch.md`.
- The hold opens the menu when the finger lifts. It holds Rename, Pin or Unpin, and Close tab. Close
  tab is left out for the only tab. Android's back closes the menu before the sheet.
- **Proof:** `PhoneTabs.test.tsx`: the hold opens the menu and does not rename or switch; Rename from it
  behaves as the old hold did; a pinned row has a pin and no ×; its Close asks; back closes one level;
  the grip and arrow keys stop at the boundary. `gesture-list.test.ts` holds the table to the list.
- **i18n** (`touch.json`): `tabsTitle` becomes "Open tabs"; `tabsHint` "Hold one for more"; `tabsMenu`
  "Actions for {{name}}"; `gestureTabHoldDoes` "Opens its menu, once the finger lifts";
  `gestureTabDragDoes` "Moves it in the tab order, within the pinned tabs or the others". Close tab reuses the
  `common` key; `tabsRename` "Rename", `tabsPin` "Pin" and `tabsUnpin` "Unpin" are the sheet's own, as
  the spec and mock word them.
- **Changelog:** extend `0610-pinned-tabs.md` with the phone, hold menu included.

## Slice 3: the table and the board

- **Files**
  - `crates/arlesh-core/migrations/0113_saved_tabs.sql`: the table and its three change-log triggers.
  - `scripts/generate-undo-triggers.sh`: two exclusion lists, as `change` mode must now cover a table
    that `undo` mode skips. `crates/arlesh-core/src/undo/mod.rs`: `saved_tabs` on `EXCLUDED_TABLES` with
    its reason. `UNREPLICATED_TABLES` is unchanged; correct its comment.
  - `crates/arlesh-core/src/saved_tabs/{mod,model,rows,rules,error}.rs` (new), and `db.saved_tabs()` in
    `database/session.rs`. `rules.rs` is pure: `check_content`, `check_expected`, `moved(order, id,
    after, before)`, `restored_at(order, position)`.
  - `mindmap/{mod,model}.rs`, `mindmap/rules.rs`, `mindmap/rules/changes.rs`: the field and the
    collection, filled only by `board`.
  - `error/{mod,wire}.rs`: `AppError::SavedTab`, and `from_error` fills `details.reason` for
    `changed_since`. `src-tauri/src/lib.rs` re-exports the module.
  - `conformance/board-changes.json` (regenerate with `BOARD_CHANGES_REGEN=1`), `src/api/mindmap.ts`,
    `src/api/saved-tabs.ts` (the `SavedTab` type; slice 4 adds the calls), `src/utils/board-changes.ts`.
  - The generated `models.py`: the board carries the new field from here, and CI checks the file.
- **Proof**
  - Unit tests of the rules: blank and over-long names, half a place, a setup that is no object or too
    big, every case of a move (neighbour gone, both gone, itself), a restored position that is taken.
  - Against a database (`saved_tabs/tests.rs`, beside the drafts'): create twice with one id writes once; `expected` that no longer holds writes nothing;
    delete is idempotent; deleting the place leaves the row; unknown setup fields come back byte for
    byte.
  - `undo_journal.rs` and `replication/tests.rs` pass: not journaled, replicated, in the source hash. A
    saved-tab write leaves the Undo and Redo Stacks as they were.
  - The MCP: no snapshot, lookup or wait stream carries a Saved Tab, written beside the drafts' test.
  - `board-changes-conformance.test.ts`.

## Slice 4: the port, both transports and Python

- **Files**
  - `crates/arlesh-backend/src/saved_tabs.rs` (the port, added to `Backend`), `sqlite/saved_tabs.rs`
    (commits, then `record_write`), `http/saved_tabs.rs`, `replica/ports.rs` (all four `remote`).
  - `replica/queue.rs`: the two repairs of ADR decision 2, behind one predicate on `Op`
    (`is_request`: no `local`, no `undo`, no `redo`).
  - `src-tauri/src/commands/saved_tabs.rs` and `lib.rs`; `src/api/saved-tabs.ts`.
  - `crates/arlesh-py/src/{request,backend_calls,schema}.rs`, `python/arlesh/database.py`, the
    generated `models.py`, `server/entrypoints/fastapi/routers/saved_tabs.py` and `app.py`;
    `conformance/client-mode.json`.
  - The ledger of unsaved changes (`replica/stuck.rs`, added after this plan): the four writes are
    named in `conformance/change-names.json`, `src/utils/change-names.ts` and `stuck.json`. The list
    titles a change with the tab's name, and `replica/subjects.rs` marks no node for any of them.
  - The repairs look past every request, not only a save: a refused agent action or PIN request
    no longer raises `replica-dropped` either, as ADR decision 2 says.
- **Proof**
  - The parity tests of both sides.
  - `replica/queue/tests.rs` and `write_tests.rs`: a save is not visible as a prediction; `Ctrl+Z` after
    an unsent board write and a save takes back the board write; a refused save neither spends a waiting
    undo nor raises `replica-dropped`; a save queued behind a parked write does not hide it from undo;
    Redo survives a save; offline answers `server_unreachable`.
  - `tests/server/integration/test_saved_tabs.py`: the routes, `changed_since`, a second client hears the
    change event, and no undo step is left in `GET /undo`.
- **Changelog:** none yet.

## Slice 5: the pure setup module

- **Files:** `src/utils/saved-tab-setup.ts` (new). It reads through
  `tab-persistence.ts`'s `parseTabState` rather than copying its readers, which now also reads an
  unknown status preset as the fallback. `FilterState.planScopeFollows` is declared here, unset, as
  the comparison reads it. Its types: `SavedSetup`, `SavedContent {name, place,
  setup}`, `SavedScope = ScopeKey | {kind: "current", scope} | null`.
- `readSetup(raw)`, `writeSetup(raw | null, tab, scopeChoice)`, `differs(tab, content)`,
  `hasAnythingToSave(tab, content)` (`differs`, or other opened Habit histories), `resolveScope(saved,
  now)`, `scopeChoiceFor(key, now)`, `scopeOnUpdate(raw, filter, now)` (the day turns at 02:00 on the
  local clock), `placeOf(nodeKey)`, `nodeKeyOf(place)`,
  `isGone(place, boardKeys)`.
- **Proof:** `saved-tab-setup.test.ts`
  - The table of every `TabState` leaf, typed with `satisfies`, each making `differs` true, and the
    opened histories making it false.
  - A setup with a missing field, an unknown view, an unknown pill, an unknown top-level key: reads to
    the default, no difference, and survives `writeSetup`.
  - Sets in another order do not differ.
  - Scopes: each kind current, fixed, a part of day, a range; 01:59 and 02:00; the week and month turning;
    a fixed scope kept fixed on Update.
  - `isGone`: whole board, archived, derived, a `habitrun` whose Habit is and is not there.

## Slice 6: following the current scope

- **Files:** `src/utils/current-scope.ts` (new, pure: the current key of a kind, a filter moved on to
  it, the time to the next turn of the day; apart from `saved-tab-setup.ts`, which imports
  `tab-persistence.ts`), `src/stores/use-filter-store.ts` (picking clears it), `tab-persistence.ts` (kept,
  and resolved on restore and on a move between windows), `src/hooks/use-current-scopes.ts` (new,
  mounted once in `App.tsx`), `src/hooks/use-plan-scope-hint.ts` (new: the tooltip of both top bars says
  the scope follows; `PlanScopeField` is unchanged). The hook waits at most a minute at a time and also
  looks on focus: a suspended machine holds a timer back, and need not change the page's visibility.
- It must not reach a filter rule: assert that `filterTree` gives one result with and without it, and
  strip it where the views build the board filter if the corpus types require it.
- **Proof:** fake timers across 02:00 and a week's end, a window that slept through the boundary, a
  restored strip from last week, a hidden tab, and no dot in any of them.
- **i18n** (`filter.json`): `planScopeFollows.day`, `.week`, `.month`, `.season` "Always the current day"
  and so on. Slice 8 uses the same keys.

## Slice 7: the list, the links and following

- **Files:** `src/stores/use-saved-tabs-store.ts` (new: confirmed rows or unknown, the overlay, the gone
  keys), `use-board-store.ts` / `watch-board-changes.ts` (hand it `saved_tabs`, as the agent activity is
  handed over), `src/utils/saved-tab-link.ts` (new, pure: `followed(tab, row)` gives the tab's next
  state and `base`), `PersistedTab.saved`, `src/hooks/use-saved-tabs.ts` (new: save, update, back, save as
  new, rename, remove, open, open in a new tab, and the two undos), `src/hooks/use-saved-tab-follow.ts`.
- Applying a setup to an open tab writes its four stores in one pass and does not remount its view.
- In a linked tab, picking the current scope of the saved kind sets `planScopeFollows` again (ADR
  decision 5), so the dot goes. Slice 6 only clears it, having no link to read.
- **Proof**
  - `saved-tab-link.test.ts`: matched, changed, renamed only, a place that is gone, several updates
    missed, the same row twice.
  - `use-saved-tabs.test.tsx`: nothing shown before the answer; nothing changed on a refusal, with its toast; a board
    that lacks the write does not drop it early; unknown list against empty list; two linked tabs in one
    window; Update's undo keeps the tab's changes and a refused undo restores `base`; a delete's undo
    links again; a failed create leaves no link.

## Slice 8: the desktop

- **Files:** `src/components/SavedTabs/` (new: `SavedTabsButton`, `SavedTabsMenu`, `SavedTabsList`,
  `SavedTabRow`, `SaveTabForm`, `DeletedPlaceDialog`, `SavedTabsLayer`, `SavedTabsPopover`, `CurrentTabActions`, `NameForm`,
  `RenameSavedTabForm`, `SavedTabNotice`, `TabDot`), `TabStrip.tsx`, `TabContextMenu.tsx`,
  `src/utils/hotkeys/tab-bindings.ts` and `StatusToast` (an optional action; such a toast stays at
  least six seconds and keeps while hovered or focused). The saved-tab notice is the window's own
  (`SavedTabNotice`), so `PendingToast` and `AnchoredToast` are unchanged.
- The form, list and row take no layout of their own, so the phone's sheet draws the same ones.
- The overlay closes on Escape, a press outside and a second `Ctrl+B`, and takes the input capture, so
  view keys are off behind it. Arrow keys move the highlight, `Enter` opens.
- With the strip hidden (`F11`), `Ctrl+B` and `Ctrl+D` draw centred at the top of the view.
- **Proof:** `SavedTabs.test.tsx`: the field's label and choices; Enter and Escape; `Ctrl+D` on an
  ordinary, a changed and a matching tab; the top lines for each of the three; the search; goes to the
  linked tab in this window; a greyed row and its dialog; greyed Update; duplicate names.
  `StatusToast.test.tsx`: the action runs once. The hotkey registry's own tests list the two chords.
- **i18n** (new namespace `savedTabs.json`, registered in `src/i18n/index.ts`): `title` "Saved tabs",
  `saveTab` "Save tab…", `saveThis` "Save this tab", `update` "Update saved tab", `back` "Back to saved",
  `saveAsNew` "Save as new…", `openInNew` "Open in a new tab", `rename` "Rename", `remove` "Remove",
  `formSave` "Save tab", `formRename` "Rename saved tab", `nameLabel` "Name", `only` "Only {{scope}}",
  `thisTab` "This tab: {{name}}", `thisTabChanged` "This tab: {{name}}, changed", `search` "Search saved
  tabs", `empty` "Nothing saved yet.", `noMatch` "No saved tab matches.", `loading` "Loading…",
  `placeDeleted` "Its place was deleted", `deletedHeading` "“{{name}}” can’t open: its place was deleted.",
  `keepIt` "Keep it", `removeFromSaved` "Remove from saved", `dotTip` "Changed from “{{name}}”",
  `linkedTip` "{{label}} · saved as “{{name}}”", and the toasts `saved`, `updated`, `removed`, `upToDate`
  ("“{{name}}” is up to date"), `undo` "Undo", `undoRefused` ("“{{name}}” was changed on another device
  since. Nothing was undone."), `failed` ("Not saved: {{message}}").
- **Cheat-sheet** (`hotkeys.json`, section Tabs, in the registry order after `jumpToTab`): `saveTab` "Save
  the tab, or update its saved tab" (`Ctrl+D`), `savedTabs` "Open the saved tabs" (`Ctrl+B`).
- **Changelog:** `changelog.d/added/0611-saved-tabs.md`.

## Slice 9: reordering

- **Files:** `SavedTabsList.tsx` and a grip that reuses `TabGrip`'s pointer and arrow-key handling (lift
  the shared part into `src/hooks/`), `use-saved-tabs.ts` (`move` names the two neighbours).
- No grip while a search narrows the list: its neighbours are not the list's.
- **Proof:** a drop sends the right neighbours at both ends and in the middle; the order shows at once; a
  move by another device during the drag; arrow keys.
- **i18n:** `move` "Move {{name}}".

## Slice 10: the phone

- **Files:** `src/components/PhoneTabs/SavedTabsPanel.tsx` (new, over slice 8's parts), `TabListSheet.tsx`
  (the row with its count, and the level it is on), `TabHoldMenu.tsx` (Save…, or Update, Back to saved, Save
  as new…), `TabListRow.tsx` (the dot), `dismiss-sheet.ts` if its one-level back does not reach the sheet,
  `gesture-list.ts` and `touch.md`.
- **Proof:** `PhoneTabs.test.tsx`: the submenu and its arrow; back from a field, the submenu and the sheet;
  rename and save stay in the submenu; opening closes the sheet; the toast is above it. By hand in a box
  at phone size, with the on-screen keyboard over the save field.
- **i18n** (`touch.json`): `savedTabsRow` "Saved tabs", `savedTabsBack` "Back to open tabs",
  `gestureSavedDrag` "Drag a saved tab's handle", `gestureSavedDragDoes` "Moves it in the saved list, on
  every device"; `gestureTabHoldDoes` "Opens its menu, once the finger lifts".

## Slice 11: Help and the end

- `docs/model-map.md` and `src/data/model-map.ts`: a Saved Tab beside the views' card (what it is, that it
  is shared and not undone by `Ctrl+Z`, `rs:saved_tabs/`, `ts:utils/saved-tab-setup.ts`, ADR 0023), and the
  undo card's exclusions. `derivation-graph.ts` is unchanged: nothing derives from a Saved Tab.
- `SPEC.md`'s Tabs row, and the ADR's status with the user's answers to its open questions.
- `git grep` for a string with no key and a key with no use. Neither fragment repeats the other.
- **By hand, two windows and a phone against one server:** save, open elsewhere, update with one matching
  and one changed tab, undo each toast, delete a place and undo it, go offline, and pin and close in every
  way of the ADR's table.
