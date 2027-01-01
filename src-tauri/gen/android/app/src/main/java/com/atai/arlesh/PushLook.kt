package com.atai.arlesh

/**
 * What a notification shows: the choice only, in plain Kotlin so it runs in a unit test.
 * `PushNotifications` words and draws it. The server decides which buttons there are
 * (`docs/spec/notifications.md`, *Buttons*); nothing here holds a rule about the board.
 */

/** A button this app can draw. An id it does not know is left out. */
enum class Button(
  val id: String,
  val needsUnlock: Boolean,
  val needsText: Boolean = false,
  /** Whether it takes a press back. */
  val undoes: Boolean = false,
) {
  DONE("done", false),
  START("start", false),
  PAUSE("pause", false),
  SKIP("skip", false),
  KEPT("kept", false),
  BROKEN("broken", false),
  ASK_LATER("ask_later", false),
  APPROVE("approve", true),
  REQUEST_CHANGES("request_changes", true, needsText = true),
  REPLY("reply", true, needsText = true),
  UNLOCK("unlock", true),
  /** On a result: takes the press back. The server never offers either of these. */
  UNDO("undo", false, undoes = true),
  /** **Undo** of an answer to an agent, which needs the unlock as the answer did. */
  UNDO_ANSWER("undo_answer", true, undoes = true);

  companion object {
    fun of(id: String?): Button? = entries.firstOrNull { it.id == id }
  }
}

/** What one message told, and what a redraw needs of it. */
data class Notice(
  val channel: String,
  val tag: String,
  val task: String?,
  val title: String?,
  val actions: List<String>,
  val basis: String?,
  /** `question` or `review`, on an agent's wait. */
  val kind: String? = null,
  /** Whether the review links a pull request. */
  val merges: Boolean = false,
  /** The question's or review's text. */
  val body: String? = null,
  /** Whether that text was cut to fit the message. */
  val cut: Boolean = false,
  /** On a result: the step the press named, for **Undo**. None for an **Ask later**. */
  val step: String? = null,
) {
  /** The notice as the message's own string fields, to travel in an intent or a work request. */
  fun fields(): Map<String, String> = buildMap {
    put("channel", channel)
    put("tag", tag)
    task?.let { put("task", it) }
    title?.let { put("title", it) }
    if (actions.isNotEmpty()) put("actions", actions.joinToString(","))
    basis?.let { put("basis", it) }
    kind?.let { put("kind", it) }
    if (merges) put("merges", "1")
    body?.let { put("body", it) }
    if (cut) put("cut", "1")
    step?.let { put("step", it) }
  }

  companion object {
    /** The notice `fields` hold, or null without a channel and a tag. */
    fun of(fields: Map<String, String>): Notice? {
      val channel = fields["channel"] ?: return null
      val tag = fields["tag"] ?: return null
      val actions = fields["actions"]?.split(",").orEmpty()
      return Notice(
        channel = channel,
        tag = tag,
        task = fields["task"],
        title = fields["title"],
        actions = actions,
        basis = fields["basis"],
        kind = fields["kind"],
        merges = fields["merges"] == "1",
        body = fields["body"],
        cut = fields["cut"] == "1",
        step = fields["step"],
      )
    }
  }
}

/** The answer to a press, as `PushNative.act` gives it. */
data class Reply(
  val outcome: String,
  val what: String? = null,
  val verdict: String? = null,
  val reason: String? = null,
  val message: String? = null,
  val title: String? = null,
  val actions: List<String>? = null,
  val basis: String? = null,
  val resetsAt: String? = null,
  /** When **Ask later** asks again. */
  val asksAt: String? = null,
  /** The write's undo step, when it can be taken back. */
  val step: String? = null,
  /** The text of a staged answer the press did not send. */
  val unsent: String? = null,
)

/** Where a notification is in a press's life. */
sealed class State {
  /** As the server's message arrived. */
  object Fresh : State()
  object Sending : State()
  data class Answered(val pressed: Button, val reply: Reply) : State()
  /** Android ran the work too long after the press. */
  data class TooLate(val pressed: Button) : State()
  /** A button that needs the unlock, pressed on a locked phone. */
  data class Locked(val pressed: Button) : State()
  /** A reply or a note was sent with nothing in it. */
  object Empty : State()
}

