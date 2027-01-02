# Changelog

All notable changes to Arlesh are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).
Releases are cut by merging `dev` into `master`; entries for the next release collect under
`[Unreleased]`, and each numbered section below describes what changed for a user of that release.

---

## [Unreleased]

### Added
- **A warning when a change gets stuck while saving.** With a server, if a change has not finished
  after 15 seconds, a strip under the top bar says how many changes aren't saved yet and which one
  Arlesh is stuck on. **Show** lists them all, and **Restart**, like quitting while the strip is up,
  first lists what would be lost, with a way to copy the list. If the change finishes after all, the
  strip goes and a short notice says your changes are saved.

- **Copied nodes are marked, and shown from anywhere.** A copied node and everything beneath it get a
  dashed outline, without fading. The top bar of every tab and view shows how many were copied; click
  it to see them and go to one, or clear the copy with its × or `Escape`. Folded Habit history can't
  be copied, and you are told so.

- **You can see what is cut.** Cut nodes, and everything beneath them, are faded with a dashed
  outline in the Mindmap and the Steps View. While something is cut, a chip in the top bar of every
  view shows how many, with an × to cancel. Click it for their names, and click a name to go there.
  Escape now cancels a pending cut first, and deselects on the next press.

### Changed
- **The mouse no longer moves the highlight in searches and menus.** In Ctrl+O, Ctrl+F, the
  dependency picker (D), the Filter menu's searches, the dropdowns and the Steps View's add menu,
  only the arrow keys move the highlight, so a pointer resting over a list picks nothing. Hovering
  marks an option more faintly; a click still acts on the option clicked.

- **Flow items are marked as such.** A task, goal, commitment or wait inside a Flow now carries a
  little Flow icon above its own, or the Habit icon when the Flow is a Habit.

- **Pasting centres on the node you pasted onto.** For a cut and a copy, as a drop does. The zoom is
  kept, and a pan of your own keeps the Mindmap where you put it.

- **A pasted copy shows at once.** On a device connected to a server, the new nodes appear under
  their new parent as soon as you paste, marked as unfinished until they are saved.

- **Dragging a selected node moves the whole selection.** On the Mindmap, drag any selected node and
  all of them move to the new parent, as one step to undo, with a count on the drag showing how many.
  Whatever can't go there is left behind and named. Dragging a node that isn't selected still moves
  only that node. After a drop the view centres on the new parent.

- **An Overdue notification goes once the task is no longer Overdue.** Moving its due or Time Scope
  later, or removing it, takes the notification down on the phone and the desktop. If the task falls
  Overdue again you are told again. Changing only its Plan leaves it.

### Fixed
- **A copied Commitment stays archived.** Copying something that holds an archived Commitment gave a
  live Commitment in the copy. It is now archived, as an archived Task's copy is.

- **Refusals inside a Flow no longer contradict themselves.** Pasting, dragging or creating an
  ordinary node in a Flow could say a Task can't sit under a Task. It now says that a Flow holds only
  its own items.

- **Pasting a copy into itself no longer freezes the app.** A copied node pasted onto itself, or
  anywhere beneath it, was copied without end, and nothing you changed afterwards was saved. It is
  now copied once, as it stood before the paste.

- **Pasting a cut no longer takes seconds.** The Plan rules are now checked once for the whole
  paste or drag, not once for each node in it. With a server, pasted nodes also move as you paste,
  with the loading ring on them until the move is saved, and move back if it is refused.

- **Dragging a node no longer sticks to the pointer or drags the canvas with it.** On the desktop a
  drag could select text across the board, freeze, and then leave the node following the mouse.
  Escape now gives a drag up.

- **One notification for a task that is new and already Overdue.** A Habit occurrence that appears
  already Overdue, carrying a missed one, sends only the Overdue notification, on the phone and the
  desktop, and no "New task" follows. With Overdue notifications switched off you are told of it as
  a new task. The phone needs this version of the app.

## [1.3.1] — 2026-12-31

### Added
- **Buttons on the desktop's notifications.** On Linux, the laptop's notifications now have the
  phone's buttons: Done, Start and Skip on tasks, Approve and Request changes on reviews, Reply on
  questions and Unlock on the capacity lock, each with its result shown in the notification and an
  Undo. A Commitment whose window ends with no verdict now asks on the desktop too, with Kept,
  Broken and Ask later, and has its own switch; one whose window ended while Arlesh was closed is
  asked about when it starts. Settings → Notifications sets how long a result
  stays. Where the notification service has no text field for a reply, Reply and Request changes
  open a small window to type in. On Hyprland, opening a notification goes to Arlesh's workspace, and on DankMaterialShell the
  notification menu closes first.
  A question's or review's notification goes when it is closed anywhere, and a task's when it is set
  in progress or done. How long Ask later waits
  is set in Settings → Notifications on the desktop too (one hour by default).

### Changed
- **Notifications you have dealt with elsewhere go away.** On the phone and on the desktop: an
  agent's review or question once it is answered, released, archived or deleted; an Overdue or new
  Task once it is in progress, Doing or Done, or is skipped, archived or deleted; a Commitment once
  it has a verdict, or is archived or deleted; the capacity lock once nothing holds it. Pausing the
  Task or taking the verdict back does not bring them back. A reply still waiting to be sent from
  the phone stays, marked "Already answered". On the phone this needs the updated app and server.

- **Swiping an “In progress” notification snoozes it.** It comes back after a while if the Task is
  still in progress, instead of staying away. How long is a new setting on the phone, under
  Settings → Notifications (5 minutes to a day, one hour by default), and **Ask later** on a
  Commitment uses it too.

### Fixed
- **Task-in-progress notifications come back.** The phone's notifications for Tasks in progress
  no longer stay gone after a phone restart, an app update or a force stop: they return once the
  phone can reach the server, and after a force stop once the app is opened. It needs the server
  updated too.

## [1.3.0] — 2026-12-30

### Added
- **Buttons on the phone's notifications.** Act without opening the app: **Done**, **Start** and
  **Skip** on a Task; **Approve**, **Request changes** and **Reply** on an agent's review or
  question; **Unlock** on the capacity lock. What you
  press, an answer to an agent included, can be undone from the notification while its result shows
  (Unlock excepted): 3 seconds, or as long as you set in Settings → Notifications. An undone
  answer comes back staged. Buttons that speak to an agent ask you to unlock the
  phone first. A press that could not be sent says so and offers to try again.

  A Commitment with no verdict now notifies you when its window ends, with **Kept**, **Broken**
  and **Ask later**.

  Each Task you have in progress (the sub-task, where both it and its parent are) keeps a silent notification with **Done** and **Pause**, which
  goes when the Task stops being in progress. It needs a server and a phone app both at this
  version.

- **Delete in the List View's row menu.** Long-press or right-click a row to delete it, with the same
  confirmation and undo as the Delete key. Wait rows now have the menu too.

### Fixed
- **You can leave the long-press menu on a phone.** Tap anywhere outside it, or press Android's Back.
  The tap only closes the menu. Escape closes it too, and in the Mindmap dragging the node does.

### Removed
- **The flick up to edit is gone.** On a touchscreen, flicking up on a row or node no longer opens its
  editor, so it only scrolls. To edit, long-press and choose Edit.

## [1.2.1] — 2026-12-29

### Added
- **Tabs on the phone.** An icon after the top bar's title, with the number of tabs, opens a list of
  them: tap one to switch, close it, open a new one, hold it to rename it, or drag its
  handle to change the order. With several tabs the
  open one's name shows under the title. Swiping the bottom bars sideways goes to the next or
  previous tab, with the tabs side by side like one wide page under your finger, and swiping them up
  opens the list.

### Changed
- **A press settles sooner in Client mode.** When the server only confirms what the app already
  shows, the board is no longer worked out a second time, so the loading ring clears sooner and the
  next press has less to wait for. A status, verdict, release or other stamp now carries the moment
  you pressed, not the moment the server got to it. Update the server and the app to get both.

## [1.2.0] — 2026-12-29

### Added
- **Act on a search result from the phone.** In the node search, hold a result to edit it, swipe it
  left to see its card, or swipe it right to step its status, with the next status shown under the
  row as you swipe. Rows are taller, toasts sit at the bottom of the screen while the search is open,
  and the card fits the screen.

- **On Agent in the List View.** A new option beside Unblock, Expectations and Review lists every
  task an agent holds, including blocked and backlogged ones, and nothing else. It is in the preset
  dropdown and the phone's preset sheet, and `Alt+G` selects it (again to go back).

  **Show** on the agent status now opens a new tab: the whole board's List View on On Agent, Review
  or Expectations, as the line says. The tab you pressed it in stays as it was, and your On Agent
  filter and preset are no longer changed. If such a tab is already open you are taken to it. On a
  touch device, which has no tabs, the current view switches to that list instead.

- **About page.** Settings has a new last page, About, with the Arlesh logo and the version of the app
  installed on this device.

- **Act on a search result from Ctrl+O.** Alt+Enter does to the highlighted result what Enter does
  in the views and keeps the search open, showing the item's new state in a small card. Alt+E opens
  its editor over the search, and closing it brings you back. Alt+S shows it as a card that takes
  the same keys as a selected node: Enter, Alt+Enter, E, Ctrl+Z, the Task flags, P, D and more;
  Escape goes back to the search. Alt+S no longer starts the highlighted task: use Alt+Enter.

### Changed
- **The board loads faster, and a status press on a stored Task is much faster.** Loading the board no longer looks up each Task's, Goal's and wait's tags, or each Habit item's template, one row at a time; on a board of about 400 Tasks that is about 1000 fewer database statements per load, and a load is about a third faster on a phone. A click on the status glyph no longer loads and derives the whole board first, which was most of its cost: a Task with nothing beneath it is read from its own row, and one with sub-items or a wait from those alone.

- **Every change on a client shows at once.** In Client mode the app keeps the whole board in memory and makes each change there first, derived values included, then sends it to the server; a change the server refuses is taken back with one notice saying how many were not made. The board you last saw opens at once, read-only, while the app fetches the server's. The item you pressed changes first, without waiting for the rest of the board to be worked out. A small
  turning ring stays beside a node you changed until the server has answered.

- **What an archived Project or Domain holds is archived too.** It now reads as archived, as beneath a
  Task archived by hand, so it leaves Do, Review and the Zen View; the Archived pill's Include brings it
  back, and unarchiving restores it. A Task you are working on (In Progress or Doing) stays live, with
  everything beneath it, under an archived Project or beneath a hand archive alike.
  Unblock and Backlog now hide archived items as well, and the top bar stops counting archived Tasks
  as Review or On Agent.

- **New tabs start under Plan.** A new tab or window, and the Filter menu's Reset, now start on the
  Plan preset instead of All. Tabs you already have stay on the preset they were on.

- **New Tasks and notes get a short id that does not look like the last one.** Everything made since 1.1.0 has an id that starts with its creation time, so its short id was 8 to 12 characters long and looked like its neighbours' (`01a23d9b4`). A new node's short id is now taken from the end of its id and is usually three characters (`388`). Older nodes keep the short id they had. An agent can name a node by the start or the end of its id: either resolves, and a text that fits two nodes is refused as ambiguous.

- **Claude Code sessions attach by themselves only when they have something to claim.** The Arlesh plugin attaches at session start when `ARLESH_CLAIM` is set or the session already has a token; any other session stays unattached instead of leaving an agent behind, and is told how to attach when it needs the board.

### Fixed
- **A backup no longer puts the server's recent changes at risk.** After serving a backup, the
  server lost the lock on its database: another program opening the database directly could then
  delete the file the server was still writing to, and a restart lost those changes. Upgrade the
  server to be protected.

