# Notifications

*One area of the [Arlesh design specification](../../SPEC.md).*

Arlesh tells the user's phone when something on the board needs them, through **Firebase Cloud
Messaging** (FCM), so a notification arrives with the app in the background or closed. The desktop
app shows the same events natively while it runs ([On the desktop](#on-the-desktop)).
`arlesh-server` sends it; the phone runs only in Client mode ([Client Mode](client-mode.md)), so
push needs a server. Settled with the user on 2026-10-31 and 2026-11-04; the reasons are in
[ADR 0014](../adr/0014-phone-push-notifications.md).

## What notifies

Six events, each its own Android notification channel:

| Channel id | Event |
| --- | --- |
| `agent_question` | An agent asked a question: a Task went to Review (see [Resources](resources.md), *Expectations*) |
| `task_overdue` | A Task became Overdue |
| `task_generated` | A task was generated: a Habit occurrence, a wait's check task |
| `commitment_due` | A Commitment's window is closing and it has no verdict ([Commitments](#commitments)) |
| `capacity_locked` | The agent capacity lock was set |
| `capacity_cleared` | The agent capacity lock was cleared |

Each notification of a Task carries the Task's title. Tapping a notification of an agent's question
opens the **List View on the Review preset** with the Task that holds the question selected and
scrolled into view ([Opening the Review list](#opening-the-review-list)); tapping any other opens
its Task, or its Commitment, in the app. On the phone most of them also carry [buttons](#buttons).

### New and Overdue at once

Task `6dd` (the user's ruling, 2027-01-01). A generated task can be Overdue the moment it appears:
under a Habit's [Window + Overdue](habits.md#clocks) clock, the iteration that carries a missed one
is due at the first missed window. When **New task** and **Overdue** are news of one Task in the same
look, only **Overdue** is told.

- The Task **counts as told it is new**: "New task" does not come later, whether the Overdue fact
  ends, the Task is rescheduled or it is paused. No withdrawal is sent for the "New task" that was
  never shown. Its record reads `covered`, and goes once the Task is done, skipped, archived or
  deleted.
- One told as new and Overdue later is told both, each as it happens.
- **With Overdue switched off** the Task is still told as new. The desktop reads its own switch. The
  server does not know the phone's, so the one message it sends says it stands for both
  (`also_new`), and the phone shows it as **New task** when the user switched the Overdue channel
  off. That notification carries Overdue's buttons (no **Skip**) and, its tag being Overdue's, goes
  when the Task is no longer Overdue.
- **Gate.** Only a phone that supports `new_or_overdue`; an older app is sent both.
- The rule is `push::rules::news`.

## Own actions

Task `43c`; the user's ruling (2026-11-21): "No notification anywhere for my own actions". A change
made from any of the user's devices, the desktop app or the phone, in Standalone or in Client mode,
undo and redo included, notifies nobody: no desktop notification on any desktop and no push to any
phone. Locking an account by hand in Settings → Agents and Ctrl+Z reopening a released question or
review are the cases the user named. Only agents (through the MCP) and time (a scope ending, a due
date passing, a check falling due) notify. This is not about the agents' own notifications of their
waits (the events stream the `arlesh` plugin follows): an agent still hears that the user released
or reopened its wait.

- **Origin of a write.** Each committed write is counted with who made it: a *user* write is one
  through a device's request (the server: any route behind a device token; Standalone: a Gesture, an
  undo or redo, an access or agents action of the app) and an *agent* write is one through the MCP
  (the endpoint's handler, in both modes). The change feed (`ChangeFeed`) keeps the revisions of
  the agents' latest writes.
  On a Replica (Client mode), the user's own presses are *user* writes, and rows arriving from the
  server keep the server's word: *user* only when its event says `user`. Anything else (`agent`,
  `time`, no origin, a fetched snapshot) is counted so that it notifies.
- **Origin of a publication.** The publisher gives each publication an `origin`, from the writes
  between the previous publication's revision and its own ([`ChangeOrigin::between`](../../crates/arlesh-core/src/board.rs)):
  `time` when there were none, `agent` when any of them is an agent's, else `user`. It travels in
  the `board-changed` event.
- **On the server.** A look (see [How the server knows](#how-the-server-knows)) knows who caused
  what happened since the last one, the same way, from the revision it last looked at. After a `user`
  origin every device's plan is recorded as told and sent to no one, and what no longer holds is
  forgotten as usual. A look that failed keeps its span, so a retry still knows who wrote.
- **Mixed spans.** An agent's change and the user's in the same span read as the agent's, and
  notify what both made true. A change by time that lands in the same span as the user's own write
  is not told: it is recorded as told with the rest (a Commitment is the exception, see
  [Commitments](#commitments)). Both are a notification too many or too few
  at the edge, taken in preference to a rule that cannot tell the two apart.
- **After a gap.** A desktop in Client mode that missed events (a gap, a new run of the server)
  loads the whole board, which carries no origin, so what is new on it is told. A change the user
  made on the phone during the gap can therefore notify the desktop once.
- **A failing look.** A server look that fails does not advance the revision it has looked at, so
  the retry covers the same span and still knows who wrote. While the database stays unreachable
  and writes keep arriving, the retry runs about once a second.
- **Pure rules.** `ChangeOrigin::notifies` (the user's own: no) is the one rule; the server and the
  desktop both ask it.

## Toggles

The user switches each channel in **Android's system settings**; Settings → Notifications in the
app links there. The server stores no toggles: it sends every event to every registered device,
tagged with its channel, and Android drops a channel the user switched off.

## How the server knows

The server **diffs the derived board** against a per-device record of what it already told. Reading
the facts and comparing are the core's pure rules (`arlesh_core::push::rules`); the server only
sends, records and schedules.

- **Facts.** Each open agentic question or review (`question:<wait>`, so a second one on a Task
  already in Review is news of its own), an Overdue Task (`overdue:<task>`), a
  generated Task that is not done or archived (`generated:<task>`), a Commitment waiting for its
  verdict (`commitment:<commitment>`), and the lock (`capacity`).
- **Looks.** A look runs shortly after every committed write (once the board has been quiet for a
  second), at the scope boundaries (each part of day, the 02:00 day start) and every five minutes.
  Time alone makes a Task Overdue or an occurrence appear, so a write is not the only trigger.
- **Exactly once.** A fact is recorded per device (`push_sent`) only after FCM accepts the message.
  A restart finds the record and sends nothing again; a failed send is not recorded and is tried at
  the next look. A fact that stops holding is forgotten, so holding again is news
  ([Withdrawal](#withdrawal) says what a Task's news keeps). The lock is
  recorded as `locked` or `clear`, and only a change is news.
- **A new device** is taken to have been told everything already true when it registers, so it
  hears only of what happens after. A known device that registers again (a rotated token, a
  restart) keeps its record and is still owed what it missed.

## Devices

Each device registers its FCM token under its own client, the name its pairing token carries:

- `PUT /devices/current/push` `{fcm_token, supports?}` registers or replaces; `{"new": bool}`.
  `supports` lists what the installed app understands: `actions`, `commitment_due`,
  `task_progress`, `closed_withdrawal`, `new_or_overdue`. It
  is stored as this device's reserved `push_sent` row `supports` and replaced on every
  registration; left out, it is empty.
- `DELETE /devices/current/push` unregisters.
- `GET /push` says `{enabled, project_id}`: whether the server has credentials.
- `GET /devices` gains `push: bool` per device.

A token belongs to one device: registering a token another device holds drops the other. A token
FCM no longer knows is dropped. **Revoking a device** deletes its registration and its record in the
same transaction. The tables (`push_devices`, `push_sent`, migration 0099) are server-only and not
journaled.

## Credentials

`ARLESH_FCM_CREDENTIALS_FILE` names a Firebase service-account key (in a container, a mounted
secret). Unset, the server runs, takes registrations, sends nothing and logs that pushes are off.
Set but unusable, the server refuses to start and says why. Sending is the FCM HTTP v1 API with an
OAuth token minted from the key. Every message is a high-priority **data** message
(`channel`, `tag`, and for a Task `task` and `title`), so the app builds the notification. What the
buttons add is in [The message](#the-message).

## On the phone

- **Firebase.** The Firebase project is `control-7457b`, the package `com.atai.arlesh`.
  `google-services.json` is never committed. CI writes it from the secret `GOOGLE_SERVICES_JSON`
  (base64); the Gradle google-services plugin is applied only when the file exists, so a build
  without it compiles and simply cannot receive push. A box build's own per-branch file is used the
  same way.
- **Permission.** On Android 13 and later Settings → Notifications asks for `POST_NOTIFICATIONS`;
  nothing asks at startup.
- **Channels.** The six are created at startup, named in the user's language.
- **Registration.** On each start, in Client mode on Android, the app reads its FCM token and
  registers it with the server (and again when FCM rotates it).
- **The tap** opens the app at what the notification names: for an agent's question the Review list
  ([Opening the Review list](#opening-the-review-list)), for any other the Task, selected in the
  active tab. The intent carries the Task's board key and the channel, and is explicit to Arlesh's
  own activity; there is no link another app could send.

## Buttons

Task `6d62`. The user approved the list of buttons on 2026-12-30, and ruled the same day on which
need the unlock, that Overdue has no Tomorrow button, and that a question's text may pass through
FCM. Everything marked **(D)** is the designer's default, not the user's ruling. The mechanism and the rejected options are in
[ADR 0022](../adr/0022-notification-action-buttons.md). The desktop has them too
([Buttons on the desktop](#buttons-on-the-desktop)); what this section and the next few say of the
phone, a lock in particular, is the phone's.

| Notification | Buttons, in order | Unlock needed |
| --- | --- | --- |
| Overdue Task | **Done**, **Start** | no |
| New Task (Habit occurrence, wait's check) | **Done**, **Start**, **Skip** | no |
| Commitment without a verdict | **Kept**, **Broken**, **Ask later** | no |
| Agent's review | **Approve**, **Request changes** | yes, both |
| Agent's question | **Reply** | yes |
| Capacity lock set | **Unlock** | yes |

A button that the app would refuse now is not drawn, so a notification may have fewer, or none.
The core decides which are offered (`push::rules::actions`), when the message is sent and again when
a button is pressed. Tapping the notification itself does what it did before.

### What each button writes

Each is one Gesture of the phone's client, through the writer the app's own gesture uses.

- **Done** sets the Task's status to Done. Not offered when the Task is already Done, is Compound
  (its status is derived), has an open counted sub-item, is a Habit occurrence whose completion
  would ask for confirmation, or is blocked. The last matches `Enter` in the views.
- **Start** sets an ordinary Task In Progress, from To Do or Started, and an Agentic one Doing, from
  To Do. Not offered when it is already begun that way, Compound, blocked, or Agentic with no Spec.
  Nor when it is On Agent or in Review (D): a one-tap button would take the Task from the agent.
- **Skip** archives this one Habit occurrence: it is the delete the app does. On an iteration's root
  that sets the whole iteration aside. Not offered on a wait's check, which cannot be archived.
- **Kept** and **Broken** record that verdict on an Unresolved Commitment, never clearing one.
- **Ask later** writes nothing on the board ([Ask later](#ask-later)).
- **Approve** releases the review with the verdict `approved` and no note. Its label is **Approve and
  merge** when a link of the review is a pull request, by the app's rule.
- **Request changes** releases it with `changes_requested` and the typed note. **Reply** releases the
  question with the typed answer. An empty text is refused on the phone.
- **Unlock** clears every hand lock, on agents and on accounts, that holds the capacity lock set.
  Offered only when there is one: a full usage window cannot be cleared by hand. If a usage window
  still holds the lock, the result says so, with the time it resets.

Approve, Request changes and Reply release **only their own wait**. Answers staged on other waits
([ADR 0021](../adr/0021-staged-answers-sent-as-a-batch.md)) stay staged, and a draft on this wait is
removed in the same transaction ([Undo](#undo-on-a-result) says what becomes of its text). The record is the same as an answer given in the app.

**Tomorrow** (plan the Task for the next day) was considered for Overdue Tasks and left out for
now (user, 2026-12-30).

### A press

1. The notification changes in place to *Sending…*, silently and without buttons.
2. The phone sends the action with the **basis** the message carried: the state the buttons were
   drawn for. The server compares and writes in one transaction. At most three attempts are made
   within 30 seconds (D), and only when the server could not be reached or failed.
3. The notification shows the result:

| Outcome | The notification |
| --- | --- |
| `done` | What happened ("Done", "Started", "Approved"), silent; it goes after [the set time](#how-long-a-result-stays), **Undo** included ([Undo](#undo-on-a-result)) |
| `already` | The same as `done`: a repeat, or the same change made elsewhere |
| `gone` | What it now is ("Already answered", "Already judged: Broken", "No longer there"); goes after 10 seconds (D) |
| `changed` | "This changed since": redrawn with the current title and buttons. Nothing was written |
| `refused` | Why, with the buttons that are still offered |
| Not reached | "Not sent: the server cannot be reached", with the same buttons and **Try again** first |
| `401` | "This phone is no longer connected to the server"; a tap opens the app |
| The server failed, or would not take the request | "Not sent: the server failed", with **Try again** first |
| A server without the route | "The server is too old for this button"; a tap opens the app |
| A server with a newer API than the app | "Update Arlesh to use this button", as for any write; a tap opens the app |

Android shows at most three buttons, so **Try again** replaces the button that failed and the rest
stay. A failure does not go away by itself.

A press is **never queued for later**: there is no offline queue in Client mode. If Android ran the
work only after two minutes (D), nothing is sent and the notification says so, with **Try again**.

**Typed text is kept.** Until the server has accepted it, a reply or note is in a private file of the
app, named by the request. A failure shows the text and **Try again** sends it unchanged. Swiping the
notification away deletes it. When the question turns out to be answered already, the notification shows the text beside
that and does not go by itself, so it can be copied. A text no notification shows any more is deleted
after a week (D).

### How long a result stays

The user's ruling, 2026-12-30: a setting, **3 seconds** by default, in whole seconds from 1 to 30 (D).
Settings → Notifications holds it on the phone in Client mode, and on the desktop
([below](#how-long-a-result-stays-on-the-desktop)). It is kept on the
device and never synced, and the Android side reads it as it draws each result, so it works with the
app closed and applies to the next result. A missing or unreadable value means 3.

It times every result that goes by itself after a press that worked, with or without **Undo**. A
notice saying why nothing happened keeps its 10 seconds, and what stays until dismissed still stays,
the notification **Undo** brings back included.

**Undo** pressed as the result leaves still counts: the button carries the whole press, and what is
drawn after it is not taken down by the result's timer (Android 14 and earlier keep that timer
running, so it is replaced with one of 30 days).

### Snooze time

The user's ruling, 2026-12-31: one setting of how long something put off waits, **an hour** by
default, in whole minutes from 5 to 1440. It times both a swiped notification of a
[Task in progress](#tasks-in-progress) and [**Ask later**](#ask-later). Settings → Notifications
holds it beside [the time a result stays](#how-long-a-result-stays), kept and read the same way: per
device, never synced, read with the app closed. A missing or invalid value means 60. A change
applies from the next swipe or **Ask later**; ones already running keep their end. The desktop has
the same field, kept in `notifications.json` and read only for **Ask later**, since it shows
nothing for Tasks in progress.

### Undo on a result

The user's ruling, 2026-12-30. The result of **Done**, **Start**, **Pause**, **Skip**, **Kept**,
**Broken**, **Approve**, **Request changes** and **Reply** has **Undo** for as long as it shows,
which is [the set time](#how-long-a-result-stays), as long as any result. None while it says *Sending…*, and none on **Unlock**. It needs the unlock
exactly when the press it undoes did ([Locked phone](#locked-phone)).

- **An answer to an agent** reopens its wait, and the agent hears `reopened`, which tells it to stop
  what depended on the answer, as when the app's own undo takes an answer back. What the agent has
  done outside the board (a merge, say) is not reversed.
- **What was sent comes back staged** (the user's ruling), as when the app's undo takes back a sent
  batch ([ADR 0021](../adr/0021-staged-answers-sent-as-a-batch.md)): the answer to a question, a
  review's verdict and note, an approval too. Nothing sends it by itself; the next **Send** in the
  app, which sends every staged answer, includes it. Pressing a button on the redrawn notification
  sends the new answer and leaves nothing staged.
- **An answer already staged** on that wait, with other text, is not sent by a press. The result
  says so and shows the text, and does not go by itself, its **Undo** with it. Undoing stages both,
  the sent text first (D).

- **Exactly that press.** A written press answers with its `step`, the undo step it made, and
  `POST /push/undo` takes that step back. Nothing is written when a row it wrote has been written
  since by anyone, or when something was hung under a row it made: "Not undone: it has changed
  since". The same when the server has restarted, which empties the undo history. Sent twice, the
  second answers `already`.
- **Never a finished Task with an open wait** (D). An agent that set its Task Done after an
  approval wrote nothing the answer did, so this is checked apart: an Undo that would leave a wait
  open under a Done or archived Task writes nothing and says it has changed since. A follow-up wait
  the agent raised in the meantime does not stop it: both are then open.
- **Afterwards** the notification is redrawn as it arrived, under "Undone", with its buttons. A Task
  in progress has its ongoing notification back; what the undone press had started is withdrawn.
- **Ask later** wrote nothing on the board. Its **Undo** cancels the reminder, so the Commitment
  does not ask again.
- A press that answered `already` (a retry whose first answer was lost) has no Undo.
- The step is taken off the phone's Undo Stack, and is not offered to Redo.

**Own actions.** The request is behind the phone's token, so it is a *user* write and notifies nobody.
It is one step on the phone's own undo history, taken back with the app's Undo.

**The running app.** The write reaches it as any other device's does: over the change stream in the
foreground, with the whole board when it returns. The Replica holds server rows back while a local
write is pending, so nothing local is overwritten.

### Locked phone

Approve, Request changes, Reply and Unlock speak to an agent or start it working, which an undo on
the board cannot wholly call back, so they need the phone unlocked (the user's ruling). So does the
**Undo** of an answer (the user's ruling); the other Undos do not. The other buttons
change one item, reversibly, so they work on the lock screen (the user's ruling). Someone
holding the locked phone can therefore finish, start, skip or judge the items shown there, and
nothing else. Whether the lock screen shows a notification's content is Android's own setting.

- **The app's receiver is the guard**, on every version: it checks
  `KeyguardManager.isDeviceLocked`. When locked it sends nothing and says "Unlock the phone, then
  press again", with the buttons, keeping a typed text. A refused **Undo** stays with that result
  until pressed again.
- **A press leaves the notification shade open** (the user's ruling), so *Sending…* and the result
  show in place. That is why no action is marked `setAuthenticationRequired`: for a marked action
  Android closes the shade, also on an unlocked phone, and dismisses a lock screen still up over one,
  showing the app beneath. Sending from the inline field of **Request changes** and **Reply** leaves
  the shade open too. Opening that field from the lock screen is Android's own matter.
- A phone with no screen lock is never locked, and the button simply works.

### Long questions and reviews

The notification shows the question's or review's text (title, then its note or summary), as far as
it fits. That text passes through FCM, as titles do (the user's ruling, 2026-12-30). A question has
no list of options in the model; options are in its text. When a **question** is cut, **Reply** is
not offered and the notification says "Open Arlesh to read all of it": an
answer needs the whole question. A **review** that is cut keeps both buttons, and says it is cut.

### The message

Sent only to a device that supports `actions`. Every value is a string:

| Field | Meaning |
| --- | --- |
| `actions` | The offered buttons in order, comma-separated: `done`, `start`, `skip`, `kept`, `broken`, `ask_later`, `approve`, `request_changes`, `reply`, `unlock` |
| `basis` | Opaque to the phone, which sends it back: a digest of a Task's status, or of the hand locks. No agent or account name |
| `kind` | `question` or `review`, on `agent_question` |
| `merges` | `1` when the review links a pull request |
| `body`, `cut` | The question's or review's text, and `1` when it was cut |

FCM allows 4096 bytes. The server keeps the keys and values under 3800, counted in UTF-8 (D): `title`
is cut to 400 bytes and `body` takes what is left, both at a character boundary. `basis` is never cut.

Versions that differ:

- **An older app, a newer server.** The app registers without `supports`, so it gets today's messages.
- **A newer app, an older server.** The server ignores `supports` and sends no `actions`: no buttons.
- **A server rolled back** under a notification that has buttons answers with no such route, and the
  notification says so.
- An action id the app does not know is not drawn.

### Withdrawal

Task `406d`; the user's rulings (2026-12-31): "a review notification should be withdrawn when the
review is closed", and the same for an Overdue or new Task's when it is toggled in progress or done.
A notification that no longer asks anything is taken down by a second, silent message, the one
[Tasks in progress](#tasks-in-progress) have. Unless marked as the user's, the details below are (D).

| Notification | Withdrawn when |
| --- | --- |
| Agent's question or review | It is answered, released, archived or deleted, its Task's archiving or deletion included |
| Overdue Task, new Task | The Task is set In Progress or Doing, or Done; or skipped, archived or deleted (its buttons would do nothing). Started, On Agent and Review leave it |
| Overdue Task | The Task is also no longer Overdue: its due or Time Scope moved later or removed, or it was set aside in the Backlog |
| Commitment | It has a verdict, Kept or Broken; or it is skipped, archived (an Expired one included) or deleted |
| Capacity lock set | Nothing holds the lock any more: unlocked by hand, a usage window reset, or the agent gone |

- **Whoever closed it**, the user's own devices included: [Own actions](#own-actions) keeps a *new*
  notification from them, not a withdrawal. Several closed at once are withdrawn in the same look.
- **A wait** is forgotten once FCM has taken its withdrawal, so reopened it is a fact that became
  true again, and notifies as any does.
- **A Task's news does not come back for the same reason** (the user's ruling). A Task In Progress
  may still be Overdue, so the record is kept, marked `settled`: pausing it, or setting it back to
  To Do, announces nothing. It is withdrawn once; after it has been paused, beginning it again
  sends the message again (the phone may show it by then, after **Undo** there). Done ends the
  fact, as before: a Task reopened and still Overdue is news, unless the user's own write did it.
  Undo in the app is the user's own write.
- **Only on a change.** News of a Task already in progress when it becomes true (one that falls
  Overdue while being worked on) is sent as before and stays; it goes when the Task is closed, or
  paused and begun again, and an Overdue one once the Task is no longer Overdue. A Task that reads
  In Progress only from its sub-items was not set.
- **An Overdue fact that ends some other way** takes its notification down, silently, and the
  record is forgotten, so Overdue again is news (Task `6dd`, the user's ruling, 2027-01-01). A new
  Plan alone ends nothing: the Task is still Overdue.
- **A "New task" whose fact ends some other way** (set aside in the Backlog) leaves the
  notification, which is still withdrawn if the Task is begun or closed later. The fact holding
  again is news. A reschedule ends no "New task".
- **A Commitment is not asked again for the same window** (the user's ruling). Its record is kept,
  marked `settled`, so clearing the verdict or undoing it announces nothing. One put off with **Ask
  later** that gets a verdict does not come back. A window moved ahead is a new question, asked as
  it ends; a new occurrence is a new Commitment. One moved ahead while unjudged keeps its
  notification, which a later verdict still takes down.
- **The lock is one notification** however many hand locks, accounts and usage windows hold it, so
  it goes only when none of them does. A second lock set meanwhile is not news. A lock set after it
  cleared is.
  - Cleared **by the user**, nothing is said of it, so the phone is sent a withdrawal, again at
    each look until FCM takes it.
  - Cleared **by an agent or by time**, the *Capacity lock cleared* notification takes its place,
    under the same tag. With that channel switched off the phone only takes the lock's down.
  - A reset time that passes is noticed at the next look, so up to five minutes later.
- **The pure rule** is `push::rules::settled`.
- **A notification with buttons pressed** keeps its result until
  [its time](#how-long-a-result-stays), **Undo** included, and one that stays by itself with an
  **Undo** or an unsent staged answer stays. **Undo** brings the buttons back, and a withdrawal
  sent before the **Undo** is ignored.
- **A typed text the server has not taken** ("Not sent", "Unlock the phone, then press again") is
  not dropped: the notification becomes "Already answered" with the text, silent, without buttons,
  until it is dismissed ([Long questions and reviews](#long-questions-and-reviews)).
- **Delivery** is at **normal** priority. A send that fails is tried at the next look. The phone
  ignores a notification sent before the last withdrawal it saw, since FCM does not promise order.
- **A withdrawal older than what is showing** (a review reopened, a lock set again) is ignored.
- **Never told, never withdrawn.** Only a fact this device has a record of is withdrawn. A record
  can be of something it was never shown (the user's own change, or what was already true when it
  registered); that withdrawal finds nothing and shows nothing.
- **Gate.** Sent only to a phone that supports `closed_withdrawal`. An older app reads the message,
  but would drop an unsent reply with the notification, so it is sent none of these.
- **At the update.** Android takes an app's notifications down when it is updated, so none shown
  before is left over. Their records stay; closing one later sends a withdrawal that finds nothing.

A withdrawal FCM drops leaves a notification whose buttons answer `already`, `gone` or `changed`.

## Commitments

Task `6d62`. A Commitment that has no verdict asks for it **once, when its window ends**. The user
approved the notification and ruled on when it comes (2026-12-30). The desktop asks too
([Commitments on the desktop](#commitments-on-the-desktop)).

- **Which.** Every Commitment on the board, stored or a Habit's occurrence, each on its own, that is
  Unresolved, reads Live, and has a window: its own Time Scope or else the nearest one above it. So
  one that is judged, archived by hand, inside an archived Project, Domain, Task or Commitment, or
  Expired is not asked about. One without a window never is. A Commitment cannot be delegated or
  depended on. One in a cooldown is still asked about, as the app still takes its verdict.
- **When** (`push::rules::commitments::ask_at`, one pure function), for every kind of window:
  **as it ends**. A Day, Week or Month closes at the 02:00 day turn. A moment between midnight and
  06:00 moves to **06:00**, so those ask the next morning (the user's ruling). The shortest Verdict
  Window is counted in days, so a Commitment still takes its verdict at 06:00; one whose Verdict
  Window has run out by then does not ask.
- **After the window** it stays true until the Commitment is judged, archived or Expired, so a
  server that was down at the moment asks when it is back.
- **Once.** The fact `commitment:<id>` is recorded per device in `push_sent` like any other, so a
  restart does not ask again. Judged, it is forgotten; judged and cleared, it is news again, unless
  the user's own write made it so.
- **Beside the user's own write.** A Commitment whose moment lies after the previous look is told
  even when the look's origin is the user, since time made it true, not the user.
- **The first time** a phone that supports it registers, Commitments already waiting count as told.
- **Channel.** `commitment_due`, named "Commitments to judge", importance default. Text: "Kept or
  broken? *title*". The message's `task` field carries the Commitment's board key, and a tap selects
  it in the active tab.

### Ask later

`POST /push/reminders` `{key, minutes?}` marks this device's record of the fact as due again after
the phone's [snooze time](#snooze-time), which the phone sends as `minutes`. Left out (an older app)
or outside 5 to 1440 it is **one hour**; a server that does not know the field also takes an hour.
The reminder is sent at the first look after that, so up to five minutes late. The result says when,
with the day when it is not today.

- It lives on the server, so it survives a restart of either side, and asks this phone only.
- Judged, archived or Expired meanwhile: nothing is sent. The window ending first changes nothing,
  since the question still stands.
- The confirmation names the time ("I'll ask again at 23:05"), and the reminder has the same buttons,
  Ask later included.
- Pressed when the Commitment is no longer waiting, it answers `gone`.

## Tasks in progress

Task `6d62`. The user asked for this on 2026-12-30 and ruled on the points marked so; the rest is
(D). Phone only: the laptop shows nothing (the user's ruling, 2026-12-30).

A Task being worked on has **one notification, for as long as it is**. It is a state being
mirrored, not news.

- **Which** (`push::rules::progress`). An ordinary Task In Progress, a Habit occurrence included,
  and an Agentic Task in **Doing**, each Live. Not one that reads In Progress only from its
  sub-items (Compound, or a parent raised by them) (D): it was not set, and nothing could be
  pressed on it.
- **The deepest one only** (the user's ruling). A Task with a sub-task beneath it, at any depth, in
  progress or Doing has none: the sub-task has its own. When the last such sub-task leaves, the
  parent's appears if it is still in progress; when one starts, the parent's is withdrawn. A
  parent that had been snoozed is shown again as soon as its sub-task leaves (D): to the server it
  stopped being mirrored and started again.
- **Never without a button** (D). One whose Done and Pause are both refused (blocked, say) has no
  notification until one can be pressed.
- **Buttons** (the user's ruling). An ordinary Task: **Done** and **Pause**, which sets Started. An
  Agentic Task: **Done** only; nothing here hands it back to an agent. A button the app would
  refuse is not drawn. Neither needs the unlock. A press is the same checked write as any other
  ([A press](#a-press)), one step of the phone's undo history.
- **Several** are one notification each, grouped by Android (the user's ruling).
- **Silent.** Channel `task_progress`, "Tasks in progress", importance **low**: no sound, no
  vibration, no heads-up. It is ongoing. Android 14 and later let an ongoing notification be swiped
  away while the phone is unlocked.
- **Text** "In progress: *title*". A tap opens the Task. A rename does not reach a notification
  already shown (D).
- **Whoever started it.** It is sent after the user's own changes too, this phone's included
  ([Own actions](#own-actions) does not apply): a Task started on the laptop, or with **Start** on
  a notification, gets one.
- **Swiped away, it is snoozed** (the user's ruling, 2026-12-31, in place of "gone until the Task
  restarts": a Task in progress must not go stale). It is hidden for the
  [snooze time](#snooze-time). If the Task then still has one (in progress, the deepest, a button to
  press), it comes back silently with its title and buttons as they are now; swiped again, it is
  snoozed again. Each Task is snoozed on its own, and swiping the group snoozes each in it. It comes
  back sooner if the Task is set to In Progress anew, and not at all if the Task left progress
  meanwhile. Only a swipe snoozes: a press, a result leaving, a withdrawal and a redraw do not.
- **The server records that the phone has it** (`progress:<task>` in `push_sent`), so an edit, a
  reconnect or a restart of the server sends nothing again.
- **Put back** when the phone lost it some other way ([Lost notifications](#lost-notifications)).
- **Withdrawn** when the Task leaves In Progress or Doing by any means (Done, Started, To Do, an
  agent's write, undo, archiving, deletion): the server sends a silent message and forgets the
  record once FCM has taken it. A failed send is tried at the next look. The phone leaves a
  notification that is showing the result of a press to go by itself, so **Pause** reads "Paused"
  for [the set time](#how-long-a-result-stays) and then goes, with no Resume (the user's ruling).
  A press that finds the Task no longer in progress says so and goes too.
- **Delivery.** These messages are sent with **normal** priority: nothing about them is urgent, and
  FCM lowers the priority of an app whose high-priority messages show nothing. A dozing phone takes
  them when it wakes. The phone ignores a notification sent before the last withdrawal it saw, since
  FCM does not promise order.
- **On first support** the Tasks already in progress are shown (D), unlike the other events: they
  are what is going on now.
- **Gate.** Sent only to a phone that supports `task_progress`.

A withdrawal FCM drops leaves a notification whose buttons answer `already`, `gone` or `changed`.

### Lost notifications

A restart of the phone, an app update or a force stop takes notifications down, and a message sent
to a stopped app is never delivered. The server does not know, so the phone asks
([ADR 0022](../adr/0022-notification-action-buttons.md), decision 10).

- **When.** After the phone starts, after the app is updated, each time the app starts, which is
  the only sign after a force stop, and when a [snooze](#tasks-in-progress) ends. After a restart
  Android says so only once the phone has been unlocked, so they come back then.
- **What it says.** `POST /push/restore` `{kept}`: the Tasks in progress whose notification is
  showing, and those still snoozed. The phone stores only each snooze's end, by tag, so a restart or
  an update keeps a snooze, and one that ended while the phone was off is over at once.
- **What the server does.** It forgets this device's record of each Task **still in progress** that
  is not in `kept`, and looks again, so the usual message is sent, as the board is now. A Task that
  left progress is never sent again, and keeps its record until it is withdrawn.
- **No network, or no server.** The phone asks once it has a network, and again, waiting longer each
  time, until the server answers. Nothing is drawn meanwhile: nothing is drawn from an old copy.
- **Signed out**, or a server without the route: it does not ask again until the next of *When*.

## On the desktop

The desktop app shows a native notification for the same events while it is running, tray
included, in both modes. There is no FCM: the app is the device. Task `2df`; the user's ruling
(2026-11-13) is "same as the phone": whatever the phone's rules notify for, the desktop does too,
with the same defaults, generated Tasks included. Task `c13` added the phone's
[buttons](#buttons), [Undo](#undo-on-a-result) and [Commitments](#commitments) (the user's word,
2026-12-30). The one exception is [tasks in progress](#tasks-in-progress): the desktop shows
nothing for them (the user's ruling). Everything below marked **(D)** is the designer's default,
not the user's ruling.

- **Where it runs.** One service for the whole process (`src-tauri/src/notifications.rs`), fed from
  the one place every window is told of a change event (`commands::board::emit_board_change`). A
  window never triggers a notification, so several windows produce one.
- **Both modes follow change events** ([ADR 0020](../adr/0020-changed-nodes-and-board-hash.md)).
  In Standalone the publisher of #204 already derives after every write and every minute, so
  time-based events (Overdue, a generated occurrence, a lock lifting) arrive as events without a
  write. In Client mode the relayed events of the server's publisher are the same. No second
  derivation and no extra board load beyond the first one.
- **Rules.** The core's `arlesh_core::push::rules`. A `BoardView` keeps the few fields the rules
  read (Task title, generated, done; Overdue and archival; open questions; capacity blocks), is
  built from the first board and kept true by each event's changed nodes, and reads its facts with
  the same function the server's `observe` uses. `rules::desktop::DesktopNotifier` then runs
  `plan` against the device's own told-record. The lock is read off the board: a node carrying the
  derived `agent_capacity` block. (The server reads it off its agents; the two differ only for a
  locked agent with no open Agentic Task in its Claim, which the board shows no sign of.)
- **Told-already record.** Kept in memory in the one process, so a restart forgets it. The first
  board after startup counts as already told, as a new phone does: nothing is announced for what
  was true before. A fact is recorded when it is planned, whether or not it is shown (a switched-off
  event, an own action), and forgotten when it stops holding, so holding again is news. A board
  reload after a gap or a new run of the server is read like an event: what is new on it is told.
  Commitments are the exception ([Commitments on the desktop](#commitments-on-the-desktop)).
- **Own actions.** An event's `origin` says who caused it ([Own actions](#own-actions)): when it
  is `user` the notifier records what the event made true as told and shows nothing, whichever
  channel it is on. An event with no `origin` (an older host's) notifies. A board loaded after a gap
  carries no origin and tells what is new on it.
- **Switches.** Linux has no per-channel system toggle, so Settings → Notifications has one switch
  per event, defaulting to on, in `notifications.json` in the app's data directory (the phone's are
  Android's system channels; the server stores none). They are per device and never travel with the
  board.
- **Words.** The phone's (`push_strings.xml`), in English, titled *Arlesh*. An agent's question or
  review shows its text too, cut as the phone's is (D). Where the service reads markup, the text is
  escaped, so a title is never read as markup or a link.
- **Delivery.** On Linux the app speaks to the freedesktop notification service itself (`zbus`,
  which the app already links through its tray). On macOS and Windows Tauri's notification plugin
  shows the notification, with no buttons and no click, as before; Commitments are notified there
  too.
- **Showing.** Everything said to or heard from the notification service happens on one thread of
  its own, over one connection, never on the async runtime that follows the changes. Any number of
  notifications can wait for a press at once, and one that is never pressed costs an entry in a
  table, not a thread or a connection. A press is sent on a task of its own, so one that is slow
  holds up no other. One that cannot be shown is logged and changes nothing else.

### Commitments on the desktop

The [same rule](#commitments) for which and when, midnight to 06:00 included. There is no look
from a server, so the app looks once a minute. **Kept**, **Broken** and **Ask later**.

- **At the start** (the user's ruling, 2026-12-30), a waiting Commitment that came due while the
  app was closed, and that this device has not asked about, is asked about with the usual buttons.
  Older ones are not: a new or reset device, and the first start with this, raise none. So
  `notifications.json` keeps when what waits last changed (`commitments_seen_until`), written only
  as it changes, which covers a crash or a power cut.
- One already asked about and still without a verdict is asked again, once at each start, however
  its notification went: closed by quitting, lost in a crash, or dismissed (D).
- An **Ask later** that came due while the app was closed is asked at the start too; one still to
  come waits for its time.
- **Many at once** (D): up to four are each asked about. With more, the three whose windows ended
  last are, and one more notification counts the rest, with no buttons; a click on it opens the
  app. The phone has no such rule: the server sends one message each.
- **Client mode** asks the server for its board for this, and goes on asking until it answers, so
  one judged on the phone meanwhile is not asked about. The board kept from the last run is never
  used: no Commitment is told until the server's is in.
- Only Commitments are caught up. Every other event keeps the first-board rule above.
- **Ask later** writes nothing and asks no server (D): the server's reminder is for a registered
  phone. The desktop keeps the time itself, in `notifications.json`, so it survives a restart. It
  asks again after the desktop's [snooze time](#snooze-time), on this device only.

### Buttons on the desktop

The [phone's buttons](#buttons), decided by the same rules (`push::rules::actions`), except those
of a Task in progress. A desktop has no lock, so none asks for an unlock. Pressing one never opens
or focuses the app's board; where a text is needed and the notification has no field, a
[reply window](#the-reply-window) opens.

The app asks the service what it can do and offers only what will work:

| The service | What is offered |
| --- | --- |
| No `actions` | No buttons: the notification as it was before |
| `actions`, inline replies | All of them; **Reply** and **Request changes** open a text field in the notification |
| `actions`, no inline replies | **Reply…** and **Request changes…** open the [reply window](#the-reply-window) (the user's ruling, 2026-12-30) |

The service's `inline-reply` (a KDE extension) is taken at its word, with one exception (D): a
service that calls itself `quickshell` is treated as having none. Quickshell advertises it and
takes the action out of the button row, but the shell built on it has to draw the field, and the
user's does not, which would leave no way to reply at all.

A notification can have one inline reply: a question's **Reply**, a review's **Request changes**.

**Open** (D). A notification with buttons also carries the service's `default` action, run when the
notification itself is clicked. It is what keeps a click on the body from pressing the first
button, which some services do when there is no default. Some draw it as a button, so it is
labelled **Open** and does what a tap does on the phone: a question or review opens the Review
list, a Task or Commitment is selected in the active tab, the capacity lock raises the window.

**Reaching the window** (the user's ruling, 2026-12-30). Open, and a click on a question's body, go
to the workspace Arlesh's window is on, at that item; a window in the tray is shown first. Asking
for focus is not enough on Hyprland, where `misc:focus_on_activate` is off by default, so there the
app asks the compositor over its own socket to focus the window, found by its process and title,
and falls back to asking for focus (D). A new reply window asks the same way: a notification center
closing after the press hands focus back to the window that had it. The app asks until the window
has stayed the active one for half a second, for two seconds at most, and then leaves focus alone.
A kept text comes back with the caret after it.

A press that is about to show a window of Arlesh (**Reply…**, **Request changes…**, **Open**, a
click on a notification's body) first closes the desktop's notification menu, which would otherwise
stay above it (the user's ruling, 2026-12-31): where the service is quickshell's, the app runs `dms
ipc call notifications close`, waits a second at most, and opens the window whatever comes of it.
The buttons that act in place leave the menu open, so their result shows there. The user's Hyprland config is not changed.

### The reply window

The user's ruling (2026-12-30), where the service has no usable inline reply. **Reply…** or
**Request changes…** takes the notification down and opens a small window of Arlesh on the
workspace the user is on, with the cursor in its field. Its heading says what the text is sent as,
*Reply: the question's title* or *Request changes: the review's title* (the user's ruling,
2026-12-31), with the Task's title above it. Under it are the question's note or the review's
summary, scrolling when long, with **Send** and **Cancel**;
<kbd>Ctrl</kbd>+<kbd>Enter</kbd> sends and <kbd>Escape</kbd> cancels. Blank text sends nothing.

- **Send** is the press on the notification: the same [checked write](#a-press), one undo step. When
  it lands the window closes and the result shows as a notification with **Undo**, for the set
  time. When it does not, the window stays, says why in the notification's words, and keeps the
  text.
- **Cancel**, <kbd>Escape</kbd> or closing the window brings the notification back with its buttons.
  What was typed is kept for the next window on the same wait while the app runs (D).
- A question **answered or withdrawn elsewhere** while the window is open: it says so and can no
  longer send. No notification comes back.
- **One window per wait**; pressing again brings that one forward. The main window neither moves
  nor changes view.
- It is **not a board window**: it has no tabs, is not restored at the next start, is not in the
  tray's list, is left alone by hiding to the tray, and does not keep the app running once the last
  board window closes.
- It has a fixed size, 520 by 420 (D), which is what makes a tiling desktop float it, and is titled
  *Reply — Arlesh*, a second one open at once *Reply — Arlesh (2)*, since the compositor finds a
  window by its title.

### A press on the desktop

The [same checked write](#a-press) with the same outcomes. In Client mode it goes to the server's
`/push/actions` under this device's token; in Standalone it goes straight to the core, as one
Gesture, one step of this app's undo history. Either way it is the user's own write and notifies
nobody. Ctrl+Z in the app takes it back.

The notification reads *Sending…*, then the result, in the same place where the service keeps it
there. A service that closes a notification when a button is pressed shows the next one anew.

- A result that goes by itself does so after [the set time](#how-long-a-result-stays-on-the-desktop),
  and its **Undo** with it. A notice saying why nothing was written goes after 10 seconds.
  "Not sent" stays, with **Try again**. The app closes what goes by itself; the service's own
  timeout is not relied on.
- **Undo** reaches what the [phone's](#undo-on-a-result) does, **Ask later** included (it cancels
  the reminder). No **Undo** on **Unlock**.
- **Typed text** the server has not accepted is shown in the notification, and **Try again** sends
  it unchanged. It is held in memory only (D): quitting the app loses it.
- A notification the user dismisses is forgotten. Quitting the app closes the ones with buttons,
  so none is left that does nothing (D). A crash can leave one.

### Notifications overtaken on the desktop

The user's ruling, 2026-12-31: a notification goes when its wait is closed. Answered, released,
archived or deleted by anyone anywhere (this app, the phone, an agent), a question's or review's
notification is closed, silently, including one that has moved into the service's history. One
showing what a press on it came to stays its own time. An open [reply window](#the-reply-window)
says so and keeps what was typed. A review reopened, or a new one, notifies as before.

The same goes for a Commitment's question (the phone's [rule](#withdrawal), the count of missed
Commitments going once none it counted still waits) and for the capacity lock's, which the news
that it cleared replaces, and which is closed when that news is not shown: the user's own unlock,
or *Capacity lock cleared* switched off.

The same goes for a Task's *Overdue* and *new* notifications (the user's ruling, 2026-12-31) once
the Task is set **In Progress** (an agentic one **Doing**) or **Done** anywhere but in that
notification, or is skipped, archived or deleted. Started, On Agent and Review leave it, and so does a Task that reads In Progress only from its sub-items. It is not
told again for the same reason: a Task In Progress may still be Overdue, and pausing it, or undoing
the change, announces nothing.

*Overdue* is also closed once the Task is no longer Overdue (the user's ruling, 2027-01-01), and
becoming Overdue again notifies.

Linux only: elsewhere the app cannot take a notification down.

### How long a result stays on the desktop

The [phone's setting](#how-long-a-result-stays), on this device too: Settings → Notifications, whole
seconds from 1 to 30, **3** by default, in `notifications.json`, never synced. Linux only, since
only there does a result exist.

## Opening the Review list

Settled with the user on 2026-11-21: a notification of an agent's question or review opens the List
View on the Review preset ([List View](list-view.md)), with the Task that holds the question
selected and **the question's own answer box focused**, scrolled into view. The list draws each open
question or review of a Task as its own box (ADR 0021), the same boxes `Q` jumps between, so with two
open questions under one Task the one the notification is about is the one focused. The wait is named
by the push: its fact key and tag are `question:<wait>`, which the Android intent, the page's
`takeOpenedNotification()` and the desktop's `arlesh-open-review` event (`{task, wait}`) carry along.

- **Desktop.** A click raises and focuses the app's window (first window; shown again if it is in
  the tray) and shows a **List tab on the Review preset**: a new tab after the active one, unless a
  List tab on the Review preset over the whole board is already open, in which case that tab is
  switched to. The tab is an ordinary tab and is written down with the strip. The question's box is
  focused as `Q` focuses it.
- **Phone.** A tap replaces the active tab's view with the List View on the Review preset, over the
  whole board (it leaves a subtree it was in). There is no history to restore: Back does not return
  to the previous view. It works with the app running and from a cold start. The question's box is
  scrolled into view but **not focused**, so opening does not raise the keyboard.
- **Gone already.** A question answered or released by the time the notification is opened has no
  box: the list still opens, with its Task selected if the Task is still a row, nothing focused, and
  no error. The request for the box lapses after a few seconds.