/** What happened, for `PushNotifications` to word. */
enum class Line {
  SENDING, DONE, STARTED, PAUSED, SKIPPED, KEPT, BROKEN, ASK_AGAIN_AT, APPROVED, CHANGES_REQUESTED, REPLIED, NOTHING_TYPED,
  UNLOCKED, UNLOCKED_BUT_LIMITED, CHANGED, UNDONE, NOT_UNDONE,
  GONE_NOT_THERE, GONE_ANSWERED, GONE_JUDGED_KEPT, GONE_JUDGED_BROKEN,
  REFUSED_BLOCKED, REFUSED_COMPOUND, REFUSED_OPEN_SUB_ITEMS, REFUSED_HELD_BY_AGENT,
  REFUSED_NO_SPEC, REFUSED_NO_HAND_LOCK, REFUSED_BY_WRITER, REFUSED,
  NOT_REACHED, SERVER_FAILED, SIGNED_OUT, SERVER_TOO_OLD, APP_TOO_OLD, TOO_LATE, UNLOCK_FIRST,
}

/**
 * A notification to draw: `notice` (as it now reads) under `line`, with `buttons` in order, `retry`
 * being the one labelled *Try again*. `typed` is a text the server has not accepted: it is shown,
 * and *Try again* sends it unchanged.
 */
data class Look(
  val notice: Notice,
  val line: Line? = null,
  val argument: String? = null,
  val buttons: List<Button> = emptyList(),
  val retry: Button? = null,
  val silent: Boolean = true,
  val goesAfterMillis: Long? = null,
  val typed: String? = null,
  /** Whether this is a press on its way, or a result that goes by itself. */
  val passing: Boolean = false,
  /** A staged answer the press did not send, shown so it is not lost without a word. */
  val unsent: String? = null,
) {
  /**
   * Whether it stands for a Task still in progress: ongoing, silent and grouped with the rest. Only
   * a swipe of such a one snoozes it: nothing else that takes a notification away does.
   */
  val mirrors: Boolean
    get() = notice.channel == PushLook.PROGRESS_CHANNEL && !passing && buttons.none { it.undoes }
  /** Whether the text shown under the line is only part of it. */
  val cut: Boolean get() = notice.cut
  /**
   * Whether it says what a press came to and still has something to give: **Undo**, or a staged
   * answer nobody sent. A withdrawal leaves such a one.
   */
  val result: Boolean get() = buttons.any { it.undoes } || unsent != null
}

/** What a withdrawal does to the notification showing under its tag. */
enum class Withdrawn {
  /** It is a press on its way or what one came to, which goes in its own time. */
  KEEP,
  /** It holds a text the server never took: it now says the wait is closed, beside that text. */
  SAY_ANSWERED,
  TAKE_DOWN,
}

object PushLook {
  const val PROGRESS_CHANNEL = "task_progress"
  private const val OVERDUE_CHANNEL = "task_overdue"
  private const val NEW_CHANNEL = "task_generated"
  /** How the tag of a Task in progress starts. */
  private const val PROGRESS_TAG = "progress:"
  /** The snooze time in minutes unless the device says otherwise, and what it may say. */
  private const val DEFAULT_SNOOZE_MINUTES = 60
  private val SNOOZE_MINUTES = 5..1440
  private const val MAX_BUTTONS = 3
  private const val STALE_AFTER_MILLIS = 120_000L
  /** How long a result stays, in seconds, unless the device says otherwise, and what it may say. */
  private const val DEFAULT_STAYS_SECONDS = 3
  private val STAYS_SECONDS = 1..30
  private const val GONE_STAYS_MILLIS = 10_000L
  /** A timer no notification lives to see. */
  const val OUTLIVES_MILLIS = 30L * 24 * 60 * 60 * 1000

  /** How long a result stays, from the seconds the device holds; `null` when it holds none. */
  fun staysSeconds(stored: Int?): Int = (stored ?: DEFAULT_STAYS_SECONDS).coerceIn(STAYS_SECONDS)

  /** [staysSeconds] in milliseconds. */
  fun staysMillis(stored: Int?): Long = staysSeconds(stored) * 1000L

