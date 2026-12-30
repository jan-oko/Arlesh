package com.atai.arlesh

import android.content.Context

/**
 * The Tasks in progress whose notification the user swiped away, each with when its snooze ends.
 * It is all the phone keeps of them: what to draw then comes from the server.
 */
object PushSnoozes {
  /** Snoozes `tag` from now, and has the phone ask for it when the snooze ends. */
  fun start(context: Context, tag: String) {
    val length = PushNotifications.snoozeMinutes(context) * 60_000L
    snoozes(context).edit().putLong(tag, System.currentTimeMillis() + length).apply()
    PushRestoreWorker.askWhenSnoozeEnds(context, tag, length)
  }

  fun end(context: Context, tag: String) {
    snoozes(context).edit().remove(tag).apply()
  }

  /** When each snooze ends, by tag; one that has ended is still here until its tag is shown. */
  fun ends(context: Context): Map<String, Long> =
    snoozes(context).all.mapNotNull { (tag, until) -> (until as? Long)?.let { tag to it } }.toMap()

  private fun snoozes(context: Context) =
    context.getSharedPreferences("arlesh_push_snoozed", Context.MODE_PRIVATE)
}
