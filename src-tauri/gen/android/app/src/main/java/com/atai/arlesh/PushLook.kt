package com.atai.arlesh

/**
 * What a notification shows: the choice only, in plain Kotlin so it runs in a unit test.
 * `PushNotifications` words and draws it. The server decides which buttons there are
 * (`docs/spec/notifications.md`, *Buttons*); nothing here holds a rule about the board.
 */

/** A button this app can draw. An id it does not know is left out. */
enum class Button(val id: String, val needsUnlock: Boolean) {
  DONE("done", false),
  START("start", false),
  SKIP("skip", false),
  UNLOCK("unlock", true);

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
) {
  /** The notice as the message's own string fields, to travel in an intent or a work request. */
  fun fields(): Map<String, String> = buildMap {
    put("channel", channel)
    put("tag", tag)
    task?.let { put("task", it) }
    title?.let { put("title", it) }
    if (actions.isNotEmpty()) put("actions", actions.joinToString(","))
    basis?.let { put("basis", it) }
  }

  companion object {
    /** The notice `fields` hold, or null without a channel and a tag. */
    fun of(fields: Map<String, String>): Notice? {
      val channel = fields["channel"] ?: return null
      val tag = fields["tag"] ?: return null
      val actions = fields["actions"]?.split(",").orEmpty()
      return Notice(channel, tag, fields["task"], fields["title"], actions, fields["basis"])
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
  object Locked : State()
}

/** What happened, for `PushNotifications` to word. */
enum class Line {
  SENDING, DONE, STARTED, SKIPPED, UNLOCKED, UNLOCKED_BUT_LIMITED, CHANGED,
  GONE_NOT_THERE, GONE_ANSWERED, GONE_JUDGED_KEPT, GONE_JUDGED_BROKEN,
  REFUSED_BLOCKED, REFUSED_COMPOUND, REFUSED_OPEN_SUB_ITEMS, REFUSED_HELD_BY_AGENT,
  REFUSED_NO_SPEC, REFUSED_NO_HAND_LOCK, REFUSED_BY_WRITER, REFUSED,
  NOT_REACHED, SERVER_FAILED, SIGNED_OUT, SERVER_TOO_OLD, APP_TOO_OLD, TOO_LATE, UNLOCK_FIRST,
}

/**
 * A notification to draw: `notice` (as it now reads) under `line`, with `buttons` in order, `retry`
 * being the one labelled *Try again*.
 */
data class Look(
  val notice: Notice,
  val line: Line? = null,
  val argument: String? = null,
  val buttons: List<Button> = emptyList(),
  val retry: Button? = null,
  val silent: Boolean = true,
  val goesAfterMillis: Long? = null,
)

object PushLook {
  private const val MAX_BUTTONS = 3
  private const val STALE_AFTER_MILLIS = 120_000L
  private const val DONE_STAYS_MILLIS = 5_000L
  private const val GONE_STAYS_MILLIS = 10_000L

  /** Whether a press taken at `pressedAt` is too old to send at `now`; both count from boot. */
  fun tooLate(pressedAt: Long, now: Long): Boolean =
    now < pressedAt || now - pressedAt > STALE_AFTER_MILLIS

  fun of(notice: Notice, state: State): Look = when (state) {
    State.Fresh -> Look(notice, buttons = offered(notice), silent = false)
    State.Sending -> Look(notice, Line.SENDING)
    State.Locked -> Look(notice, Line.UNLOCK_FIRST, buttons = offered(notice))
    is State.TooLate -> retrying(notice, Line.TOO_LATE, state.pressed)
    is State.Answered -> answered(notice, state.pressed, state.reply)
  }

  private fun offered(notice: Notice): List<Button> =
    notice.actions.mapNotNull { Button.of(it) }.take(MAX_BUTTONS)

  /** The same buttons, the one that failed first and labelled *Try again*. */
  private fun retrying(notice: Notice, line: Line, pressed: Button): Look {
    val others = offered(notice).filter { it != pressed }
    val buttons = (listOf(pressed) + others).take(MAX_BUTTONS)
    return Look(notice, line, buttons = buttons, retry = pressed)
  }

  private fun answered(notice: Notice, pressed: Button, reply: Reply): Look =
    when (reply.outcome) {
      "done", "already" -> succeeded(notice, pressed, reply)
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

  private fun succeeded(notice: Notice, pressed: Button, reply: Reply): Look {
    // The lock is not lifted while a usage window holds it, so that stays on the screen.
    reply.resetsAt?.let {
      return Look(notice, Line.UNLOCKED_BUT_LIMITED, argument = clock(it))
    }
    val line = when (pressed) {
      Button.DONE -> Line.DONE
      Button.START -> Line.STARTED
      Button.SKIP -> Line.SKIPPED
      Button.UNLOCK -> Line.UNLOCKED
    }
    return Look(notice, line, goesAfterMillis = DONE_STAYS_MILLIS)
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