- **Last synced is the last time the board was known current.** In Client mode it now moves as
  changes arrive and while a quiet server confirms there is nothing new, not only when the whole board
  is loaded.

- **Reordering beside a Habit.** Moving an item with Alt+Up or Alt+Down now takes it past a Habit's
  occurrences to the next ordinary item, instead of changing places with one of them.

- **The highlighted search result shows in the light theme.** The row the keyboard or the pointer is on
  in the Ctrl+O search, and in the Filter menu, was all but invisible there.

- **Every question notifies.** A second question or review an agent raises on a Task that is already
  waiting for your answer now sends its own notification, on the desktop and on the phone.

- **Agent capacity changes show without a restart.** When connected to a server, a Task blocked
  because its agent hit a usage limit now becomes blocked, and unblocked again, on the desktop and
  the phone as the limit is reached, lifted or reset. A reset is also kept in the server's time
  zone, so it no longer lifts early or late.

- **A desktop notification no longer stops live updates (Linux).** When connected to a server,
  showing a notification could cut the live connection, so changes made elsewhere arrived only once
  a minute until Arlesh was restarted. The live connection now also comes back by itself if it
  fails for any other reason.

- **Habit history folds when Habits share a parent.** Several Habits under one item no longer
  spread their past iterations out side by side: each folds into its own collapsed node, and its
  open and owed iterations sit next to it.

- **Archived Habits no longer appear.** After **Archive & new**, the old Habit's current occurrence kept showing beside the new one. The old Habit is now archived: it and every occurrence of it that isn't done read Archived, so Plan, Start and Do leave them out; done ones stay in its history, and one undo brings it all back. A Habit's editor also has the **Archived** switch under Advanced: switch it on to put a Habit away, such as one split before this change, and off to bring it back.
  A child added to a Habit occurrence you archived by hand now leaves Plan with it, too.

- **Agents that never claimed are cleaned up.** An agent that holds no Claim and has not been seen for 7 days is removed on its own; one holding a Claim, active or paused, never is. A subagent's leftover is now finished even if its session was given a second agent.

- **A session that attaches again is the same agent.** Attaching with a new PIN from a session that already has an agent now gives you that agent back (new token, same name), instead of a second `name-2` that could not take the Claim.

## [1.1.0] — 2026-11-22