  /**
   * The timer to post with. Android 14 and earlier keep a replaced notification's timer running,
   * which would take down what replaced it, so what stays puts a far one in its place.
   */
  fun timeout(goesAfter: Long?, shownTimeout: Long): Long? =
    goesAfter ?: OUTLIVES_MILLIS.takeIf { shownTimeout > 0 }

  /** Whether a press taken at `pressedAt` is too old to send at `now`; both count from boot. */
  fun tooLate(pressedAt: Long, now: Long): Boolean =
    now < pressedAt || now - pressedAt > STALE_AFTER_MILLIS

  /**
   * Whether a message sent at `sentAt` is older than the last withdrawal of its tag: FCM does not
   * promise order, and a late one would put up a notification nothing takes down.
   */
  fun outdated(sentAt: Long, withdrawnAt: Long): Boolean = sentAt < withdrawnAt

  /**
   * Whether the summary that groups the Tasks in progress is wanted: while any of them is shown.
   * `shown` are the tags shown now; `posted` is being put up in the group and `left` taken from it.
   */
  fun summaryWanted(shown: Set<String>, posted: String?, left: String?): Boolean =
    (shown - setOfNotNull(left) + setOfNotNull(posted)).isNotEmpty()

  /** The snooze time from the minutes the device holds: missing or out of range, an hour. */
  fun snoozeMinutes(stored: Int?): Int =
    stored?.takeIf { it in SNOOZE_MINUTES } ?: DEFAULT_SNOOZE_MINUTES

  /**
   * Whether a snooze ending at `until` still hides its Task at `now`, both by the wall clock, which
   * outlives a restart. One further off than the longest snooze means the clock was set back; one
   * running keeps its end when the setting changes.
   */
  fun snoozing(until: Long, now: Long): Boolean =
    until - now in 1..SNOOZE_MINUTES.last * 60_000L

  /**
   * What a phone that may be missing notifications tells the server it has: the Tasks in progress
   * among the tags `shown`, and those still snoozed at `now`, by when each snooze ends. The rest
   * are sent again.
   */
  fun kept(shown: List<String>, ends: Map<String, Long>, now: Long): List<String> {
    val snoozed = ends.filterValues { snoozing(it, now) }.keys.sorted()
    return (shown.filter { it.startsWith(PROGRESS_TAG) } + snoozed).distinct()
  }

  /** Whether asking for lost notifications is tried again after `outcome`. */
  fun asksAgain(outcome: String): Boolean = outcome == "not_reached" || outcome == "failed"

  /** Whether `tag` is a Task in progress's: the news of a Task has a tag of its own. */
  fun isProgress(tag: String): Boolean = tag.startsWith(PROGRESS_TAG)

  /**
   * The channel to show a message of `channel` on. A Task born Overdue comes as one message
   * standing for both (`alsoNew`): it is shown as a new Task when the user switched Overdue off.
   */
  fun channelOf(channel: String, alsoNew: Boolean, switchedOff: (String) -> Boolean): String =
    if (alsoNew && channel == OVERDUE_CHANNEL && switchedOff(OVERDUE_CHANNEL)) NEW_CHANNEL
    else channel

  /** Whether news on `channel` ends what its tag showed: the lock cleared, after the lock set. */
  fun supersedes(channel: String): Boolean = channel == "capacity_cleared"

  /** What a withdrawal does, from how the notification showing was drawn. */
  fun onWithdrawal(passing: Boolean, result: Boolean, unsentText: Boolean): Withdrawn = when {
    passing -> Withdrawn.KEEP
    unsentText -> Withdrawn.SAY_ANSWERED
    result -> Withdrawn.KEEP
    else -> Withdrawn.TAKE_DOWN
  }

  /** A wait closed elsewhere while `typed` was not yet taken: it stays until read, to be copied. */
  fun answeredElsewhere(notice: Notice, typed: String): Look =
    Look(notice, Line.GONE_ANSWERED, typed = typed)

  /** Whether a typed text is still the phone's to keep after `reply`: the server took none. */
  fun keepsText(reply: Reply): Boolean = reply.outcome != "done" && reply.outcome != "already"

