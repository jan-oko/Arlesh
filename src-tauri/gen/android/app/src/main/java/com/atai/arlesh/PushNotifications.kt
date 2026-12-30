package com.atai.arlesh

import android.Manifest
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat

/**
 * Words and draws a [Look]: the first drawing of a message, *Sending…*, and what a press came to,
 * all under the fact's tag, so each replaces the last.
 */
object PushNotifications {
  fun post(context: Context, look: Look) {
    val notice = look.notice
    if (!PushChannels.exists(notice.channel) || !canPost(context)) return
    val subject = PushChannels.text(context, notice.channel, notice.title) ?: return
    PushChannels.ensure(context)
    val line = look.line?.let { word(context, it, look.argument) }
    val builder = NotificationCompat.Builder(context, notice.channel)
      .setSmallIcon(R.drawable.ic_stat_arlesh)
      .setContentTitle(context.getString(R.string.app_name))
      .setContentText(line ?: subject)
      .setStyle(
        NotificationCompat.BigTextStyle()
          .bigText(listOfNotNull(line, subject).joinToString("\n"))
      )
      .setContentIntent(open(context, notice))
      .setAutoCancel(true)
      .setSilent(look.silent)
    look.goesAfterMillis?.let { builder.setTimeoutAfter(it) }
    for (button in look.buttons) {
      builder.addAction(action(context, notice, button, button == look.retry))
    }
    NotificationManagerCompat.from(context).notify(notice.tag, 0, builder.build())
  }

  private fun canPost(context: Context): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
      ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
        PackageManager.PERMISSION_GRANTED

  /** A tap on the notification itself: the app, at the Task or at the Review list. */
  private fun open(context: Context, notice: Notice): PendingIntent {
    val intent = Intent(context, MainActivity::class.java).apply {
      // Explicit and immutable: no other app can send the link, or change what it opens.
      flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
      putExtra(PushBridge.CHANNEL_EXTRA, notice.channel)
      notice.task?.let { putExtra(PushBridge.TASK_EXTRA, it) }
      // A question's tag is `question:<wait>`: the wait the page focuses.
      if (notice.channel == "agent_question") {
        putExtra(PushBridge.WAIT_EXTRA, notice.tag.removePrefix("question:"))
      }
    }
    return PendingIntent.getActivity(
      context, notice.tag.hashCode(), intent,
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
  }

  private fun action(
    context: Context,
    notice: Notice,
    button: Button,
    retry: Boolean,
  ): NotificationCompat.Action {
    val intent = Intent(context, PushActionReceiver::class.java).apply {
      // The data tells one button's intent from another's: extras alone do not.
      data = Uri.parse("arlesh-press:${Uri.encode(notice.tag)}/${button.id}")
      putExtra(PushActionReceiver.BUTTON_EXTRA, button.id)
      for ((name, value) in notice.fields()) putExtra(name, value)
    }
    val press = PendingIntent.getBroadcast(
      context, "${notice.tag}/${button.id}".hashCode(), intent,
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
    val label = if (retry) R.string.push_try_again else label(button)
    return NotificationCompat.Action.Builder(0, context.getString(label), press)
      // Android 12 and later ask for the unlock themselves; the receiver checks on every version.
      .setAuthenticationRequired(button.needsUnlock)
      .setShowsUserInterface(false)
      .build()
  }

  private fun label(button: Button): Int = when (button) {
    Button.DONE -> R.string.push_button_done
    Button.START -> R.string.push_button_start
    Button.SKIP -> R.string.push_button_skip
    Button.UNLOCK -> R.string.push_button_unlock
  }

  private fun word(context: Context, line: Line, argument: String?): String {
    val id = when (line) {
      Line.SENDING -> R.string.push_sending
      Line.DONE -> R.string.push_done
      Line.STARTED -> R.string.push_started
      Line.SKIPPED -> R.string.push_skipped
      Line.UNLOCKED -> R.string.push_unlocked
      Line.UNLOCKED_BUT_LIMITED -> R.string.push_unlocked_but_limited
      Line.CHANGED -> R.string.push_changed
      Line.GONE_NOT_THERE -> R.string.push_gone_not_there
      Line.GONE_ANSWERED -> R.string.push_gone_answered
      Line.GONE_JUDGED_KEPT -> R.string.push_gone_judged_kept
      Line.GONE_JUDGED_BROKEN -> R.string.push_gone_judged_broken
      Line.REFUSED_BLOCKED -> R.string.push_refused_blocked
      Line.REFUSED_COMPOUND -> R.string.push_refused_compound
      Line.REFUSED_OPEN_SUB_ITEMS -> R.string.push_refused_open_sub_items
      Line.REFUSED_HELD_BY_AGENT -> R.string.push_refused_held_by_agent
      Line.REFUSED_NO_SPEC -> R.string.push_refused_no_spec
      Line.REFUSED_NO_HAND_LOCK -> R.string.push_refused_no_hand_lock
      Line.REFUSED_BY_WRITER -> R.string.push_refused_by_writer
      Line.REFUSED -> R.string.push_refused
      Line.NOT_REACHED -> R.string.push_not_reached
      Line.SERVER_FAILED -> R.string.push_server_failed
      Line.SIGNED_OUT -> R.string.push_signed_out
      Line.SERVER_TOO_OLD -> R.string.push_server_too_old
      Line.APP_TOO_OLD -> R.string.push_app_too_old
      Line.TOO_LATE -> R.string.push_too_late
      Line.UNLOCK_FIRST -> R.string.push_unlock_first
    }
    return context.getString(id, argument.orEmpty())
  }
}
