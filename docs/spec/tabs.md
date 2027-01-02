# Tabs

*One area of the [Arlesh design specification](../../SPEC.md).*

Arlesh holds several places on the board open at once. A **tab** owns everything about a view of
the board — its **subtree root**, which of the views it shows, its branch orientation, the scope
kind its [Plan](plan-view.md) pass fills,
its whole Mindmap filter set, its whole List View filter set, the card size its [Steps](steps-view.md)
pass draws at, its selection, its collapsed nodes,
the Habit histories it has opened and its pan/zoom — and switching tabs swaps all of it at once. "What is left in Bugfixes" and "what am I
doing today" are two different subtrees under two different presets, and a tab each is how both are
held. Nothing a tab owns is reachable from another tab: exiting a subtree, changing a preset or
collapsing a branch in one leaves every other exactly where it was.

**Theme and the clipboard are app-wide**, along with the Undo/Redo stacks and the display
preferences in the settings modal. The clipboard deliberately so — cutting a subtree in one tab
and pasting it in another is the obvious thing to want from a second tab, and nothing about a
clipboard is specific to where it was filled. A
[pending cut or copy](mindmap-view.md#a-pending-cut-or-copy) therefore shows a chip in every tab's top bar, whatever
its view. The theme likewise: the app must not change
appearance as you move between tabs. The branch axis is per tab, because a wide subtree may want to
be vertical while another stays horizontal; how much Habit history folds and whether asynchronous
work leads a run are not, because they are matters of taste about how a board reads, the way the
theme is.

**The strip** sits above the top bar, so the top bar stays the active tab's controls and does not
have to know that tabs exist. Each tab is labelled by the subtree it is rooted at; one showing the
whole tree is labelled **All** rather than left nameless. The strip offers a **+**, a **bookmark**
button beside it ([Saved tabs](#saved-tabs)), an **×** per tab (a pin on a [pinned](#pinned-tabs)
one), **middle-click** to close, and **drag** to reorder.

**On the phone** there is no strip: the touch layout reaches tabs through a control after the top
bar's title, a tab list and swipes on the bottom bars, and shows and renames them there — see [Phone
Layout & Touch](touch.md#tabs-in-the-touch-layout).

**Naming a tab.** A tab can be given a name of its own — right-click it for a small menu of
**Rename tab** and **Close tab** (the second doing exactly what the × does, last tab included),
along with the entries for [saving](#saved-tabs) and [pinning](#pinned-tabs) it, and those that move
the tab to another window, described under *Dragging a tab out, and dragging it back*.
Rename turns the label into a text field in place: **Enter** commits, **Escape** cancels and leaves
the name as it was, clicking away commits what was typed, and the field opens focused and selected.
The strip truncates as it always did, so a long name reads in the tab's tooltip.

The name is a **separate field beside the derived label**, not a value written into it. The label is
rewritten from the subtree descriptor every time a tab is navigated, so a name stored there would
survive exactly until the next navigation and then vanish with nothing said. Held beside it, the
name simply wins while it is set while the label carries on being maintained underneath — which is
also what makes clearing it safe: **committing an empty name takes the name off**, and the label
that reappears is already the one for where the tab is now, not the one it had when it was named. An
empty field shows that label as its placeholder, so what clearing would give back is on screen
before you commit it. There is deliberately no second "reset" entry in the menu: emptying the field
is the one way back, and a menu item that only sometimes applies is worse than a field that always
does. A tab's name is never derived from anything, so nothing but the user ever changes it.

The menu is its own component rather than the Mindmap's node menu generalised: every branch in that
one asks a question about a node — its kind, its parent's kind, what it already contains, what is on
the clipboard — and none of them can be asked of a tab.

**Shortcuts** follow the browser conventions, and are declared in the same registry every other
binding is (`src/utils/hotkeys/`), so the cheat-sheet lists them with the rest:

- `Ctrl+T` — open a tab **at the current subtree root**, so opening one to look at something nearby
  costs no navigation. Everything else about it is fresh: a new tab does not inherit filters, and
  starts under the **Plan** preset (ruled by the user, 2026-12-26; before, All).
- `Ctrl+N` — open a new **window**, beside `Ctrl+T`'s new tab. That pairing is what every desktop
  app uses, so it needs no explaining. The window starts the same way the tab does — one tab at the
  current subtree root, with fresh filters — because a second window is usually opened to put
  *nearby* work on another monitor, and starting it at the true root would cost the navigation back
  every time. A window **torn off** carries its tab's whole state instead: there the tab already
  exists and is being moved rather than made.
- `Ctrl+Alt+N` — take the current tab into a new window: the same thing, but with what you are
  holding. It **refuses out loud** when the tab is the window's only one, rather than doing nothing
  — the menu can hide an entry that does not apply, a chord cannot, and an inert key is what the
  refusal policy exists to stop.
- `Ctrl+W` — close the tab. Closing the **last** tab closes the window, so there is never an empty
  one left over — through the same close request as the window's own close button, so it means
  exactly what that button means: another window still open, this one simply closes; the **last**
  window hides to the tray with *Close to tray* on, and quits with it off or with no tray (see
  [Windows & Tray](window-tray.md)). The ×, a middle-click and the menu's **Close tab** do the same.
  Closing a window from the frontend needs `core:window:allow-close`, which Tauri's `core:default`
  does not grant; without it every one of these did nothing at all. The app takes `Ctrl+W` and `Ctrl+N` itself (capture-phase, `preventDefault`);
  Arlesh declares no native menu accelerator that would claim either first.
- `Ctrl+Tab` / `Ctrl+Shift+Tab` — cycle forward and back, wrapping at both ends
- `Ctrl+1`–`Ctrl+9` — jump to a tab by position
- `Ctrl+D` — save the tab, or update the Saved Tab it is linked to ([Saved tabs](#saved-tabs)). It
  carries the `isInputCaptured` guard, as it may open a field
- `Ctrl+B` — open the saved-tabs menu. The same guard

These are **global** bindings: unlike the view-level ones they stay live while a modal or the
cheat-sheet is open, because opening or switching a tab is never ambiguous about what it would act
on. They are still suppressed inside a text input, like every other binding.

`Ctrl+Alt+N` is the **exception among the chords that move or close a tab**, and the difference is real rather than cautious. A tear-off
carries the tab's *persisted* state across, and an open modal or inline editor is state inside the
tab that is not persisted — so tearing off from under one would silently drop whatever is being
typed into it. `Ctrl+W` loses it too, but a close is a gesture that says "throw this away"; a move
that quietly drops the contents is a different thing. So it takes the same
`isInputCaptured` guard the view chords carry.

**Help.** `F1` opens Help, and pressing it again closes it. Help is a full view, left like a modal:
it takes the whole window over the tab, and the close button (the on-screen ×) or `Esc` returns to the
view you came from exactly as it was — the tab stays mounted beneath it, so its view, selection and
scroll are untouched. It is also opened from Settings → General on the desktop, and from the ☰ menu on
the phone. Like the cheat-sheet it carries no guard, so it is reachable in every state; it holds the
keyboard while open, so the view chords are off behind it. Help shows the concept map as one scrolling page, with **no title bar**: the close button floats over
the corner. The page is the map's prose and its pipeline diagram, a jump list to its eight groups, the
derivation graph in its place, and the concept cards of each group — all drawn from
`src/data/model-map.ts`, `src/data/model-map-pipeline.ts` and `src/data/derivation-graph.ts`, in the
app's own fonts and theme, with no network request. In the graph, hover or focus a box to preview it,
click, tap or `Enter` to pin its card, Clear to let go; on touch a tap pins, there being no hover, and
a narrow screen scrolls the graph sideways. A button beside the graph's heading **expands it to fill
the whole Help view**; the same button, or `Esc` (which leaves the expanded graph before it closes
Help), returns to the page at the place it was left, with the pinned cards kept. The right-click menus are per node, row and tab, so
none of them carries a Help line.

**The board alone.** `F11` hides the tab strip and the top bar, leaving the view filling the window;
`F11` again brings them back. Bare `F` does the same, but **only when nothing is selected** — with a
selection, `F` keeps its existing meaning of converting that node to a Flow, and in List View the
same rule holds so one gesture does not mean two things depending on which view you are in. The two
`F` bindings carry complementary guards, so exactly one is ever eligible and the order between them
cannot matter.

This hides *Arlesh's own* chrome and leaves the OS window alone, so it works windowed as well as
maximised. The mode is **app-wide, not per tab** — it is a way of looking at the app for a while
rather than a property of the place you are looking at, and hiding the strip in one tab while
another kept it would make switching tabs resize the board. It is deliberately **not persisted**:
reopening Arlesh with no chrome and no visible way back is a bad first second, and re-entering costs
one keystroke. Every tab shortcut stays live while the strip is hidden — the bindings never depended
on it being drawn.

**Switching views.** Each view has a chord of its own — `Ctrl+M` for the Mindmap, `Ctrl+L` for the
List, `Ctrl+P` for the [Plan View](plan-view.md), `Ctrl+S` for the [Steps View](steps-view.md) and
`Ctrl+J` for the [Zen View](zen-view.md) —
rather than one chord that cycles. Every view is then one press from any other, there is no cycle
order to learn, and a new view costs one binding rather than a re-think. `Ctrl+S` was held for Steps
from the moment the scheme was settled and was spent on it unchanged, which is that promise kept.
The Zen View took `Ctrl+J` the same way (2026-09-29): `Ctrl+Z` is undo, and `Ctrl+J` was bound
nowhere.

The switcher sits on **`Ctrl`** because `Alt` was already spoken for: `Alt+A/P/S/D/B` have been the
All/Plan/Start/Do/Backlog status presets since the presets shipped, in every view's own table. Those
tables are dispatched by their own listener, separate from this one, so a view chord sharing a
preset's letter would fire **both** actions on one press — `preventDefault` on the first listener
does not reach the second, and nothing orders them. Moving the views was the cheaper side of that:
the presets keep letters people already have in their fingers. The cost is `Alt+L`, which used to
toggle Mindmap ↔ List and no longer does anything; it was changing regardless, since a two-way
toggle has no meaning once there are more than two views.

`Ctrl+P` and `Ctrl+S` are webview defaults (print, save) and Arlesh takes them exactly as it already
takes `Ctrl+W` and `Ctrl+T` — the dispatcher reads the event in the capture phase and calls
`preventDefault`, and Arlesh declares no native menu accelerator that would claim them first. Inside
a text field nothing reaches the switcher at all, because the dispatcher ignores events from a
typing target, so a save reflex in a rename box stays a save reflex that does nothing.

Unlike the tab shortcuts above, the view chords are **suppressed while a modal or an inline
editor holds the keyboard**: switching tabs is never ambiguous about what it acts on, where
switching views behind an open editor would leave that editor over a board it no longer belongs to.

**What is a global binding, and what is not.** A chord belongs in the global table when what it
acts on belongs to the **tab** rather than to the view drawing it. On that rule these are global,
declared once and listed once on the cheat-sheet: the five view chords above; `Ctrl+Escape` and
`Shift+Escape`, which leave a subtree — and the subtree root is the tab's, shared by every view;
`Ctrl+O`, which searches every node and re-roots the tab at the one you pick; `Alt+F`, which
opens the Filter menu over the tab's own filter set; and `Ctrl+F`, the filter search over that same
set (see [*Mindmap*](mindmap-view.md#filter-search)). Each of them used to be declared once per
view with an identical chord and an identical action, which meant the cheat-sheet printed it once
per view and each new view added another copy.

They carry the input-capture guard, unlike `Ctrl+Q` and `Ctrl+Shift+/`: as view bindings they were
suppressed whenever a modal or an inline rename held the keyboard, and keeping that is what makes
the promotion a move rather than a change. The cheat-sheet's own chord stays unguarded on purpose,
since it is what closes the cheat-sheet again.

Three families look promotable and are deliberately **not**, and the reasons are worth keeping so
they are not re-litigated:

- **Bare `Escape`** deselects, and only a view knows its own selection. The two modified Escapes
  above are a different question — where the *tab* is rooted — which is why they separate cleanly.
- **Bare `F`** shows the board alone, but the same key converts a node to a Flow on the Mindmap and
  is only eligible when nothing is selected. It is genuinely contested per view; `F11` is the global
  half of it.
- **`Alt+A/P/S/D/B`**, the status presets, write to the shared filter and look identical — but the
  List View's handler also writes that view's **own** preset, which is how any of the five takes the
  list back out of **Unblock**. A single global handler would silently drop that half, and `Alt+U`
  is List-only besides, so the set is not even symmetric — nor is the Plan View's, where the five only say
  that it always reads under Plan (see [Plan View](plan-view.md#always-the-plan-preset)).

**Undo and redo** (`Ctrl+Z`, `Ctrl+Shift+Z`, `Ctrl+Y`) are identical in every view and would
belong here on the rule above, but they are blocked on something else: the handler needs the board
reload, and each view owns its own. They stay per view until the loaded board is tab-level state.

**Persistence.** The tab list, its order, which tab was active, any name a tab was given, and each
tab's subtree root, view, orientation, Plan scope kind, Steps card size, both filter sets and
opened Habit histories are restored on reopening. A stored view this build does not recognise falls back to the default
rather than leaving the tab rendering nothing. What comes back this way is a **restored tab** (a
[Saved Tab](#saved-tabs) is something else). A restored
tab keeps the status preset it was on; one stored without a preset reads **All**, the default of its
time, not today's Plan. Whether a tab is pinned, and the Saved Tab it is linked to, are restored too. A strip
written down before tabs could be named comes back as tabs with no names, labelled as they were. Selection, collapsed nodes and pan/zoom
are **not**: they are working state, and coming back to a stale selection is worse than coming back
to none. An opened Habit history is on the restored side of that line for a reason of its own: a
collapsed run is folded on *every* load, so forgetting the expansion would undo the only gesture
that opens it, where forgetting a collapse merely shows something again. A restored subtree root whose node no longer exists falls back to the true root rather than
leaving a tab rooted at nothing. A session stored before tabs existed comes back as a single tab
carrying its view, orientation and filters.

**A strip per window.** Every window is a tab strip, so the stored strip is **one key per window**,
named after that window's label: `arlesh-window:<label>`. Every window shares one browser store —
they are webviews on one origin — so a single key would have the second window overwriting the
first's tabs. A key each rather than one key holding them all, because a key each is the only shape
in which a window writes down *only its own*: read-modify-write on a shared key is a lost update
the moment two windows are edited at once, and two windows being used at once is the whole point.

The **list of windows** is deliberately not stored beside the strips; it belongs to the backend, for
the reason given under [Windows & Tray](window-tray.md). A window whose label the backend no longer
knows leaves its strip behind, and those are swept at startup by the first window — which is safe
because every window of a session is reopened before any of them runs a line of frontend code, so a
stored label with no window at that moment is a window that really went.

A strip written down before there were windows — under the old single key — is read once, as **the
first window's**, and then left alone. It is the strip the only window a pre-windows session ever
had was showing, and it opens in the window that would have had it. A torn-off window with no
stored strip of its own starts fresh rather than borrowing somebody else's.

**Dragging a tab out, and dragging it back.** A drag that ends **on the strip** is a reorder.
Dropped **anywhere on another Arlesh window**, the tab moves into that window. Dropped where **no
Arlesh window** takes it — the desktop, another app — it becomes a window of its own. Out and back
are one gesture, in both directions.

**The desktop carries the drag, and the drag carries the tab.** A drag session belongs to the
windowing system, not to one webview — on Wayland it is the compositor's data device, on X11 it is
XDND — so a tab dragged out of one window is delivered to another window's webview like any other
drag. The tab travels under a drag type of Arlesh's own, `application/x-arlesh-tab`, carrying its id
and the label of the window it is leaving. The window it is dropped on reads that and **asks the
source window for the tab**; the source hands it over with the same move the menu entry makes. The
receiver asks rather than taking, because only the window that holds a tab has its state.

Rejected: resolving the target by **geometry** — asking the backend which window's rectangle holds
the cursor at the moment of release. That was the first build, and it cannot work on Wayland, which
gives an app neither the global cursor position nor where its own windows are: tao answers
`(0, 0)` for both, so every drop landed "in" whichever window was focused last, which is the one
the drag began in, and did nothing. It also needed a z-order stand-in for overlapping windows. The
drag knows the answer already; there was never a reason to reconstruct it.

Three things the drag relies on, each a platform fact rather than a choice:

- **The drag must carry data.** WebKitGTK only fires `drop` once it has received a drag's data
  ([WebKit bug 265857](https://bugs.webkit.org/show_bug.cgi?id=265857)), so a drag that set none —
  as the first build's did — never drops at all, not even as a reorder within one strip.
- **The type is Arlesh's own, never `text/plain`.** A plain-text drag released over a terminal or
  an editor would be accepted there, pasting the payload, and a drag something accepted is not a
  tear-off.
- **Tauri's native file-drop handler is off** (`dragDropEnabled: false` on the window template).
  On Windows it swallows HTML drops outright; on Linux it only acts on dropped file lists and would
  not interfere, but the setting is one for every window. Nothing in Arlesh listens for dropped
  files.

**How the source tells a tear-off from a drop.** Every Arlesh window accepts a dragged tab
**anywhere** on it, not only on its strip — that is the gesture people make, nobody aims for a strip
a few pixels tall. The source then decides from what the app itself saw: a drop on **its own
window** is seen there directly and does nothing off the strip (a window cannot hand a tab to
itself); a drop on **another window** reaches it as that window's **claim**. A drag that ends with
neither, within 700 ms of its end, was released over no Arlesh window, and that is the tear-off. A
claim slower than that finds the tab already in a window of its own and does nothing, so the worst
case is a tab in a new window, never two copies of it. Pressing Escape mid-drag reads as a release
over nothing and tears the tab off; the page is not told a drag was cancelled.

Rejected: reading the drag's **`dropEffect`** at `dragend`, which is the browser's answer to "did
anything take it". On Wayland it cannot be trusted. GTK 3 reports the last action a destination
agreed to and never resets it when the compositor cancels the drag (`data_source_cancelled` in
`gdkselection-wayland.c`), and Hyprland sends the source nothing when the pointer leaves a surface
(`CWLDataDeviceProtocol::updateDrag`). A tab drag always starts over its own window, which accepts
it, so a drag released over the desktop still ends reporting `"move"` and a tear-off keyed on
`"none"` never happened — which is what the first manual test showed.

**On Windows the same drag runs through WebView2**, and the workarounds above are harmless there
rather than needed. The drag session is OLE's: a drag leaving one window is delivered to another
window's WebView2 like any drag between Edge windows, and Chromium carries a custom type such as
`application/x-arlesh-tab` between its own windows (and shows it in `types` during `dragover`), so a
drop on another Arlesh window still arrives as a claim. A drop on the desktop or Explorer is
accepted by nothing, so it is a tear-off as on Linux. Chromium does report `dropEffect` truthfully,
but nothing reads it, and the claim-or-timeout rule gives the same answer. The two WebKitGTK facts —
data must be set for `drop` to fire, and the type must not be `text/plain` — cost nothing under
Chromium. `dragDropEnabled: false` is the one setting Windows actually needs: with it on, Tauri's
native drop handler swallows every HTML drop. Pressing Escape mid-drag tears the tab off here too.

**Moving is let-go-then-send.** The source window removes the tab **before** handing it over and
takes it back only if the hand-over fails, so a tab is never in two windows at once; the first
build sent first and removed once the send resolved, and a drop on another window left the tab in
both. A window never adopts a tab it already holds, so a hand-over delivered twice is still one tab.

A dragged tab lands **after the receiving window's open tab**, wherever it was dropped; a pinned
one lands last of the pinned tabs there.
Where a new window appears is the window manager's decision: a tiling compositor places it like any
other window.

The tab menu offers **Move tab to new window** as well, for anyone who would rather not drag, and
`Ctrl+Alt+N` does the same from the keyboard. The menu entry is **absent** when the tab is the
window's only one; the chord **refuses out loud** instead. That is not an inconsistency: a menu can
leave out an entry that does not apply and the user simply never sees it, where a key that did
nothing would read as broken.

**The menu offers the same two moves**, for anyone who would rather not drag: **Move tab to new
window**, and **Move tab to "…"** once per other open window. Each window is named by its active
tab, because that is the one thing about another window the user can see from here.

**The window's last tab**, in all three ways a tab can leave:

- **Closed** (`Ctrl+W`, ×, middle-click, **Close tab**) — the window closes, as its close button
  would close it; the last window of all hides to the tray or quits by the same rule. A pinned last
  tab asks first.
- **Moved into another window** (dragged there, or **Move tab to "…"**) — the tab arrives there and
  the source window **closes**: its only content is now somewhere else, and an empty window is not
  a state the app has.
- **Torn off to a new window** (dragged out, or `Ctrl+Alt+N`) — **refused out loud**, and the menu
  leaves the entry out. It would put the only tab in a new window and leave the old one empty: the
  whole gesture amounts to moving the window, which is not what was asked for.

Same tab, different answers, because it ends up in different places. Whether the torn-off case
should instead close the old window, as the move does, is an open decision.

The tab travels as the same thing it is stored as, so a tab that moves and a tab that comes back
after a restart are one tab arriving by two routes. Tearing off writes it to the new window's key
*before* asking for the window, so the window finds its tab on boot and nothing travels through an
event that could arrive before the window listening for it does; a window that fails to open gives
the tab straight back. Moving to an existing window removes it first and sends it second, taking
it back if the send fails, so a tab is never in two windows and a hand-over that fails leaves it
where it was.

## Saved tabs

Ruled by the user, 2027-01-02, on a mock. How it is built: [ADR 0023](../adr/0023-saved-tabs.md).

A **Saved Tab** is a named setup to reopen: the place, the view, both filter sets, the branch
direction, the Plan scope kind, the Steps card size, the Zen strips and the opened Habit histories.
Saved tabs are shared through the server with every device, are in the backups, and are never shown to
agents. Two may have the same name.

**Saving.** `Ctrl+D`, or **Save tab…** in the tab's right-click menu or the bookmark menu, opens a small
field with the tab's label filled in and selected. **Enter** saves, **Escape** cancels. The tab takes the
name and is from then on **linked** to the Saved Tab.

**A change shows once the server has it** (save, Update, rename, remove, reorder). Until then a message
says *Saving “X”…* (or *Removing*) and the row reads *Saving…*. If it is refused, or the connection is
lost, a message says *Not saved* and why, and nothing changes.

**The scope filter.** If the tab's Plan scope is the current day, week, month or season, the field
offers two choices: **Always the current week** (the default) and **Only 27 Dec – 2 Jan**. The first
opens on whatever week is current then, and moves to the next one by itself when the week turns (a day
turns at 02:00). Any other scope is fixed, and the field offers nothing.

**A linked tab** wears no mark while it matches what was saved. Once it differs it shows a **dot**, with
*Changed from “X”* as its tooltip. Its name, place, view and filters count; opened Habit histories,
selection, folds and pan do not. Changing something and changing it back takes the dot away. The Saved
Tab itself changes only when told to:

- **Update** (`Ctrl+D` on a linked tab) saves the tab's name and setup over it, with a toast, *Updated
  “X”*, that offers **Undo**. It is greyed in the menus while there is nothing to save; `Ctrl+D` then
  says *“X” is up to date*. A scope saved as fixed stays fixed while the tab is still on it.
- **Back to saved**, offered only once the tab differs, puts the tab back to what was saved.
- **Save as new…** makes another Saved Tab and links the tab to that one.

Closing a linked tab drops its changes without asking.

**The menu.** The bookmark button by the **+**, or `Ctrl+B`, opens it. The button is filled while the
open tab is linked. At the top are the actions for the open tab: **Save this tab**, or Update, Back to
saved and Save as new. Below are a search field and the list. A row shows its name, and beneath it
`place · view · preset`, and the scope if it has one. The search matches both lines; the first hit is
highlighted, only the arrows move the highlight, and **Enter** opens it. The mouse has a fainter hover of
its own, and a click opens the row clicked. An empty list reads *Nothing saved yet.*

- **Opening** one goes to the tab linked to it if this window has one, as it was left. Otherwise it
  opens a tab beside the open one.
- A row's **⋯** holds **Open in a new tab** (a second one, whatever is open), **Rename** and **Remove**.
- **Rename** changes only the name. Open tabs still called by the old name take the new one.
- **Remove** takes it off the list, with a toast that offers **Undo**. An open tab linked to it stays, as
  an ordinary tab.
- The order is the user's own: a row's **grip** drags it (or, with the grip focused, the up and down
  arrows move it), and a new one goes last. There is no grip while the list is searched. There are no folders.

**A deleted place.** A Saved Tab whose place was deleted is greyed and reads *Its place was deleted*.
Opening it says so and offers **Keep it** or **Remove from saved**. Undoing the delete revives it. One
whose place is archived opens normally.

**Another device updates it.** An open linked tab that still matched follows, keeping its opened Habit
histories. One that was changed here stays as it is and keeps its dot; its name follows if it still had
the old one. A device that was closed or offline does the same when it hears of it.

**Undo.** `Ctrl+Z` is for the board and never touches saved tabs; the toast's **Undo** is the way back. The
tab where Update was pressed keeps its changes, and its dot returns. If another device changed the
Saved Tab in the meantime, nothing is undone and a toast says so.

**With no connection**, saved tabs open from the copy on the device, and saving, renaming, removing and
reordering are refused as every write is.

## Pinned tabs

Ruled by the user, 2027-01-02. A pin belongs to the device: it is stored with the window's strip, and
other devices do not see it. Saving and pinning are independent of each other.

- **Pin tab** and **Unpin tab** are in the tab's right-click menu, and nowhere else on the desktop.
- Pinned tabs sit **first**, with a small gap after them. They show their full label, and a pin where the
  × would be. Pinning puts a tab last of the pinned ones; unpinning puts it first of the others. A new
  tab never opens among the pinned ones.
- **Dragging** reorders a tab within its own group. Across the boundary nothing moves.
- **Closing one asks first**, *Close the pinned tab “X”?*, however it is closed: `Ctrl+W`, middle-click
  or **Close tab**. Closing its **window** does not ask, and neither does moving the tab to another
  window, where it stays pinned.