  /** `stays` is how long a result stays before it goes by itself, and its **Undo** with it. */
  fun of(
    notice: Notice,
    state: State,
    typed: String? = null,
    stays: Long = staysMillis(null),
    today: String = "",
  ): Look {
    val drawn = drawn(notice, state, typed, stays, today)
    // A Task in progress is never shown with nothing to press.
    val left = notice.channel == PROGRESS_CHANNEL && drawn.buttons.isEmpty() &&
      drawn.goesAfterMillis == null && drawn.line != null && drawn.line != Line.SENDING
    val look = if (left) drawn.copy(goesAfterMillis = GONE_STAYS_MILLIS) else drawn
    val passing = state == State.Sending || look.goesAfterMillis != null
    return look.copy(
      passing = passing,
      silent = look.silent || notice.channel == PROGRESS_CHANNEL,
    )
  }

  private fun drawn(
    notice: Notice,
    state: State,
    typed: String?,
    stays: Long,
    today: String,
  ): Look = when (state) {
    State.Fresh -> Look(notice, buttons = offered(notice), silent = false)
    State.Sending -> Look(notice, Line.SENDING)
    State.Empty -> Look(notice, Line.NOTHING_TYPED, buttons = offered(notice))
    is State.Locked ->
      if (state.pressed.undoes) {
        Look(notice, Line.UNLOCK_FIRST, buttons = listOf(state.pressed))
      } else if (typed == null) Look(notice, Line.UNLOCK_FIRST, buttons = offered(notice))
      else retrying(notice, Line.UNLOCK_FIRST, state.pressed).copy(typed = typed)
    is State.TooLate -> retrying(notice, Line.TOO_LATE, state.pressed).copy(typed = typed)
    is State.Answered -> if (state.pressed.undoes) {
      undone(notice, state.pressed, state.reply)
    } else {
      val look = answered(notice, state.pressed, state.reply, stays, today)
      // A text nobody took stays on the screen until it is read.
      if (typed == null || !keepsText(state.reply)) look
      else look.copy(typed = typed, goesAfterMillis = null)
    }
  }

  private fun offered(notice: Notice): List<Button> =
    notice.actions.mapNotNull { Button.of(it) }.take(MAX_BUTTONS)

  /** The same buttons, the one that failed first and labelled *Try again*. */
  private fun retrying(notice: Notice, line: Line, pressed: Button): Look {
    // Only the undo: the result it stands on has its write already.
    if (pressed.undoes) {
      return Look(notice, line, buttons = listOf(pressed), retry = pressed)
    }
    val others = offered(notice).filter { it != pressed }
    val buttons = (listOf(pressed) + others).take(MAX_BUTTONS)
    return Look(notice, line, buttons = buttons, retry = pressed)
  }

  /** What **Undo** came to. Taken back, the notification is as it arrived, buttons and all. */
  private fun undone(notice: Notice, pressed: Button, reply: Reply): Look {
    val before = notice.copy(step = null)
    return when (reply.outcome) {
      "undone", "already" -> Look(before, Line.UNDONE, buttons = offered(before))
      "stale" -> Look(before, Line.NOT_UNDONE, goesAfterMillis = GONE_STAYS_MILLIS)
      "signed_out" -> Look(notice, Line.SIGNED_OUT)
      "server_too_old" -> Look(notice, Line.SERVER_TOO_OLD)
      "app_too_old" -> Look(notice, Line.APP_TOO_OLD)
      "not_reached" -> retrying(notice, Line.NOT_REACHED, pressed)
      else -> retrying(notice, Line.SERVER_FAILED, pressed)
    }
  }

  /** A result that stays long enough to be undone. */
  private fun undoable(
    notice: Notice,
    pressed: Button,
    stays: Long,
    line: Line,
    argument: String? = null,
  ): Look {
    val undo = if (pressed.needsUnlock) Button.UNDO_ANSWER else Button.UNDO
    return Look(
      notice, line, argument, buttons = listOf(undo), goesAfterMillis = stays,
    )
  }

