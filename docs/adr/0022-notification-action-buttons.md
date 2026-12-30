# ADR 0022: a notification's button is one checked write, sent by the app's own Rust

Status: accepted, 2026-12-30 (Task `6d62`). Behaviour:
[Notifications § Buttons](../spec/notifications.md#buttons) and
[§ Commitments](../spec/notifications.md#commitments). Builds on
[ADR 0014](0014-phone-push-notifications.md).

## Context

The user approved buttons on the phone's notifications and a new notification for Commitments
(2026-12-30). A button is pressed with the app closed, minutes or hours after the notification was
raised, on a phone that may be locked or offline.

What the code gives us:

- The status and verdict endpoints **toggle**: `POST /tasks/{id}/status?step=advance` cycles Done
  back to To Do, and `POST /commitments/{id}/verdict?press=kept` pressed twice clears the verdict.
  Neither says what state it was pressed on. A stale press or a retried request could undo a change.
- The server's address and token are files in the app's data directory (`mode.json`,
  `server-token`), read by Rust (`src-tauri/src/client_mode/{settings,vault}.rs`).
- A release build sets `usesCleartextTraffic=false`, while the server is normally plain HTTP on the
  user's tailnet. Android's HTTP stack refuses such a request. Rust's `reqwest` opens its own
  sockets and does not read the flag.
- A manifest receiver's process may be killed once `onReceive` returns, and `goAsync` allows under
  ten seconds ([broadcasts](https://developer.android.com/develop/background-work/background-tasks/broadcasts)).
- The one-press refusal of a **blocked** Task is in the frontend only; the core does not refuse it.

"Ruled" below marks the user's decisions. Everything else is the designer's.

## Decisions

### 1. Receiver, then WorkManager, then the app's Rust over HTTP

```
button -> PushActionReceiver -> PushActionWorker -> PushNative.act (JNI) -> POST /push/actions
          (shows "Sending…")    (unique work)       (reads url and token)
```

- `PushActionReceiver` is not exported and is reached by an explicit `PendingIntent`. It redraws the
  notification as *Sending…*, with no buttons, and enqueues unique work named by the tag.
- `PushActionWorker` runs the call off the main thread and draws the result. The work is expedited
  on API 31 and later (`RUN_AS_NON_EXPEDITED_WORK_REQUEST` when out of quota) and ordinary below
  it, where expedited work would need a foreground service and its own notification
  ([define work](https://developer.android.com/develop/background-work/background-tasks/persistent/getting-started/define-work)).
  It has no network constraint, so being offline is reported at once and never waited out.
- `PushNative.act(dataDir, request)` loads the app's library and calls one exported Rust function.
  That function reads the address and token, makes a current-thread runtime, calls
  `arlesh-backend`'s `HttpBackend`, and answers JSON. It starts no Tauri, window or Replica.
  A panic is caught and answered as a failure.

**The token never leaves Rust.** Intents, WorkManager data, push messages and logs carry the tag,
the action, the basis and a request id, and never the token or the server's address.

### 2. One new endpoint, `POST /push/actions`

Body `{key, action, basis?, text?}`, with the usual `X-Arlesh-Request-Id`. It runs
`arlesh_core::push::act` in one transaction, as one Gesture of the calling client. `act` checks,
then calls the writers the app's own gestures call. It adds no rule about Tasks, Commitments, waits
or agents.

Order of the checks, the first that applies wins:

| Check | Outcome |
| --- | --- |
| What the action asks for already holds | `already` (a success; nothing written) |
| The node is gone or archived, or the wait was released differently | `gone`, with what it now is |
| A field the action writes differs from `basis` | `changed`, with the notification's new content |
| The rules refuse it now (blocked, Compound, open sub-items) | `refused`, with the reason |
| Otherwise | written: `done` |

The outcomes are a `200` with a tag, not errors, so the phone can word each one. Because `already`
is read from the state, a retry after a lost answer is safe and no request id is stored.

`basis` holds only what the buttons write: a digest of a Task's status, and for the capacity lock
a digest of the set of hand locks. A wait and a Commitment need none: a wait is released once, and
a verdict is recorded only on an Unresolved Commitment.

### 3. The core decides which buttons to offer

`push::rules::actions::offer` is a pure function from the node's state to `(actions, basis)`. The
server puts both in the message; the phone draws what it is given and holds no rule. `act` runs the
same function again, so what is offered and what is accepted cannot drift apart.

### 4. The Commitment fact, and what a phone supports

The fact is `commitment:<id>`, compared and recorded like the others. Two additions:

- **A phone says what it supports** when it registers: `supports: ["actions", "commitment_due"]`, kept as one reserved `push_sent` row (`key = "supports"`), which no look forgets.
  A device without `commitment_due` is not sent Commitments. A device that gains it is taken to
  have been told of those already waiting, so an update does not release a flood. Registration
  happens on every start, so the row follows the installed app in both directions.
- **A time-made fact is told even beside the user's own write.** The fact carries the moment it
  became true. When a look's origin is the user, a Commitment whose moment lies after the previous
  look is still sent. Without this, a write in the same second as the window's end would lose the reminder.
  The other channels keep their accepted edge (*Mixed spans*).

### 5. "Ask later" is a value in `push_sent`

`POST /push/reminders` `{key}` sets the calling device's row for the fact to `later:<instant>`, one
hour ahead. A look treats such a row as told until the instant and as untold after it. If the
Commitment is judged meanwhile the fact stops holding, the row is forgotten and nothing is sent. It
is not a board write, so it goes through the push store under the notifier's lock, and undo does
not see it.

### 6. A Task in progress is a fact that is withdrawn

`progress:<task>` is compared and recorded like the other facts, so "swiped away" needs nothing from
the phone: the row says it was sent, and it is sent again only after the fact has stopped holding and
holds again. Three things differ. It is sent whatever the look's origin, the user's own included.
When it stops holding the look answers a **withdrawal** instead of forgetting the row, and the row
goes when FCM has accepted it. Its messages are normal priority. No foreground service: the
notification is only marked ongoing, so it takes no permission and no running process.

A service kept running to mirror the board was rejected: it needs a foreground service, its
permission and a connection of its own, for what one data message already does.

### 7. Undo names its step

A written press answers with the Gesture it made. `POST /push/undo` reverses that one Gesture,
wherever it stands in the client's history, and only while every row it wrote still reads as it left
it and the journal holds no later write to one, checked in the transaction that reverses it. The
journal is the source, not the stack, so a repeat finds the rows already restored and answers
`already`. Calling the ordinary undo was rejected: it takes whatever is newest, which after a press
in the app, or a second press, is another step.

An answer to an agent is undone the same way, which reopens its wait and so sends the agent
`reopened`. So that the answer comes back staged, the press writes it to `answer_drafts` with
journalling suppressed and then deletes that row as part of the step: reversing the step restores
it. A second write after the undo would have been another step, or none. One rule is checked beside the rows: the transaction is dropped if it would leave a wait
open under a Task that is done or archived.

A newer write to other rows that depends on this one, such as a parent finished because this Task
was, is not detected: the check is of rows, not of rules.

**Undo** shows for as long as its result does: a per-device setting, 3 seconds by default (the
user's ruling), 1 to 30 (D). It is in the app's own preferences, written by the settings page through
the activity's bridge and read as the result is drawn, so no web page or Rust runs for it. A server
setting was rejected: it is this phone's screen. Android 14 and earlier leave a replaced
notification's timer running, so what replaces a timed one and stays is posted with a far timer;
without it a short setting would take down *Sending…* or the restored notification.

### 8. The receiver checks the lock, not the action

The buttons that need the phone unlocked are not marked `setAuthenticationRequired`. For a marked
action Android 12 and later run the press through the lock screen's dismissal and then close the
notification shade, on an unlocked phone too, so *Sending…* and the result are not seen. The
receiver's `isDeviceLocked` check refuses a locked press instead, at the cost of pressing again after
unlocking.

### 9. No migration

`push_sent` already holds a key and a free text value per device.

### 10. A notification the phone lost is asked for again, not redrawn from a copy

Task `a6bc`. The server records `progress:<task>` once FCM has the message and never sends it again
by itself. Android takes notifications down on a restart and a force stop (and an update stops the
app), and delivers nothing to a stopped app. So an ongoing notification was gone for good.
Behaviour: [Notifications § Lost notifications](../spec/notifications.md#lost-notifications).

The phone posts `kept` (showing, or swiped away) to `POST /push/restore`; the server forgets the
record of every other Task still in progress and looks, and the ordinary path sends it.

- **The server is the only source of what is drawn.** Title, buttons and basis are the board's now,
  through `plan_all`, the dressing and the withdrawal ordering that exist. A Task that left progress
  cannot come back, with no rule on the phone.
- **The phone remembers swipes, not what it shows.** Android tells a swipe (`deleteIntent`) and not
  a clearing by the system, and what is showing can be read. A record of what was shown would miss
  a message sent while the app was stopped, which the server counts as delivered.
- **An old record is not trusted.** An app from before this heard no swipes, so when a device first
  says `task_restore` the server marks its `progress:` records `unheard` and never restores those.
  Sending them would bring back what was swiped away, against the user's ruling. No migration: the
  value is the free text `push_sent` has.
- **Only what holds is forgotten**, so a record the look still has to withdraw stays.

Rejected: **redrawing from a copy on the phone, then checking with the server.** It shows at once
and offline, but it shows titles and buttons of a state that may be gone, needs the same request to
check, and keeps Task titles in another file. Rejected: **forgetting every record on registration.**
Registration runs only when the page does, not after a restart, and it cannot tell a swipe.

The cost: nothing shows until the server is reachable. A swiped Task that left progress and was set
again while the app was stopped stays away, both messages being lost.

## Rejected

- **Kotlin calling HTTP.** Refused in a release build for a plain-HTTP server, unless cleartext is
  allowed for the whole app. It would also be a second client, a second error model and a second
  reader of the token.
- **A bare receiver with `goAsync`.** Under ten seconds, less than one connect timeout on a sleeping
  tailnet. A process killed there leaves *Sending…* on the screen for ever.
- **Starting the whole app or its Replica.** Seconds of work and a whole board, for one request.
- **Opening the app for every button.** That is what the tap does already, and it is what the user
  asked to avoid.
- **The existing endpoints as they are.** They toggle and carry no expected state (*Context*).
- **Reading, comparing and writing from the phone.** Two requests with a gap between them: a race.
- **A queue of presses for when the phone is back online.** The user ruled out an offline queue for
  Client mode, and a press sent hours later acts on a board nobody was looking at.
- **A stored table of request ids.** The state answers the same question without a migration.
- **An alarm on the phone for "Ask later".** It is lost on a force stop and needs re-arming after a
  restart, an exact one needs a special permission on Android 12 and later, and it would ask about
  a Commitment already judged on the laptop.

## Consequences

- The app gains a WorkManager dependency, one JNI entry and a proguard rule for it.
- The JNI entry shares the app's TLS set-up, and on Android that set-up does not do `https`:
  `reqwest` verifies certificates with `rustls-platform-verifier`, which needs an Android context
  and a Java class in the APK, and nothing in the app gives it either. So Client mode on a phone
  reaches only a plain-`http` server today, buttons or not. The entry catches the panic and answers
  a failure; giving the verifier what it needs is a change to the app as a whole, not to this.
- A question's or review's text now passes through Google's servers, as Task titles already do.
- A notification handled elsewhere is not withdrawn (designed as a separable step, not built), a
  Task in progress excepted. The buttons do not depend on it.