### Added
- **Stage answers, then send them together.** An agent's question now has **Stage** and **Send** beside its answer field. Stage writes your answer down without sending it (press it again to unstage and edit); `Ctrl+Enter` stages, and `Ctrl+Enter` again in the staged field sends. **Send** sends every staged answer on the board at once, so an agent that asked three questions is woken once, with all three answered, instead of acting on the first while you write the rest. A review works the same way: Approve, Approve and merge and Request changes now only choose your verdict, and Stage and Send follow. Staged answers are saved on the server and show on your other devices, and the agent sees nothing of them until you send. While anything is staged the top bar's agent status shows a staged icon, and its menu gains a Send line (and the phone's command palette has a Send entry); a Task is marked staged once all its open questions are. If an answer's question was answered or removed meanwhile, the rest are sent and a message says which was skipped. One `Ctrl+Z` takes a whole sent batch back and stages the answers again.
  Answer fields have keys of their own: `Alt+Y` / `Alt+N` choose a review's verdict, `Alt+Down` / `Alt+Up` move between answer fields, `Escape` leaves a field back to the view, `Q` in the List and Zen Views jumps to the next answer waiting for you, `Shift+Q` to the next staged one, and `Ctrl+Shift+Enter` in a staged field unstages it, keeping the text.

- **Review option in the List View.** The preset dropdown (and the phone's preset sheet) ends with Review, also on `Alt+E` (a second press clears it; `Alt+W` now selects Expectations, and clears it the same way): it lists every Task that is waiting on your answer or review, even one that is blocked, set aside in the Backlog or planned for later. A sub-item shows only if it is in Review itself. Like Unblock and Expectations it applies to the List View only, and the Mindmap keeps its preset. `Ctrl+F` filter search now lists Under and Depends on after every other group.

- **Desktop notifications.** While Arlesh is running, in the tray too, your system shows a notification when an agent asks you a question, a task becomes overdue, a task is generated, or the agent capacity lock is set or cleared: the same events and defaults as the phone, in Standalone and in Client mode. Settings → Notifications has a switch for each event, kept on this device. What was already true when the app started is not announced, and neither are tasks that your own changes made overdue or generated. Clicking a notification does not open its task, because the desktop's notification service gives the app no click.

### Changed
- **Phone notifications show the Arlesh logo.** The small icon in the status bar and the notification shade is now the Arlesh mark, the same as the desktop tray icon, instead of a star in a circle.

- **Phone: roomier answer and note fields, icon buttons.** On a touchscreen an agent's question or review shows a note field two lines tall that grows as you type, with a hint that no longer mentions keyboard shortcuts, and it no longer runs past the edge of its card. The verdict (approve, request changes), Stage and Send are four icon buttons on one line, each still 44 px to tap.

- **A question's notification opens the Review list.** Clicking an agent's question or review notification on the desktop (Linux) brings Arlesh to the front and shows a List tab on the Review preset with that Task selected and that question's answer box focused; an already-open Review tab is reused. Tapping it on the phone replaces the current view with the Review list, the Task selected and the question scrolled into view (the keyboard does not open). If the question is already answered, the list still opens.

- **No notifications for what you do yourself.** Locking an account by hand in Settings → Agents, pressing Ctrl+Z to reopen a question or review you had released, and every other change you make on the desktop or on the phone, now notify nobody: no desktop notification on any computer and no push to the phone. Only what agents do, and what time does (a Task becoming overdue, a task being generated), notifies. When an agent's change and yours land together, you are still notified.

- **Settings → Agents groups agents by account.** The separate Accounts section is gone. Each account's agents sit under a header with its lock switch and its limits, written like `Five Hours: 8% (4h left) · Week: 20% (2d left)`. When only one account is in use there is no header: the switch and the limits sit beside the "Agents" title. The agent rows no longer repeat the usage lines.

- **The Claude Code plugin is now called `arlesh`.** It was `arlesh-notify`, but it also attaches your session and its subagents to Arlesh, so the name now says so. Install it with `/plugin install arlesh --marketplace jan-oko/Arlesh`. An installed `arlesh-notify` is not renamed in place: uninstall it and install `arlesh`. Behaviour is unchanged, but the new plugin starts with an empty store, so a session attaches again with a PIN.

- **Every node's id is a UUID.** Rows used to be numbered by the database; they are now stored under a UUID, which is what lets a client name a row before the server has seen it. Every existing node keeps the id it always showed as `full_id`, so links, short ids you have written down and the ids agents hold still work (a short id that once needed a fourth character to avoid a row number may now read three; the longer one still resolves). Row numbers are gone: the MCP and the HTTP API refuse a JSON number where an id goes, and read an id only as a prefix (3 or more characters) of a UUID. Every create route, the MCP's `arlesh_tasks.create`, `arlesh_infos.create` and `arlesh_waits` take an optional `id` (a UUID a client chose); without one the server makes a UUIDv7. A Habit occurrence's id changes once, because it is the hash of a key that spells the ids of the rows it is drawn from; what you recorded on an occurrence is kept. The HTTP `api_version` is 2: an app and a server on different sides of this change refuse each other's writes until both are updated. Opening an existing database migrates it once on first start.

- **Agents list waits cheaply and Task writes answer briefly.** `arlesh_waits` has a `list` operation: the pending waits (or released ones, or both), optionally only those beneath a project, domain, goal or Task, or only the questions, each as a short row (ids, title, status, and the Task it hangs under) with the note and answer left to `get`. The snapshot now sends pending waits before released ones. `arlesh_tasks` writes (create, update, set status, move, archive, unarchive) and `arlesh_waits` writes now answer with the ids, title and status instead of the whole brief or note; `verbose: true` brings the full answer back.

### Fixed
- **Phone: Send, Stage and the review verdict buttons answer a tap again.** Tapping Send on an agent's answer field in the List View or the Zen view did nothing and left the keyboard up, because the row took the tap as its own gesture. Send, Stage and the Approve / Request changes switch now receive the tap.

- **No notification for a change you made yourself.** The Claude Code plugin no longer wakes a session, or a subagent, to say that a wait it released itself was released. A wait released by the user, another agent or another subagent still notifies as before.

- **A review you answer now wakes the agent that raised it, and a notification is no longer lost to a turn you stop.** The `arlesh` plugin did not watch reviews at all, so answering one never notified; and a notification that arrived while the agent was mid-turn could be discarded when you interrupted that turn. It now watches reviews like questions and holds a notification until the turn is over.

- **A wait's notification is no longer lost when the session cannot take it at once.** A wait released while a turn was running, especially one you then interrupted, could go unannounced for good. The `arlesh` plugin now keeps every change it owes the session until the notification has actually entered, and tries again on later polls, when a turn completes and at session start. If it finally gives up after 20 tries, it says so in the transcript.

  The plugin also no longer polls the server in a tight loop. After a server restart, a poll the server answered at once could repeat about a hundred times a minute; the server now holds a poll that resumes from revision 0 like any other, and the plugin waits at least five seconds between polls however fast the server answers.

## [1.0.0] — 2026-11-14

### Added
- **Phone layout and the Android app.** A signed Android app (`arlesh-android-arm64.apk`, on the release page) connects to your `arlesh-server` and opens straight to **Connect to a server**; it holds no connection in the background and reconnects when you come back. Below 700 px wide, or on any touch-only screen, Arlesh lays itself out for a phone: views on a bottom bar (Zen, List, Plan, Steps, Map), the preset as a chip in the top bar, a ☰ menu for Filter, Plan scope, Settings and Help, and sheets instead of popovers; List rows take two lines with their path headers pinned. An action bar offers what the selection most needs (the status cycle, a child, Plan, a dependency, Check done, Archive; a Commitment's verdict), and More opens a palette of every command that can act now. Back closes a sheet or steps out of a node, and at the main view asks "Quit Arlesh?". While the server is unreachable or on another version, the write controls are greyed out.

- **Touch gestures.** A tap selects, a double-tap enters the node (or opens its editor when nothing is beneath it), a long-press opens its quick action menu, and a flick up opens its editor. Swipe a row right to cycle its status, a Commitment's verdict or release a wait, and left to set it Started; tapping a status icon steps it. Two fingers sideways change the preset, a pinch zooms the Mindmap and Steps View, and a three-finger tap toggles full screen. Long-press Child to choose the new child's kind. The cheat sheet lists the gestures on a touchscreen.

- **Phone views.** The Plan View stacks its panes in even halves, moves cards with a swipe animation (swipe a card either way to plan it or to put it back), splits the planned pane by subscope (tabs or stacked, chosen in Settings → Plan) and takes a drag onto a subscope tile; Zen and Steps cards fill the screen and share its height, and nothing is cut short in Zen. In portrait the top bar reads "Arlesh" at the root and `‹ current node` inside a subtree. Settings → General chooses the Android system bars: Standard, Edge-to-edge or Immersive, in normal display and in full screen, which hides the bottom bars and leaves a free square for Open (tap) and the command palette (long-press).

- **Use Arlesh against a server.** The app can run as a client of `arlesh-server`, so one board is shared between devices: choose **This device only** or **Connect to a server** (Settings → Server, address plus token, **Test**, **Connect and restart**; the token is kept in your keychain). The top bar shows **This device** or **Server** on the desktop, changes from other devices appear on their own, and if the server goes away the last board stays on screen read-only under a banner saying when it last synced (or which side to update when the versions differ). Undo is per device. People and the knowledge base are not available while connected, and the app's own MCP endpoint is off: agents connect to the server's. Your local board is left as it is and comes back when you switch to **This device only**.

- **Pair a device with a PIN.** Enter the server's address and a name for the device and tap Connect: it shows a six-digit PIN. Approve it with `arlesh-server pin approve <pin>` or in Settings → Devices → Approve a device on a connected device. A PIN works once for ten minutes, and five wrong guesses cancel it. Settings → Devices lists devices with when each was last seen and revokes any but your own.

- **`arlesh-server`, the Python package and the container image.** The Python package `arlesh` opens your database and runs the app's own logic on it: read the whole board, create, edit, move and delete nodes, and call the scope, lifecycle and Habit rules; it opens read-only unless given a client name and refuses to write while the app is open unless forced. `pip install 'arlesh[server]'` adds `arlesh-server`, which serves the board over HTTP (with MCP at `/mcp`), per-device tokens (`arlesh-server token add <name>`, kept in the database), `--host`, `--tls-cert` / `--tls-key` for HTTPS, `ARLESH_DATABASE_URL` or `--db`, `/health`, and a live change stream. Every release publishes `ghcr.io/jan-oko/arlesh-server` (amd64 and arm64, non-root, database on a `/data` volume) and wheels for Linux x86_64 and aarch64. `Arlesh(backend=arlesh.HttpBackend(url, token=token))` lets a script talk to a server, `board.changes()` follows it, and `arlesh.pairing` turns a PIN into a token.

- **`GET /backup` on the server.** With `ARLESH_BACKUP_TOKEN` set, the server streams a consistent snapshot of its database as `arlesh-YYYY-MM-DD.db` to `Authorization: Bearer <that token>`. Device tokens do not open it, and without the variable the route does not exist.

- **Downloadable builds for Linux and Windows.** Every commit to master publishes builds to the rolling *latest* pre-release, and each `vX.Y.Z` tag gets a release of its own: an AppImage and a tarball for Linux, an unsigned per-user setup `.exe` and an `.msi` for Windows (the first run shows SmartScreen's warning; data lives in `%APPDATA%\com.atai.arlesh`, and the tray works as on Linux).

- **An MCP server, so Claude and other agents can work with your board.** While Arlesh runs it serves MCP at `http://127.0.0.1:4747/mcp` (port set in Settings → Agents or by `ARLESH_MCP_PORT`). An agent sees only the **MCP roots** you add there, never private nodes, and can read the board in pages with the app's filters, create Tasks (always Agentic), and edit, move, archive and set the status of Agentic Tasks, leave Info notes and raise waits and questions. A status change is a compare-and-set, nothing is deleted, and its writes never enter your undo stack. A Task's Info notes come back with it.

- **Agentic tasks: work an agent can take.** Mark a Task **Agentic** (**A**, or Inherit / Agentic / Not agentic in its editor's Advanced section); the flag passes down the branch. It carries a brief it does not inherit (priority MW/A/B/C, Spec, Design, Acceptance, Notes) and cannot be started without a Spec. Statuses are **To Do**, **On Agent**, **Review**, **Doing** and **Done**; **Enter** cycles Review → Doing → Done → To Do and takes an On Agent task over, and **Alt+Enter** hands a Doing task back. On Agent work is hidden from Start, Do and Zen unless the **On Agent** pill is on. An agent's question puts its Task in Review, even one still To Do (an agent can ask before claiming, to say a Spec is missing); you answer on the card or in the editor (**Ctrl+Enter** sends) and the agent's own waits are not drawn as nodes. The Task editor shows the short id agents use, with a Copy button.

- **Agentic reviews.** An agent hands finished work back with a review: a summary, links and a list of things to try by hand. You answer with Approve (your word to merge the PR when there is one) or Request changes and a note, and the Task goes back to On Agent.

- **Agents, Claims and capacity per account.** An MCP session attaches as an agent with a one-time PIN (from Settings → Agents, or automatically with the `arlesh-notify` mod) and sees only the subtree it claims; no two agents hold overlapping active Claims, and a Claim lasts until released and can be paused so another agent takes the subtree. When an account's plan limit is used up only its agents' claimed work reads blocked, until the reset. Agents can be locked by hand, singly or per account; changes in Settings → Agents are undoable. A bot head in the top bar shows when agents need watching (a question waiting for you, an agent waiting on something else, work on an agent) with counts and a menu, and a padlock shows when any agent is at capacity (*Show agent status in the top bar* turns it off). On a server, MCP sessions use one connect token (`arlesh-server connect-token issue`).

- **Subagents as child agents.** With the `arlesh-notify` mod, a subagent of an attached Claude Code session is listed under its agent in Settings → Agents (folded until you open it). It claims the Task its brief names, only inside the session's Claim, and a refused subagent is told why; the child shares its parent's account, so it has no Lock of its own. It is paused when it stops and removed when its Task is Done or its parent agent is removed (Ctrl+Z brings it back paused). Write `[arlesh:<task id>]` in an Agent call and the subagent starts already holding that Task. The mod also re-attaches a session after a server restart and pauses its own Claim when it ends so a new session can take the subtree.

- **Agents are told when a wait changes, and phones are notified.** The MCP endpoint streams `/events/expectations`, and `arlesh_waits` gains `watch` and `get_many`; the new `arlesh-notify` Claude Code plugin (`plugins/arlesh-notify/`) wakes the session with a short "Arlesh notification" when a wait is released, so an agent can end its turn after asking a question; without it nothing changes, and if Arlesh cannot be reached the plugin retries with a growing pause up to 30 seconds and says so once. With `ARLESH_FCM_CREDENTIALS_FILE` set, the server sends Firebase push notifications to paired phones when an agent asks a question, a Task becomes Overdue, a task is generated or an agent is locked; the Android app shows them, one channel per event, and tapping opens the Task.

- **Help, with the concept map.** A Help view (**F1**, Settings, or the ☰ menu) shows how Arlesh fits together: the model map, each concept's card and the derivation graph, where hovering or focusing a box shows what it reads and clicking pins its card.

- **Commitments: things you keep rather than do.** "Asleep by 23:00", "no social media today". A **Commitment** (**Shift+C**, which opens its editor and says if no window is in reach) lives anywhere a Task can, holds Tasks and other Commitments, and must have a window. Instead of a status it has a **Verdict** (Unresolved, Kept, Broken) that only you set: **Enter** cycles it, **X** records Broken. On the Mindmap it draws as a shield (hollow while unjudged, solid once judged, split when broken, struck through when time to judge ran out); the List View draws commitments in a band or as rows, chosen in Settings, and can filter by Verdict. All shows every commitment, Plan, Start and Do only the unjudged. A **Verdict Window** says how long after its window closes you can still answer; then it archives Unresolved. A Flow's Instance Type can be Commitment, and unanswered repetitions archive unresolved rather than missed.

- **Expectations and asynchronous Tasks.** An **Expectation** (**Shift+E**) is a wait on something outside your action; it carries a Time Scope, tags and notes, is Pending until you release it (**Enter** or a click on its icon), and a Task depending on it reads blocked. **Check every** (minutes to seasons) puts a "Check: …" Task under the wait each time a check falls due, and completing it schedules the next; the prefix is set in Settings → Expectations. A released wait archives once its window has passed, or at once if it has none. **Alt+E** lists pending waits in the List View, and under Start a wait with checks still shows unless *Start hides waits that have checks* is on. A Task marked **Asynchronous** (**W**, or in its editor; not passed down to subtasks) starts a wait when done: its editor offers a title, tags, Time Scope and Check every for it, **E** on the wait edits it, and **Shift+W** opens the editor at that section. A delegated Task wears a paper-plane badge ("Delegated to Tuli") and carries a wait named for who is to finish it, released when the task is done; a **Delegated** pill decides where it shows.

- **Started, Compound and Due.** A Task can be **Started** (work begun and put down): **Alt+Enter** sets a To Do or Done task Started and pauses / resumes an In Progress one, and Plan and Start show Started tasks while Do and Zen do not (two settings change that). **V** makes a Task **Compound**: its status follows the work beneath it (Done when every sub-item is, In Progress when any is, Started when any has begun), it is blocked when every open sub-item is, and setting it by hand is refused. A Task can carry a **Due** (without one, a Keep Overdue Task's Time Scope is its Due); past it an unfinished Task is **Overdue**, even inside an open window, shown with an amber border in every view, and can be planned past its Time Scope. A Done Task's editor shows when it was done and lets you set it back.

- **Interval Habits, cooldowns and a Habit's history.** An **Interval** Habit has one open occurrence at a time and the next starts the Gap after you finish it; a Window Habit can take a **Cooldown**. A run of passed iterations folds into one node with its tally ("Journal: 14 passed · 9 done, 5 missed"); **Ctrl+/** opens it into years, seasons, months and weeks, and *Collapse habit history after* in Settings → General (default 3) sets how many passed iterations it takes. A Flow or Habit template's steps carry the fields of their kind (tags, block reasons and, for a Task, Backlog, Asynchronous, Agentic and Compound), can be Commitment or wait items, and a cycle can be marked **Planned** to plan each occurrence into its own window; changing a step's cycles so that recorded occurrences would be dropped asks first.

- **Plan View, Steps View, Zen View and Plan scope.** The **Plan View** (**Ctrl+P**) fills one scope at a time: candidates (unplanned work, or work planned one scope up) on the left, what the scope holds on the right, split by subscope; moving a card across sets its Plan, moving it back puts it one rung up, several cards move at once, and a move that breaks a containment rule is refused with the rule named. The **Steps View** (**Ctrl+S**) shows the node you stand on as a header card and its children as cards (arrows move, **Enter** steps in, **Shift+Esc** climbs out, **E** edits, **Space** cycles status, a wide Step turns to pages). The **Zen View** (**Ctrl+J**) shows the Tasks you hold In Progress as a grid that fills the window, Review cards for agent questions first, with strips for unjudged Commitments and open Expectations on people; delegated Tasks are left out, and Settings → Zen chooses the card details. Under the Plan preset the top bar offers a **Plan scope** for the Mindmap, List and Steps Views.

- **Planning and Backlog.** Subtasks inherit their parent's Plan, a Plan of its own must sit inside it, and narrowing a parent's Plan asks whether to clamp, clear or cancel. **P** opens the Scope Picker at the selected Task and **D** a dependency search, in every view; every scope picker works from the keyboard. **Backlog** (**B**) is a deliberate "not now" that leaves Plan and Start; **Alt+B** shows only backlogged work.

- **Archive by hand.** Archive a Task, Commitment or Domain from its context menu or its editor's Advanced section; the branch leaves Plan, Start and Do, and **Unarchive** brings it back as it was, in one **Ctrl+Z**.

- **Filter additions.** **Ctrl+F** adds filters from the keyboard (type a value, **Enter** adds it as All, **Shift+Enter** as Any, **Alt+Enter** as Not). New pills: Agentic, Asynchronous, Private, Delegated and On Agent. The List View can show or hide Tasks, Commitments and Expectations rows, and the Filter button wears a dot when a filter is set that no chip shows.

- **List View additions.** **Ctrl+O** searches every node and enters the one you pick (**Alt+S** there sets it In Progress); **Shift+Enter** creates a sibling Task and **Tab** a child; **Delete** removes the selected row; **J** / **K** scroll; **Alt+U** selects Unblock. Review, Overdue and Asynchronous sections can sit at the top.

- **Create a node of a given kind with Shift and its initial.** On the Mindmap and in the Steps View, **Shift+D**, **P**, **G**, **T**, **C**, **I**, **E**, **F** and **H** create a Domain, Project, Goal, Task, Commitment, Info, Expectation, Flow or Habit under the selection (Commitment, Flow and Habit open their editor first, **Shift+H** with Repeating on); where the kind cannot live, a notice says where it can. Inside a Flow template the same keys create flow items.

- **Settings modal, cheat sheet and tabs.** The gear opens a settings modal with a page per area, reachable from any view. **Ctrl+Shift+/** opens a searchable cheat sheet of every shortcut. Several places on the board can be open as **tabs** (**Ctrl+T**, **Ctrl+W**, **Ctrl+1–9**; drag to reorder, right-click → **Rename tab**), each remembering its view and filters and restored on reopen; **F11** hides the tab strip and top bar.

- **Several windows and the system tray.** Closing hides Arlesh to the tray (so the MCP endpoint keeps answering) unless *Close to tray* is off. Drag a tab out for a window of its own, or use **Ctrl+N** / **Ctrl+Alt+N**; windows come back at their size and position on reopen.

- **Undo and redo.** **Ctrl+Z** reverses the last thing you did to the board and **Ctrl+Shift+Z** or **Ctrl+Y** redoes it, in every view, one gesture per step, with a notice naming it. Undo does not cover filters, presets or navigation, never reverses an agent's or a script's changes, and starts empty each session.

### Changed
- **A parent reads the work under it.** A Task with sub-tasks shows Started or In Progress as soon as work beneath it has begun, and never reads lower than its sub-items say; the editor greys out statuses it cannot hold. A Task cannot be set Done while anything under it is open, including backlogged sub-tasks, pending waits and unresolved Commitments (the press, the editor and the MCP all refuse and say what is left). A Compound Task also reads On Agent or Review from its Agentic sub-tasks, and Zen leaves out a parent that reads In Progress only from its sub-tasks.

- **Start shows what you can begin now.** Overdue items stay, Missed ones drop out, work whose Time Scope or Plan has not begun is hidden, a blocked task no longer hides a subtask it depends on, and anything archived stays out of Start, Do and Zen unless Archived is on Include.

- **Views are switched from a dropdown, each with its own chord.** **Ctrl+M** Mindmap, **Ctrl+L** List, **Ctrl+P** Plan, **Ctrl+S** Steps, **Ctrl+J** Zen; **Alt+L** no longer switches views. Tab-level shortcuts (leaving a subtree, **Ctrl+O**, the filter menu) work in every view, and **Tab** always creates a Task.

- **NSFW is now Private, and the Work filter is Private Mode, turned around.** Private nodes stay hidden until you turn **Private Mode** on in the Filter menu; if the Work toggle was off, your marked nodes are now hidden until you switch it on.

- **A breadcrumb in the top bar replaces the back buttons**, showing the whole path inside a subtree; click any step to go there. **Ctrl+O** and **Ctrl+F** no longer offer archived nodes unless *Include archived nodes in search* is on.

- **A denser Filter menu.** Each dimension is one labelled row, the Archived and Backlog pills are out of "Advanced" and work in the List View, adding defaults to All, and the List View's Antecedent filter is now **Under** and Dependency is **Depends on**.

- **List View rows say where they live.** A run of rows sharing a location is topped by a path header (click a segment to enter it), subtasks indent under a parent on screen, rows are washed in their aspect's colour, and the **Show goals** toggle and the List View's toolbar are gone.

- **Habit occurrences are ordinary Tasks, Goals and Commitments.** **E** opens an occurrence's editor and what you save changes that occurrence only; you can plan, backlog, flag and tag it, give it dependencies, and hang Tasks, Goals, Commitments, Expectations and Infos under it, which archive with it. Occurrences can be Overdue and take a Due. Marking one done with unfinished work asks first, deleting one archives that repetition, and moving, retyping or copying one is refused with a reason. A Habit keeps a **Clock** instead of a Consumption: Window (with Archive, Owed or Overdue for a missed one) or Interval; existing Habits map as closely as they can.

- **The day turns over at 02:00, not midnight, and so do the week, month and season.** At 00:30 you are still in the previous date's day.

- **The board loads faster, and edits show at once.** The Mindmap loads in one request, and opening it no longer writes to it. Creating, renaming, saving an editor, changing a status and planning put the change on screen the moment you ask, with a faint pulse until it is confirmed; a refusal takes it back with a note saying why. Against a server only the changed nodes are sent, time alone moves the board (a Task that goes Overdue appears within a minute), and a phone that dropped off the network is caught up.

- **A server keeps your time zone.** `ARLESH_TIME_ZONE` (or `--time-zone`) takes an IANA name such as `Europe/Berlin`; "Today", the parts of the day, Overdue and Missed are judged in it. Unset, the machine's zone is used; an invalid name stops the server from starting.

- **Copy and paste carry more, and say what they could not.** Copying brings every Flow, Commitment and wait in the subtree; a Flow can be copied on its own, with its items, cycles and Recurrence, and a copied Habit starts with no completions. When something cannot be pasted the toast gives a sentence per reason and everything legal is still pasted. **Ctrl+C** then **Ctrl+V** no longer moves the original.

- **Overdue is marked by an amber border alone.** The red exclamation badge and the crossed-out clock of 0.3.0 are gone: a Missed or Completed item shows the archive box instead.

- **The delete confirmation opens with Delete focused**, so deleting is Delete, then Enter; **Tab** moves between Delete and Cancel.

### Fixed
- **Deleting a Project that holds a sub-Project no longer fails.** Deleting a Project or Domain with a Project, Domain or Tag inside it was refused with a database error; it now deletes the whole subtree in one step.

- **Habit occurrences follow their own windows.** An item with a Cycle Scope ("Morning", "Tuesday") was live for its whole repetition; each occurrence now has its own window and lapses when it ends. "Archive & new" archives the old Habit, which used to keep recurring beside the new one.

- **Habits no longer lose their iterations at startup.** The database now uses SQLite's write-ahead log, so it is three files (`arlesh.db`, `arlesh.db-wal`, `arlesh.db-shm`): back up all three, or close the app first.

- **Emptying a field empties it.** Clearing a Time Scope, on-exit choice, Plan, delegate, a note's details, or a Flow's Duration, Phase window or root Cycle Plan kept the old value; if something you cleared came back, clear it again.

- **Moving a Flow moves the Flow, and not one of your Domains.** Cutting and pasting or dragging a Flow moved whichever Domain, Project or Tag shared its database number; if one of yours wandered, this is why. A Flow's **Target Node** is now optional and defaults to where the Flow lives (existing Flows that only targeted their own parent are converted, so nothing moves), and clearing it with **×** saves.

- **Scope pickers and Flows.** The picker opens on the scope you already have, and Apply without picking keeps it. A Flow's target list no longer offers Habit repetitions, and starting a Flow that mixes Goals and Tasks keeps their order. Convert to Flow no longer leaves block reasons and notes behind, and Escape closes its dialog.

- **List View and filter fixes.** The List View hides what is inside an archived Project or Domain when Archived is on Exclude, Unblock no longer comes back empty under Start, and narrowing a Time Scope from the List View no longer hangs. What you are working on stays, dimmed, when an edit stops it matching the filter, and an open dropdown no longer moves the board behind it.

- **Projects, Tags and Flows.** Setting a Project to Achieved or Frozen works, filtering by Active finds Projects never given a status, a Tag can hold Info notes, and marking a Flow or a flow step Private now sticks.

- **A gesture that cannot act says so.** **Delete**, **Shift+Enter** and **Ctrl+Shift+Enter** on an Aspect explain that Aspects are fixed, backend refusals are shown with their reason, and a Mindmap notice about an off-screen node still shows.

- **Shortcuts.** View shortcuts no longer go dead until you switch views after a modal or rename leaves the screen, and a shortcut needs exactly the modifiers it names (**Ctrl+E** no longer opens the editor, **Shift+Tab** no longer creates a child).

### Removed
- **Changing a node's type.** **Ctrl+↑** / **Ctrl+↓** and the context menu's **Set type** are gone; create the new node and move or delete the old one.

- **The List View's Parent filter and the parent label on each row.** The path header names the branch and the **Under** filter covers what Parent asked.

- **Hebrew as an interface language.** The app is English-only and the Language setting is gone. Titles you write in Hebrew still render right-to-left, and status badges always sit along a node's left edge.

## [0.3.0] — 2026-09-10

### Added
- **Mindmap: a vertical layout mode**, toggled by a new **Vertical layout** switch in the settings popover (Mindmap only) and persisted with the rest of the view state. Branches grow down and up from the root instead of right and left — the same balanced split, rotated: the first ⌈n/2⌉ of the root's children go below it, the rest above. Arrow-key navigation follows the orientation, so the branch axis (↑/↓ when vertical) always moves between parent and children and the other axis (←/→ when vertical) always moves between siblings; **Shift+←/→** likewise takes over sibling range-selection. Edges curve from the tops and bottoms of the node boxes, and drag-and-drop drop placeholders line up along the matching axis. Flipping the switch pans the canvas to keep the selected node — or the display root, with nothing selected — in view.
- **Mindmap: arrow keys pan the canvas view when no node is focused**, instead of doing nothing. With a node selected, arrows keep navigating/reordering/extending the selection as before; only the no-selection case now pans.
- **Light mode**, toggled with a new **Light mode** switch in the settings popover (next to the language toggle). Persists across reloads (defaults to dark) and applies app-wide — top bar, popovers, modals, and the Mindmap canvas/nodes all get light equivalents, via a `data-theme="light"` attribute on the document root and a matching override block in `tokens.css`.
- **Mindmap filter: an Archived tri-state pill**, tucked in a collapsible **Advanced** disclosure (Mindmap only, collapsed by default, auto-opens when engaged) in the filter popover. Cycles **Inactive → Include → Exclude** on click, overriding the status preset's handling of anything whose effective Archival is Archived (Archived-status Goals/Projects, and any scoped Task/Goal whose Resolution is Completed or Missed — the states that share the status row's archive-box badge) independently of achieved/frozen, which stay governed by the preset alone. Inactive (default) defers to the active preset; Include force-shows archived items even under Plan/Start; Exclude force-hides them even under All, hard-hiding the whole subtree so an archived item can't linger visible merely as the ancestor of an unrelated, ordinarily-visible sibling. No effect under Do. Backed by a new `archivedMode` field on the persisted `FilterState`.
- **Effective Archival**: a scoped Task/Goal whose window has fully passed is now archived regardless of whether it was ever finished — previously a resolved item (Done/Achieved) was permanently exempt, even once its window had long passed. Replaces the old single Overdue/Lapsed lifecycle with three independent derived axes: **Timing** (Pending/Active/Lapsed — window position alone, regardless of completion), **Resolution** (Completed/Missed/Overdue — only once Lapsed), and **Archival** (Live/Frozen/Archived — the effective, displayed state; Tasks are always fully derived from Resolution, Goals/Projects keep their own manually-set status, but a Completed/Missed Resolution unconditionally forces it to Archived). When that overrides a manually-set **Frozen** Goal/Project, the status-row archive badge now shows a distinct **conflict** tint and tooltip. Virtual Habit instances (and their per-item children) archive together as a unit once their iteration's window passes, rather than a completed sibling item keeping an otherwise-archived occurrence visible. **Plan** now also hides anything whose effective Archival is Archived by default (not just via the pill's explicit Exclude) — this closes the gap for a Task, or a Goal whose stored status doesn't itself say achieved/frozen/archived, that a forced Resolution archived anyway.
- **List View**: a new compact-card task list, alongside the Mindmap — switch between them with the top-bar tabs or **Alt+L**. Each task row shows its status (click to cycle To Do → In Progress → Done, or advance a Habit instance), title (click opens the editor), the same status badges as the Mindmap node, and clickable **parent**/**tag** labels that add themselves as a filter. Goals can optionally show as group headers above their tasks (off by default). List View shares the Mindmap's status preset, tag filters, and Info/Flow/Work toggles, adds its own **Unblock** preset (every blocked task), and gains seven new filter dimensions — **Parent, Dependency, Task status, Goal status, Project status, Scope state, and Blocked** — all in the same Any/All/Exclusion pill pattern as tags.
- **List View keyboard bindings**, mirroring the Mindmap's own: **Alt+F** / **Alt+A/P/S/D** for the filter menu and status presets, **↑/↓** to move the selection between rows (skipping Goal headers; from nothing selected, ↓ picks the first row and ↑ the last), **Enter** to cycle the selected row's status, **E** to open its editor, **R** for an inline rename (Enter/blur commits, Escape cancels), and **Escape** to deselect. Clicking anywhere on a card now selects it (a highlighted border) as the anchor for these bindings.
- **Redesigned filtering UI**: the status preset moved out of the popover into a compact **dropdown in the top bar** (gaining a 5th **Unblock** option while List View is active), and every active filter — tags plus, in List View, the seven new pill dimensions — now renders as a **chip in a top-bar row**, visible without opening anything. Click a chip's body to cycle Any → All → Exclude; its embedded **×** removes it. A chip's border/symbol color is a muted accent for its mode (one fixed, low-key hue per mode, shared across every dimension — blended most of the way toward the neutral border rather than shown at full strength); its background additionally tints toward the value's aspect color where one is resolvable (tags, Parent, Dependency). The Filter popover itself is now a pure "add a filter" chooser — active filters never appear inside it — organized into a few always-expanded clusters ("Tags & Type", and, in List View, "Hierarchy" and "Status & Scope") instead of one long list behind a single "Advanced" collapse. The status-preset control is a new themed `Select` component (listbox popover with keyboard nav — arrows/Enter/Escape) rather than a native `<select>`, since a native dropdown's open option list ignores the app's CSS entirely and renders with plain OS chrome.
- **Filter keyboard shortcuts**: **Alt+F** toggles the filter menu, and **Alt+A / Alt+P / Alt+S / Alt+D** jump straight to the **All / Plan / Start / Do** status presets (matched by physical key, so they work under a non-Latin layout). The filter popover's open state moved into the filter store (ephemeral, not persisted) so the shortcut and the top-bar button share it. Also: with **no node selected, Enter focuses the current display root**.
- **Status-icon row below each node**: a compact row of badges rendered under a node, each with a hover tooltip (SVG `<title>`), aligned to the UI's leading edge (left in English, right in Hebrew). Badges: **Scope** (clock; tooltip shows the resolved window — crossed out once the window has passed), **Overdue** (red exclamation, for a kept-past-window item), **Archived** (box; for an archived goal/project or a lapsed scoped item), **Planned** (calendar; tooltip shows the Plan window), **Frozen** (snowflake; frozen goal/project), **Details** (ellipsis; an Info node with a Details description — tooltip shows it), **Flow/Habit instance** (the flow wave for a real Start-flow instance, the cyclical habit glyph for a virtual Habit iteration), and **Tags** (tag icon; tooltip lists the tag names). Backed by a pure `deriveStatusIndicators` mapper (unit-tested) and a new `list_flow_instance_nodes` command that surfaces which real Goal/Task nodes were materialized by a started flow.

- **More Mindmap keyboard bindings**: **C** centers the view on the selected node, **F** converts the selected node to a Flow (on nodes where that's valid — same eligibility as the context menu's "Convert to Flow"), and **Shift+↑/↓** extends or shrinks the selection across siblings, mirroring shift-click's range selection.

### Changed
- **Copy no longer moves.** `Ctrl+C` then `Ctrl+V` in the Mindmap used to relocate the original node — copy and cut were the same gesture, and the non-destructive one was the one that looked like it lost your work. A paste of a **copy** now leaves the original exactly where it was and builds a real, independent duplicate of the whole subtree under the target: same title, status, tags, notes, Time Scope, on-exit behaviour, Plan, delegate, block reasons, privacy, issue link, Backlog and dependencies (which still wait on the same things the original waits on). Editing one side never changes the other. Multi-select copies, the copy lands at the end of the target's children, the clipboard survives so you can paste the same subtree into several places, and the whole copy either happens or none of it does. **Cut is unchanged** — it still moves the originals and clears the clipboard. Aspects, Flows, flow items and Habit occurrences can't be copied; a paste that includes one pastes the rest and says how many it skipped.
- **List View cards now span the full row** (previously capped at 720px) and get more breathing room (larger padding, wider row gaps). Each card is also tinted with its aspect's colour, using the same fill/opacity derivation the Mindmap node uses, so a task's card matches its node's colour there.
- **List View: double-clicking anywhere on a task's card opens its editor**, in addition to the existing single click on the title — matching the Mindmap's own double-click-to-edit gesture.
- **A Frozen or Archived Project now hides its whole subtree in Plan and Start**, instead of staying on screen as the ancestor of unresolved work inside it — its status says the work is off the table, so nothing beneath it is plannable or startable either. Gates the subtree the same way a blocked Task/Goal already does under Start, on both the Mindmap and in List View. **Achieved** is deliberately left softer and keeps the ordinary ancestor-keeping, since finished work can still hold unfinished items worth surfacing; the **Archived** pill's *Include* still overrides the hiding for the Archived case.

### Fixed
- **Setting a flow item's Cycle Scope (e.g. scoping a Habit item like Breakfast to a Part of Day) now actually works.** The picker required selecting a cell *and then* pressing a separate "Add cycle" button — an undiscoverable two-step flow; a user could select a cell, never notice the confirm step was needed, and save with nothing persisted. Cycles now render as a simple **list of rows** by default (visible immediately when any exist); an "Add cycle" trigger or a row's edit action opens a **drill-down picker** (mirroring the app's own `ScopePicker`) that navigates the flow window's nested periods one level at a time — clicking a cell at the chosen granularity toggles that occurrence on/off immediately, no separate confirm step. This also handles a flow spanning multiple periods of its own kind (e.g. a 2-week flow) by browsing which period first ("Week 2 › Tuesday › Morning") instead of one flat, unlabelled cell grid. Part of Day cells and Plan ranges now show their real band names (Morning, Noon, Afternoon, Evening, Night, Premorning) instead of generic "Part 1..6".
- **Double-clicking a virtual Habit instance (a daily/weekly/etc. occurrence, or one of its items) no longer opens a Task/Goal editor that fails to save.** These nodes aren't backed by a real row — `onTaskSave`/`onGoalSave` parsed a `dbId` from their non-numeric `-virtual` id tail, got `NaN`, and the save (e.g. picking a Part of Day Time Scope) silently failed. A virtual instance's Time Scope is derived from its flow's Duration kind plus the item's Cycle Scope — set on the flow item's **template** node (its "Cycles" field) instead. The instance itself now stays read-only on double-click, as intended; only its status-cycle click still works.
- **Pasting a copied/cut Aspect node in the Mindmap no longer throws an unhandled `aspects are fixed and cannot be modified` error.** `onPaste` sent every clipboard node straight to `moveNode` regardless of kind, unlike delete/insert-parent/create-sibling which already skip Aspects; it now filters clipboard nodes through the same `isValidDropTarget` rule drag-and-drop uses. Anything a paste can't place — an Aspect, a Habit occurrence, or, for a copy, a Flow or flow item — is skipped with a toast saying how many, instead of being dropped without a word.
- **A Habit's Recurrence start/end now pick a scope of the flow's own Duration kind** (e.g. Week 28 for a week-scoped Habit) instead of an arbitrary date that was silently snapped to one — the editor's Recurrence fields are now a calendar picker locked to that kind (`AnchorScopeField`, a `ScopePicker` variant), not a raw `<input type="date">`. Virtual Habit instance titles likewise now read `{flow title} {start scope}` (e.g. "Exercise W22", per SPEC) instead of the raw ISO date, falling back to the date only for a sub-day (Phase) window.
- **List View's Work filter no longer misses NSFW subtrees.** The Mindmap hides an NSFW node's whole subtree via tree pruning (a hard-hidden ancestor cuts off recursion into its children); List View instead filters a flat, pre-flattened array of task rows, so a task nested under an NSFW-marked Project/Goal/Domain — without being marked NSFW itself — kept showing under Work mode. Each row now also carries `hasNsfwAncestor`, checked alongside its own `nsfw` flag.
- **Start filter no longer shows blocked items.** A blocked task/goal was correctly excluded from matching on its own, but `filterTree` still kept it when it had a startable descendant (ancestors of matches are retained to keep the tree connected), so blocked nodes leaked into Start. A blocked task/goal now hard-hides its whole subtree in Start mode — it gates what's beneath it, so nothing under it is "startable now" either.
- **Setting a Project's status to Achieved or Frozen now works.** The Project editor offered **Paused** and **Completed** pills — a vocabulary the backend never had: `update_domain` rejected them outright (``unknown variant `completed`, expected one of `active`, `achieved`, `frozen`, `archived` ``), so *no* status change other than Active/Archived could be saved. The editor now offers the Active / Achieved / Frozen / Archived set that SPEC, the `domains.status` CHECK constraint, and Rust's `ProjectStatus` all agree on. The List View's **Project status** filter pills were wrong for the same reason (`paused`/`completed` could never match a stored row) and are fixed too; every status vocabulary in the frontend now derives from one shared source rather than being re-listed per call site.
- **An Achieved or Archived Project no longer lingers in Plan because of the Domains inside it.** Only a Project can be given a status, so an Aspect/Domain is always status-less — and Plan's "an active container shows on its own, so you can plan into an empty one" rule read every one of them as active, keeping the resolved Project above them visible as their ancestor. A status-less container now **inherits the nearest status-bearing ancestor's** status (transitively, through intervening status-less Domains): the Domains under an Achieved/Archived Project are resolved along with it, while those under an Active one still show on their own. A container with no status-bearing ancestor at all still reads as Active. Ancestor-keeping is untouched — a resolved Project holding genuinely unfinished work stays visible, as before.
- **List View's Plan preset now hides effectively-archived tasks**, matching the Mindmap. The Effective Archival work taught the canvas's Plan branch to hide any scoped task whose window lapsed (`archived`), but List View's parallel preset predicate was never updated alongside it, so archived tasks kept showing as rows. Its Plan and Start branches now also honour the **Archived** pill's *Include*, as the Mindmap already did. Both surfaces now share one archived predicate instead of each keeping its own copy.

## [0.2.0] — 2026-07-04

### Added
- **NSFW nodes + Work filter**: every node kind (Domain/Project/Tag, Goal, Task, Info, Flow, and flow-template items) can be marked **NSFW** from a new **Advanced** section in its editor modal — collapsible, shared across all editors. Marking a **flow item** NSFW is a real stored field that also propagates to that item's instances: the virtual Habit instances inherit it, and starting a flow copies it onto the materialized Goal/Task (the flow root's flag propagates to the root instance likewise). A new **Work** toggle under the filter's **Advanced** section hard-hides every NSFW node together with its whole subtree when on; it persists across reloads and lights the top-bar filter badge. Migration `0021` adds a `nsfw` column to `domains`, `goals`, `tasks`, `infos`, `flows`, `flow_goals`, and `flow_tasks`. All the boolean toggles in the filter and editor modals are now rendered as sliding **switches**.

### Changed
- **Block reasons are now an ordered list** (previously a single string), on **both tasks and goals**. A task/goal is blocked (red stop-sign) when it has **any** reason — one of its explicit reasons, or a **virtual** one derived from an unmet dependency (a non-Done task / non-Achieved goal), now surfaced on the canvas. Explicit reasons live in a normalized `block_reasons` table (migration `0020`, replacing the `tasks/goals.blocked_reason` columns); cross-table type conversion copies them to the new node. The task/goal editor gains an add/remove **Block reasons** list.
- **Tag picker is a search combobox**: the task/goal editor's tag checkboxes are replaced by a search-dropdown — chosen tags show as removable **pills**, and the options are **grouped by parent domain** (with each tag's colour).
- **Context menu "Set type" submenu**: the node context menu's two "Type →"/"Type ←" cycle entries are replaced by a single **Set type** entry that opens a submenu of the node's valid target kinds — pick a type directly instead of stepping through the cycle. The submenu (and the Ctrl+Up/Down cycle) only offer kinds the hierarchy allows for the **parent**: a **Project** is offered only under an Aspect/Project parent, and a **Tag** not under a Tag. The submenu additionally hides kinds that couldn't hold the node's existing **children** (e.g. no Task/Info option for a node with goal children). (Ctrl+Up/Down still cycles.)
- **Enter toggles a goal's achieved status** (in addition to cycling a task's status) — matching the icon click, so a selected goal can be marked achieved from the keyboard.
- **Goals now render as the MDL2 Bullseye** — a plain target while open, and a target **struck by an arrow** (in a brighter shade than the rings, so it's easy to spot) once achieved — so a goal's completion is visible at a glance on the canvas (the rings are identical between states; achieving just drops the arrow in). Since virtual Habit **goal instances** have no editor, clicking their icon marks them **achieved** directly (goal instances read `achieved`/`active`, like a real goal). Virtual Habit **task instances** now cycle the full **todo → in_progress → done** on click (not just todo↔done); an instance's status is stored as a per-iteration Modification, so `in_progress` is surfaced but doesn't resolve the iteration.
- **Habit flows** (a flow with a Recurrence) now render with a **cyclical-arrows** icon instead of the plain-flow wave, so a habit is distinguishable at a glance on the canvas. The `Flow` model gains a derived `is_habit` flag (computed from `flow_recurrences`, never stored)
- A task's **Plan** is now a boundaries window (start + end scope), like its Time Scope, so a task can be planned across a span (e.g. W45–W49), not just a single scope; migration `0007` moves `plan_scope_id` to `plan_start_id`/`plan_end_id`. The Plan field is now a range picker rendered like the Time Scope
- Split a task/goal's single `scope_id` into a **Time Scope** (relevance window, on tasks and goals) and a task-only **Plan** (scope scheduled into). Time Scope is a boundaries window (start/end scope ids) that also remembers its Duration parameters when set that way; migration `0006` migrates the old `scope_id` to the Time Scope and adds `plan_scope_id`. API types gain a shared `TimeScope` value object

### Added
- **Canvas follows the focus**: navigating (arrow keys) to a node off the visible canvas now pans to bring it into view; and if a filter leaves nothing on screen, the canvas recenters on the root. Added **Ctrl+= / Ctrl+-** (and numpad +/−) to zoom the canvas from the keyboard.
- **Mindmap filter** (top-bar funnel button): prunes the canvas to a **status preset** — **All** / **Plan** (hide done/achieved/frozen/archived) / **Start** (Plan minus in-progress-with-no-todo-child, blocked, scope-lapsed, and Habit flow nodes) / **Do** (only in-progress tasks) — plus **tag filters** in Any/All/Exclude modes, and **Info/Flow** type-visibility toggles. Non-matching nodes are hidden but ancestors of matches stay (the tree stays connected). Flows have both a global type toggle and a per-mode "include flows" subtoggle. State persists across reloads; the button shows an active badge. Backed by a pure `filterTree` prune + a persisted `useFilterStore`.
- **Redesigned top bar**: the "Arlesh" label becomes a **settings gear** (popover with the Hebrew/English toggle), the subtree **back-nav** moves up into the bar (shown only inside a subtree), and the Filter button sits at the end.
- **Node search (Ctrl+O)**: a floating search palette that filters all nodes by title; selecting one **enters it as the display subtree** (like double-Enter). Results appear only once you type, are sorted by kind (Aspect → Project → Domain → Flow → Goal → Task → Info), and same-titled entries are disambiguated by their **parent path** in faded parentheses (extended outward until unique). Arrow keys move the selection, Enter opens, Escape closes.
- **Info edit modal**: info nodes now open a proper editor (double-click) with their one-line **body** plus a separate multi-line **Details** field, for longer supporting text such as error tracebacks. Migration `0019` adds a nullable `details` column to `infos`.
- **Plannable flow root**: a Flow whose Instance Type is **task** can now carry a **root Cycle Plan** — a relative plan window inside the flow window (e.g. "days 2–3 of the window"), set in the flow editor with the same relative picker flow items use. On start it resolves into the root Task's Plan; a Habit's root instance inherits it. Goal-instance flows have no plan (Plan is task-only). Migration `0018` adds `root_plan_kind/start/end` to `flows`.
- **Convert a Task/Goal into a Flow**: a new **Convert to flow** context-menu action (shown on goals/tasks that sit under an Aspect/Domain/Project/Goal — never under a task, where a flow can't live) turns an existing subtree into a Flow template of the same instance type. A prompt confirms the destructive change with toggles for **Keep dependencies** and **Map scopes** (both on by default): the root's Time Scope becomes the flow Window and each descendant's scope a relative cycle scope; intra-subtree task dependencies become flow dependencies; the original subtree is deleted. Backed by the `convert_to_flow` command.
- **Edit-habit reconciliation (Phase 8.5)**: changing a habit's window or repetition (start/gap/end) while it has completed iterations now prompts before saving — **Archive & new** deep-clones the flow's template (items, cycles, dependencies remapped) into a brand-new habit that carries the edited schedule, leaving the original habit and its completion history untouched; **Discard & regenerate** clears the completions and applies the edit in place; **Cancel** aborts. Consumption-only edits (which don't move iteration scopes) save silently. Backed by the `fork_flow`, `clear_habit_modifications`, and `habit_completion_count` commands.
- **Per-instance Habit iterations (Phase 8.4)**: each iteration now materializes like a started flow — a **root** instance plus the flow's **items** as its descendants (mirroring the template hierarchy) — all virtual and **each individually completable**. Clicking any one (the root included) writes/clears a `done` **Modification** for just that instance; the iteration reads as **Done** only once the root *and* every item are done. The root is a first-class instance (a `flow_root` Modification keyed to the flow), not a derived aggregate — so an **item-less habit** (e.g. a weekly "shave") is completed by ticking its root. Instances inherit the aspect colour and dim when their iteration has lapsed and they're still open. Backed by the `list_habit_item_completions` and `set_habit_item_done` commands (migration `0017`). (Per-instance field edits and dependency remaps remain for a follow-up.)
- **Habit instance display (Phase 8.3)**: a Habit's derived iterations now render in the mindmap as **virtual**, read-only child nodes under the flow's target (titled `{flow title} {date}`), classified by the backend — Done iterations show the done glyph; Lapsed/Missed ones are dimmed. They carry no DB row, so they are non-interactive (no edit/drag/status/context) and can't be mutated. (The future-iteration ellipsis node and display-pinning are still to come; completing an instance — Phase 8.4 — lands next.)
- **Recurrence editor — create a Habit (Phase 8 UI)**: the flow editor now has a **Recurrence** section (for a scoped, saved flow) that turns it into a **Habit**. Tick "Repeating" to set a **Start** day, an optional **Gap** (N of day/week/month/season), an optional **end**, and the full **Consumption** tree — Destructive vs Accumulating, then Overlapping vs Blocking, then the catch-up policy (all-pending / next / latest) — with the sub-choices revealed progressively. Start/end dates materialize to scope ids on save; the recurrence loads back from `flow_recurrences` when you reopen the editor. Backed by the existing `set`/`get`/`delete_flow_recurrence` commands.
- **On-exit behavior for scoped items (Feature A)**: giving a Task or Goal an explicit Time Scope now also sets an **on-exit** choice — **Keep** (the item stays, flagged **Overdue**, once its window passes unfinished) or **Archive** (it **Lapses**, dropping from the active view). Both states are **derived** on read from the effective window + status + now (local wall-clock) — never stored, auto-reversing if the scope is widened — and a resolved item is exempt. Inherited-scope items inherit the ancestor's behavior. This unifies with the Habit **Consumption** root (Archive = Destructive, Keep = Accumulating). A toggle appears beside the Time Scope field in the Task/Goal editors, and overdue nodes get an amber border while lapsed nodes are dimmed on the canvas; migration `0015` adds `on_scope_exit`; backed by the `derive_scope_lifecycles` command.
- **Sub-day Flow Windows / Habits (Feature B)**: a Flow Window can now be a sub-day **Phase** — a part-of-day band (e.g. Evening) or an exact `HH:MM–HH:MM` range — alongside the coarse **Span** (N of day/week/month/season). A Phase is carried date-free on the template and combined with the anchor's date on start (migration `0016`). A **Habit** with a Phase window recurs at the fixed time-of-day, stepping whole days by its Gap ("10:00–12:00 daily", "Evening every 2 days"). Iteration windows are now half-open datetimes and generation takes a local wall-clock `now`. The flow editor's window picker now offers **part** (a band select) and **exact** (a start/end time range) alongside the coarse kinds.
- **Virtual Habit-instance generation (Phase 8.2)**: a Habit's iterations are now **derived** on demand from its Recurrence, the current day, and which iterations have been completed — nothing is stored per iteration. Each started iteration is classified **Active / Done / Lapsed / Missed** per the Consumption behavior: Destructive lapses passed-unfinished iterations and keeps only the current one active; Overlapping keeps every started iteration active until done; Blocking withholds beyond the open iteration and, on completion, advances by *next*, *latest* (skipped → missed), or *all-pending* (backlog released). Only started iterations are generated (the future is the ellipsis). Migration `0014` adds a `resolved_at` completion time (so Blocking catch-up jumps are reproducible). Backed by the pure `flows::habits` classifier and the `generate_habit_iterations` command
- **Recurrence / Habit model (Phase 8.1)**: a scoped flow can now be turned into a **Habit** by giving it a **Recurrence** — a Repetition (Start anchor, optional Gap whose kind is no finer than the habit scope, optional end) plus a **Consumption** config tree (Destructive/Accumulating → Overlapping/Blocking → catch-up all-pending/next/latest). The recurrence lives in a `flow_recurrences` row keyed by the flow (presence marks the flow as a habit; deleting it demotes back to a plain flow), and virtual-instance divergences will be stored as **Modification** rows keyed by (flow item, iteration scope) with per-iteration dependency edges (migration `0013`). Backed by `set_flow_recurrence`/`get_flow_recurrence`/`delete_flow_recurrence` commands; instance generation and display land in later Phase 8 steps
- **Flow target containment (Phase 7.5)**: the flow target picker now offers only **scope-valid** targets. When starting a scoped flow, targets whose Time Scope can't contain the concrete window (anchor + duration) are hidden, and a pre-filled target that falls out of range shows an inline warning that blocks the start; in the flow editor, before an anchor is known, a coarse filter hides targets too small to ever hold the flow window. When narrowing a scope orphans descendants that came from a flow, the existing clamp-or-cancel prompt now annotates them with their **"from flow X"** origin. Backed by the `scope_valid_flow_targets` and `flow_origins` commands
- **Start a flow (Phase 7.4)**: press `s` on a focused flow node (or context-menu **Start flow**) to materialise the template into a **real, independent Goal/Task subtree** under a target. The start modal takes a root title, a target node (defaulting to the flow's Target Node), and — for a scoped flow — an anchor date whose flow-kind scope becomes the window's first period. Each relative cycle pair resolves **by offset** into a concrete Time Scope + Plan (an item with N pairs yields N items; an unscoped flow yields one unscoped item each), intra-flow dependencies remap by **fan-in** (each dependent instance waits on every blocker instance), and the run is recorded in `flow_instances` / `flow_instance_nodes` (migration `0010`) so flow-originated nodes stay distinguishable and moves are detectable. Backed by the `start_flow` command.
- **Flow items + cycles (Phase 7.3)**: a flow now holds child **flow items** (flow-goals / flow-tasks) rendered under it in the mindmap, created like any child (a flow root spawns items of its Instance Type; an item spawns items of its own kind). A dedicated **flow-item editor** sets the item's title, block reason, intra-flow **dependencies** (on any other item in the same flow), and relative **(Cycle Scope, Cycle Plan)** pairs via a grid modelled on the Scope Picker but labelled relatively ("Day 3 of the flow window"). Cycles and dependencies are stored as relative indices (migration `0009`: `flow_item_cycles`, `flow_dependencies`) and resolved to concrete scopes only at start (Phase 7.4). Backed by `list_all_flow_goals`/`_tasks`/`_cycles`/`_dependencies`, `update_flow_goal`/`_task`, `delete_flow_item`, `set_flow_item_cycles`, and `add`/`remove_flow_dependency` commands
- **Flows (Phase 7)**: a Flow is a template node kind that materializes a Goal/Task subtree on demand. Create one via the **New Flow** context-menu action on an Aspect, Domain, Project, or Goal — this opens a blank **Flow editor** and the flow is persisted only on save. The editor covers its title, **Instance Type** (goal or task), an **optional** Duration-form **flow scope** (N of day/week/month/season, or unticked for Unscoped instances), and a **Target Node** search combobox. Flow nodes render with a wave icon. Backed by the `flows`/`flow_goals`/`flow_tasks` tables (migration `0008`) and `create_flow`/`get_flow`/`list_flows`/`update_flow`/`delete_flow` commands. Flow items, cycle scopes, and start-materialization land in later Phase 7 steps
- Scope summary text is now localized: `Unscoped`/`Unplanned`, durations (pluralized), and month/season/week labels go through i18next (new `scopes` namespace) with Hebrew translations, so the translation-completeness gate covers them
- Narrowing a Task/Goal's Time Scope in the editor, or **dragging a scoped item under a tighter-scoped ancestor**, now detects the items that would fall outside the resulting window and **prompts to clamp them to the new scope or cancel** (via `scope_containment_conflicts` / `reparent_scope_conflicts`), instead of a hard backend rejection
- **Scope Picker**: a date-picker-style calendar (season/month/week/day/part-of-day) wired into the Task and Goal editor modals. Set a **Time Scope** as a Boundaries range or a **Duration** (N of a kind, snapshotted while remembering the duration form), and a task **Plan** via a single-scope picker constrained to the task's Time Scope. Out-of-window Plans/child scopes are rejected by the backend and surfaced as the modal's save error. (Exact-datetime clock view and the narrowing cascade prompt are still to come.)
- Scope command surface for the Scope Picker: `get_or_create_part_scope`, `get_or_create_exact_scope`, and `resolve_scope` (returns the half-open `[start, end)` datetime window + current `active` state, reusing `scopes::resolve`); frontend `src/api/scopes.ts` wraps these plus the existing `get_scope`/`get_or_create_scope`
- Write-time scope-containment enforcement: a task's **Plan** must be within its **Time Scope**, and a task/goal's **Time Scope** (and a task's Plan) must be within the nearest scoped ancestor's window — interval containment on resolved datetimes. Violating creates, updates, and reparents are rejected with `TaskError::ScopeContainment`
- `scope_containment_conflicts` command (and `scopeContainmentConflicts` API): lists the task/goal descendants a scope-narrowing or reparent would orphan, to drive a clamp-or-cancel prompt (the prompt UI lands with the Scope Picker)
- Part-of-Day and Exact scope kinds (Phase 6, Time Scopes): six sub-day bands (Night crosses midnight, parented to its starting day) and arbitrary minute-precision datetime ranges. Scopes resolve to half-open `[start, end)` datetime intervals with `active` and interval-containment checks; `ScopeRepository::get_or_create_part` / `get_or_create_exact` constructors; migration `0005` rebuilds the scopes table with `part`/`day_id`/`start_datetime`/`end_datetime` columns and per-family partial unique indexes
- Direct integration tests for `database::connect()` and `database::run_migrations()` — verifies the `after_connect` PRAGMA hook and migration seed; `database/mod.rs` is now 14/14 (100%)
- Rust integration tests expanded from 22 to 74: covers all repository branches including blocked_reason set/clear on tasks and goals, `TaskStatus::InProgress`, `GoalStatus::Frozen`/`Archived`, `GoalRepository::is_achieved`, scope assignment on tasks and goals, cannot-update/cannot-retype-to-aspect, project-without-parent, linked_note update on persons, December month scope, Aspect subtype listing, Project/Tag subtype conversion, `ProjectStatus::Achieved`/`Archived`; `domains/mod.rs` is now 109/109 (100%)
- Stop hook now runs `cargo tarpaulin --engine ptrace --skip-clean` (cache at `~/.cache/arlesh/tarpaulin`) and blocks the session if coverage drops below 85%; tarpaulin uses a separate target dir to avoid invalidating `cargo test` artifacts
- 34 Rust inline unit tests (`#[cfg(test)]`) covering pure functions with no DB dependency: `scope_bounds` (all 4 kinds including leap-year Feb and Dec month), `scope_label`, `week_number`, `season_name_and_year`, `season_start_month_and_year` (scopes/mod.rs); `ScopeKind::as_str`, `ScopeId` roundtrip (scopes/model.rs); `TaskStatus::as_str`, `GoalStatus::as_str`, `TaskId`/`GoalId` roundtrips (tasks/model.rs); `dependency_parts` task/goal branches (tasks/mod.rs)
- 28 frontend unit tests: Zustand store (use-mindmap-store.test.ts — selectNode, addToSelection, setSelection, enterSubtree, exitSubtree, exitToRoot, toggleCollapsed, clipboard, toast); context-action dispatch (use-context-action.test.ts — all 10 CONTEXT_ACTION variants including null-clipboard PASTE guard and unknown-node guard)

### Removed
- `TaskStatus::parse_db()` — dead code, never called anywhere in production or tests
- Dead `end_month == 12` branch in `scope_bounds` for Season — `end_month` is always 2, 5, 8, or 11 by construction; also removed the unused `end_month_start` intermediate variable

### Fixed
- **Holding Ctrl+Up/Down no longer duplicates a node**: the type-cycle now ignores key auto-repeat. A held key fired repeated cross-table retypes faster than the tree reloaded, racing each conversion's create+delete and leaving duplicate siblings.
- Deleting a Goal or Task now **cascades** its whole subtree (descendant tasks/goals and their infos) instead of leaving orphans — the polymorphic parent link has no foreign key, so type-conversion and other internal deletes previously stranded children (the source of the `goal N not found` orphans). The delete confirmation already warns with the descendant count when a subtree would be removed
- The mindmap failed to render (`goal N not found`) whenever an orphaned Task/Goal existed — one whose parent points to a since-deleted item. The per-load scope-lifecycle derivation walks each item's ancestor chain, and a dangling link made the whole `derive_scope_lifecycles` command error, rejecting the load. The ancestor walk now treats a missing ancestor as a broken chain (the item is Unscoped above it) instead of propagating a not-found error
- Info nodes rendered with a task icon (cycle appeared to do nothing); added a dedicated InfoIcon (circle with an "i") and wired it into NodeIcon

### Added
- Double-tap Enter on a focused node enters it as a subtree (same as context menu → Enter; only applies to nodes that can be subtree roots: not tasks, goals, or tags)
- Canvas recenters on the new root node when entering a subtree

### Fixed
- After deleting a node, focus now moves to the nearest non-deleted ancestor instead of clearing to nothing; for multi-delete, focus targets the parent of the first deleted node
- Left/Right arrow keys now navigate to parent or children only (whichever lies in that screen direction), never jumping across to unrelated siblings; Up/Down navigate among siblings only

### Added
- Info node kind: free-text bullet-point nodes (ℹ icon) that can be children of any existing node type and can only have info children; stored in a new `infos` DB table
- Info nodes participate in the type cycle (Ctrl+Up/Down); cycling to info when a node has non-info children shows a warning modal with reparent/delete options
- Multi-node selection: Ctrl+click toggles a node in/out of the selection; Shift+click on a sibling range-selects all siblings between anchor and target; Shift+click on an ancestor selects the anchor and all nodes up to that ancestor; Shift+click on an unrelated node does nothing
- Ctrl+X / Ctrl+C now operate on all selected nodes; Delete key deletes all selected nodes
- Paste of a multi-node clipboard moves top-level selected nodes (ancestors take their descendants with them) as children of the paste target in original tree order
- Delete confirmation for multiple nodes shows "Delete N nodes?" instead of a single title
- Shift+Enter on a focused node creates a new sibling of the same type and enters inline edit mode
- `e` key on a focused node opens the editor modal (same as double-click)
- `r` key on a focused node starts inline title editing (same as F2)
- Ctrl+Enter on a focused node inserts an intermediate parent between the node and its current parent, then enters inline edit mode on the new parent
- Enter key cycles status on focused task nodes (todo → in_progress → done → todo); blocked tasks are skipped

### Fixed
- Node also resizes during inline editing when typed text wraps to a new line (previously only explicit Shift+Enter triggered a resize); uses the same character-width heuristic as display mode via a new `estimateWrappedLineCount` helper
- Node text overflowed its bounding box when the title wrapped across multiple lines: `NodeLabel` was centering using only the explicit-newline count instead of the estimated wrapped-line count, producing excess `paddingTop` that pushed wrapped text outside the `foreignObject`; `computeNodeDimensions` now returns `lineCount` and `NodeLabel` uses it directly

### Fixed
- SubtreeNavPill no longer overlaps the top bar: pill container now uses `top: calc(var(--topbar-height) + var(--space-2))` via a new `--topbar-height` token (36 px)
- Plain Esc no longer exits the subtree when a node is selected; it now only deselects the focused node
- Shift+Esc was incorrectly wired to exit-to-root; it now correctly exits one level to the parent subtree

### Added
- SubtreeNavPill shows two buttons: "← Arlesh" (exit to root) and "← {parent name}" (exit to parent)
- Ctrl+Esc exits to the Arlesh root from anywhere in subtree mode (works even with a node selected)
- Shift+Esc exits one level to the parent subtree (works even with a node selected)
- Plain Esc deselects the focused node; has no subtree-exit effect

### Fixed
- Node rect and textarea now expand in real time as the user presses Shift+Enter during inline edit, preventing content overflow; text position is identical between display and edit modes (consistent `paddingTop` centering instead of flexbox in display vs top-align in textarea)
- Moved `CONTEXT_ACTION`/`ContextMenuAction` to `context-action.ts` and `WARNING_VARIANT`/`WarningAction` to `warning-confirm.ts` so their component files export only the default component (fixes `react-refresh/only-export-components` ESLint warnings)

### Changed
- Aspects renamed from color labels to meaningful names: Red → Body, Purple → Connections, Green → Growth, Blue → Duty, Gray → Flow, Steel → Self
- Node height now expands dynamically to fit the full title without truncation; text wraps within the fixed node width using the browser's word-wrap
- Inline node edit uses a `<textarea>` instead of `<input>`; Shift+Enter inserts a line break, Enter commits
- Vertical sibling spacing increased from 60 px to 90 px to accommodate multi-line nodes
- Arrow key navigation now moves only to connected nodes (parent, children, siblings) while still picking the visually nearest one in the pressed direction — prevents jumping across unrelated branches; the Arlesh root node is included so navigation can pass from one side of the tree to the other through the centre
- After deleting a node, focus moves to its parent (or clears if the parent is the virtual root)

### Added
- Delete confirmation modal: replaces the browser `confirm()` dialog with a native in-app modal that shows the node title and total descendant count (e.g. "This will also permanently delete 3 descendant nodes"); Cancel is auto-focused so accidental Enter presses don't delete

### Fixed
- Cascade-delete subtrees: `removeNode` now receives a post-ordered list of all descendants (children before parent) and deletes them sequentially, preventing the SQLite FOREIGN KEY constraint failure (code 787) that occurred when deleting a domain/project with children
- Delete errors are now surfaced inside the confirmation modal instead of being swallowed silently (`void removeNode().then()` without `.catch()`)
- Keyboard shortcuts are blocked while the delete modal is open (Delete key no longer double-fires)
- White border around the app window: added `margin: 0; padding: 0` reset for `html`, `body`, and `#root` in `tokens.css`; deleted unused Tauri scaffold `App.css` (which also set a light background on `:root`)
- SVG canvas and drag ghost now set `direction: ltr` explicitly, preventing CSS `direction: rtl` (inherited from the document root in Hebrew mode) from flipping `textAnchor` semantics and causing LTR node text to overlap the icon
- SVG node layout now mirrors per-node based on the node's text content (first strong directional character), not the global app language — Latin-titled nodes always render LTR and Hebrew-titled nodes always render RTL, regardless of the language toggle; inline edit uses `dir="auto"` so the browser follows what the user types; `DragGhost` applies the same content-based detection

### Added
- Hebrew (עברית) i18n support with full RTL layout: all user-facing strings extracted to namespaced JSON translation files (`src/i18n/locales/{en,he}/{namespace}.json`); language toggle in new top bar persists to `localStorage`; `dir` attribute on root element drives RTL cascade throughout the app including CSS modules updated to use logical properties (`inset-inline-start`, `margin-inline-start`, `padding-inline-start`, `text-align: start`)
- `TopBar` component: slim header with app name and language toggle (עברית / English)
- `CONTEXT.md`: domain glossary with canonical term definitions and Hebrew translations
- `docs/TRANSLATIONS.md`: full terminology translation table and guide for adding languages
- ESLint `i18next/no-literal-string` rule enforcing that all JSX text and key attributes are wrapped in `t()`; Stop hook in `.claude/settings.json` runs lint automatically after each session

### Changed
- Refactored `src/components/` from flat files to per-component subdirectories; each component's TSX and CSS module are co-located in their own folder
- Extracted drag state and mouse event handlers into `src/hooks/use-drag.ts`
- Extracted keyboard navigation handlers into `src/hooks/use-keyboard-mindmap.ts`
- Extracted tree utility functions (`findNode`, `findParent`, `nearestInDirection`, `gatherSubtreeItems`, `collectTasksAndGoals`) into `src/utils/mindmap-tree.ts`
- Extracted shared node visual computation (`computeNodeAppearance`) into `src/utils/node-visuals.ts` to eliminate duplication between `MindmapNode` and `DragGhost`
- Split `NodeIcon` into per-kind subcomponents (`DomainIcon`, `ProjectIcon`, `GoalIcon`, `TagIcon`, `TaskIcon`) with a router `NodeIcon` component
- Split `MindmapNode` into `NodeRect` and `NodeLabel` subcomponents
- Extracted drag placeholder overlay into `DragPlaceholder` component
- Replaced `DomainEditorModal` and `TagEditorModal` (identical except heading) with unified `TitleEditorModal`
- Extracted canvas layout computation (effectiveCollapsedIds, positions, subtreeLayout, placeholderPos) into `src/hooks/use-canvas-layout.ts`
- Extracted node type cycling and retype-warning state into `src/hooks/use-node-type-manager.ts`
- Extracted editor modal state and all node save handlers into `src/hooks/use-node-editor.ts`
- Extracted node mutation callbacks (`onStatusClick`, `onCommitEdit`, `onCreateChild`, `onDelete`, `onPaste`) into `src/hooks/use-node-actions.ts`
- Moved `buildRetypeActions` into `use-node-type-manager`; hook now returns `retypeActions` directly
- All editor modals now use a shared `EditorModal` shell for consistent layout
- `MindmapView` reduced from 919 to 161 lines; all remaining code is wiring and JSX
- Replaced all magic strings with named constants co-located with their domain: `TASK_STATUS`/`GOAL_STATUS` in `status-mapping.ts`, `CLIPBOARD_OP` in `use-mindmap-store.ts`, `GOAL_CHILDREN_ACTION` in `use-mindmap-data.ts`, `WARNING_VARIANT` in `WarningConfirmModal.tsx`, `DOMAIN_SUBTYPE` in `api/domains.ts`, `CONTEXT_ACTION` in `NodeContextMenu.tsx`
- `useKeyboardMindmap` option `warningModal` replaced with `isWarningActive: boolean`, eliminating the banned `as` type assertion at the call site
- `useDrag` absorbs drop execution (`{ tree, moveNode }` options); `handleDrop` removed from `MindmapView`
- Context-menu dispatch extracted into `use-context-action.ts`; arrow-key navigation into `use-navigate-arrow.ts`
- All hooks specific to one component relocated into that component's directory; `src/hooks/` removed

### Added
- Drag-and-drop to re-parent nodes: drag any non-aspect node onto a valid parent and release to move it; valid drop targets highlight in the accent colour; invalid targets (e.g. dropping a goal onto a task, or a node onto one of its own descendants) are silently rejected
- Drag ghost: while dragging, the source node is hidden and a semi-transparent copy follows the cursor; a dashed outline placeholder appears at the predicted landing position under the hovered parent; the dragged node's children are hidden from the live tree and rendered as smaller dashed outlines (with internal edges) inside the placeholder, so the full subtree structure is visible at the drop position

### Fixed
- Drag-and-drop now works in Tauri/WebKit: replaced the HTML5 drag API (unreliable on SVG elements in WebKitGTK) with mouse-event drag-and-drop using `onMouseDown` + global `mousemove`/`mouseup` and `document.elementsFromPoint` for hit-testing

### Fixed
- Alt+Up / Alt+Down no longer causes a white flash and pan/zoom reset: mutations now refresh the tree silently without triggering the loading spinner, so the canvas stays mounted
- Changing node type (Ctrl+Arrow) no longer moves the node to the bottom of its siblings: the new entity now inherits the old entity's position value instead of receiving a fresh epoch-ms timestamp
- Warning confirmation modal now receives keyboard focus when opened (cancel button auto-focused); Escape dismisses it and all other mindmap shortcuts are blocked while it is visible
- goal↔task type conversion no longer shows a warning for task children: task nodes are valid under both goals and tasks, so only goal children (which cannot live under a task) and a present block reason trigger the confirmation modal

### Added
- Mindmap view: SVG mind map editor with a left-right balanced tree layout
  - All Domains, Projects, Goals, and Tasks displayed as a unified tree rooted at the six Aspects
  - Pan (middle-click drag) and zoom (scroll/pinch) with spring animation
  - Visual spatial arrow-key navigation (nearest node in screen direction)
  - Tab to create a child node with inline title entry; Enter to confirm, Esc to cancel
  - Context menu on right-click: enter subtree, rename, cycle type, cut/copy/paste, collapse/expand, delete
  - Ctrl+X/C/V keyboard shortcuts for cut/copy/paste as child
  - Double-click opens an editor modal for title and tag assignment
  - Drag-and-drop to re-parent nodes
  - Ctrl+Up / Ctrl+Down cycles node type; cycle is context-aware: under a domain/project/aspect parent the full set (domain → project → tag → goal → task) is available; under a goal only goal↔task; task under task cannot become a goal
  - Cross-table type conversion (e.g. domain→goal, goal→domain): creates the new entity, re-parents compatible children, and deletes the old record
  - Alt+Up / Alt+Down moves a node up or down among its siblings (swaps position values)
  - Nodes now retain insertion order instead of being sorted alphabetically (`position` column added to domains, goals, and tasks; ORDER BY position)
  - Tag nodes now visible in the tree as leaf nodes (previously hidden); type cycling and Tab creation respect leaf-node constraint
  - Aspect color inherited by all descendant nodes with depth-faded opacity (vivid at depth 1, 15 % floor at depth 4+)
  - F2 to activate inline editing on the selected node
  - Enter subtree mode via context menu; subtree navigation pill in top-left; Esc to go up, Shift+Esc to return to root
  - Ctrl+/ to collapse/expand a subtree; Delete key to delete a node
  - Depth-based node scaling (root largest, stabilises at depth 4)
- Per-type editor modals (Task, Goal, Domain, Project, Tag) — each with entity-specific fields
  - Task modal: title, status pills (todo / in progress / done), block reason textarea, tag checkboxes, dependency search/add/remove
  - Goal modal: title, status pills (active / achieved / frozen / archived), block reason textarea, tag checkboxes
  - Domain and Tag modals: title only
  - Project modal: title, status pills, knowledge base directory path
  - Error messages surface inside the modal instead of being silently swallowed
- SVG node icons replacing emoji: diamond (domain), flag (project), bullseye (goal), price-tag (tag), status-based circles (task: empty/filled/checkmark for todo/in_progress/done, red octagon for blocked)
- Clicking the icon area of a task node cycles its status (todo → in_progress → done → todo); blocked tasks show a stop sign that is not clickable
- App icon generated from the Arlesh logo SVG (32 × 32, 128 × 128, 128 × 128@2x, .icns, .ico)
- `list_task_dependencies` Tauri command (was missing despite the repository method existing)
- ESLint configured (flat config v9+) with typescript-eslint, react-hooks, and react-refresh plugins
- Phase 1 data layer: SQLite schema, sqlx migrations, domain-first Rust module structure
- `domains` module: CRUD for Aspects (seeded, immutable), Projects, Domains, Tags with parent/subtype validation
- `tasks` module: CRUD for Tasks and Goals, dependency tracking with cycle detection, virtual blocker resolution
- `scopes` module: lazy get-or-create for Season/Month/Week/Day scopes with denormalized containment columns
- `knowledge_base` module: CRUD for People, Events, Threads (stub; no Obsidian integration yet)
- `commands` module: thin Tauri IPC wrappers for all domain operations
- `src-tauri/.cargo/config.toml` setting build target to `/tmp/arlesh-target` (Rust debug artifacts are large)
- 22 integration tests covering all modules: DB migrations, domain validation, task dependency/blocking, scope containment, KB entities

## [0.1.0] — 2026-06-20

### Added
- Initial design specification (`SPEC.md`) covering:
  - Domain/Aspect/Project/Goal/Task resource model
  - Tag structure (flat leaves under a domain)
  - Knowledge-base entities: People, Scopes, Events, Threads
  - Scope containment model with denormalized columns
  - Link inheritance rules per type (additive vs. override)
  - Three-mode filter logic (Any / All / Exclusion)
  - Mindmap view: left-right balanced tree, SVG renderer, D3 layout
  - List view: task rows with clickable tag/parent chips, goal visibility toggle, four preset modes
  - Five implementation phases
- Tech stack decision: Tauri 2.0 + React + TypeScript + SQLite