  private fun answered(
    notice: Notice,
    pressed: Button,
    reply: Reply,
    stays: Long,
    today: String,
  ): Look =
    when (reply.outcome) {
      "done", "already" -> succeeded(notice, pressed, reply, stays, today)
      "gone" -> Look(notice, gone(reply), goesAfterMillis = GONE_STAYS_MILLIS)
      "changed" -> redrawn(notice.copy(title = reply.title ?: notice.title), reply, Line.CHANGED)
      "refused" -> redrawn(notice, reply, refusal(reply.reason))
        .copy(argument = reply.message.takeIf { reply.reason == "writer" })
      "not_reached" -> retrying(notice, Line.NOT_REACHED, pressed)
      "signed_out" -> Look(notice, Line.SIGNED_OUT)
      "server_too_old" -> Look(notice, Line.SERVER_TOO_OLD)
      "app_too_old" -> Look(notice, Line.APP_TOO_OLD)
      // `failed`, `rejected`, and any outcome a later version adds.
      else -> retrying(notice, Line.SERVER_FAILED, pressed)
    }

  private fun succeeded(
    notice: Notice,
    pressed: Button,
    reply: Reply,
    stays: Long,
    today: String,
  ): Look {
    // The lock is not lifted while a usage window holds it, so that stays on the screen.
    reply.resetsAt?.let {
      return Look(notice, Line.UNLOCKED_BUT_LIMITED, argument = clock(it))
    }
    // Ask later wrote nothing on the board: its undo cancels the reminder, and needs no step.
    reply.asksAt?.let {
      // With the day too when it is another one: a snooze may be a whole day long.
      val at = if (today.isNotEmpty() && it.startsWith(today)) clock(it).takeLast(5) else clock(it)
      return undoable(notice.copy(step = null), pressed, stays, Line.ASK_AGAIN_AT, at)
    }
    val line = when (pressed) {
      Button.DONE -> Line.DONE
      Button.START -> Line.STARTED
      Button.PAUSE -> Line.PAUSED
      Button.SKIP -> Line.SKIPPED
      Button.KEPT -> Line.KEPT
      Button.BROKEN -> Line.BROKEN
      // Always answered with the time, above.
      Button.ASK_LATER -> Line.ASK_AGAIN_AT
      Button.APPROVE -> Line.APPROVED
      Button.REQUEST_CHANGES -> Line.CHANGES_REQUESTED
      Button.REPLY -> Line.REPLIED
      Button.UNLOCK -> Line.UNLOCKED
      // Answered by `undone`.
      Button.UNDO, Button.UNDO_ANSWER -> Line.UNDONE
    }
    reply.step?.let {
      val look = undoable(notice.copy(step = it), pressed, stays, line)
      // One that names text nobody sent stays until it is read.
      return if (reply.unsent == null) look
      else look.copy(unsent = reply.unsent, goesAfterMillis = null)
    }
    return Look(notice, line, goesAfterMillis = stays)
  }

  /** `2026-12-30T18:05:00` as `12-30 18:05`. */
  private fun clock(instant: String): String =
    if (instant.length >= 16) instant.substring(5, 16).replace('T', ' ') else instant

  private fun redrawn(notice: Notice, reply: Reply, line: Line): Look {
    val now = notice.copy(actions = reply.actions.orEmpty(), basis = reply.basis)
    return Look(now, line, buttons = offered(now))
  }

  private fun gone(reply: Reply): Line = when {
    reply.what == "answered" -> Line.GONE_ANSWERED
    reply.what == "judged" && reply.verdict == "kept" -> Line.GONE_JUDGED_KEPT
    reply.what == "judged" -> Line.GONE_JUDGED_BROKEN
    else -> Line.GONE_NOT_THERE
  }

  private fun refusal(reason: String?): Line = when (reason) {
    "blocked" -> Line.REFUSED_BLOCKED
    "compound" -> Line.REFUSED_COMPOUND
    "open_sub_items" -> Line.REFUSED_OPEN_SUB_ITEMS
    "held_by_agent" -> Line.REFUSED_HELD_BY_AGENT
    "no_spec" -> Line.REFUSED_NO_SPEC
    "no_hand_lock" -> Line.REFUSED_NO_HAND_LOCK
    "writer" -> Line.REFUSED_BY_WRITER
    else -> Line.REFUSED
  }
}
