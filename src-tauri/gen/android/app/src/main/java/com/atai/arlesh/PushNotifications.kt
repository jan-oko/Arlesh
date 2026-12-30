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
import androidx.core.app.RemoteInput
import androidx.core.content.ContextCompat

/**
 * Words and draws a [Look]: the first drawing of a message, *Sending…*, and what a press came to,
 * all under the fact's tag, so each replaces the last.
 */
object PushNotifications {
  /** `request` names the press whose typed text `look` shows, if it shows one. */
  fun post(context: Context, look: Look, request: String? = null) {
    val notice = look.notice
    if (!PushChannels.exists(notice.channel) || !canPost(context)) return
    val subject = PushChannels.text(context, notice.channel, notice.title) ?: return
    PushChannels.ensure(context)
    val line = look.line?.let { word(context, it, look.argument) }
    // A question's or review's text names itself, so it stands in place of the sentence.
    val rest = if (look.cut) context.getString(R.string.push_cut) else null
    val typed = look.typed?.let { context.getString(R.string.push_typed, it) }
    val long = listOfNotNull(line, typed, notice.body ?: subject, rest).joinToString("\n")
    val builder = NotificationCompat.Builder(context, notice.channel)
      .setSmallIcon(R.drawable.ic_stat_arlesh)
      .setContentTitle(context.getString(R.string.app_name))
      .setContentText(line ?: subject)
      .setStyle(NotificationCompat.BigTextStyle().bigText(long))
      .setContentIntent(open(context, notice))
      .setAutoCancel(true)
      .setSilent(look.silent)
    look.goesAfterMillis?.let { builder.setTimeoutAfter(it) }
    for (button in look.buttons) {
      val retry = button == look.retry
      // *Try again* on a kept text sends that text: it asks for none.
      val kept = if (retry) request.takeIf { look.typed != null } else null
      builder.addAction(action(context, notice, button, retry, kept))
    }
    if (look.typed != null && request != null) {
      builder.setDeleteIntent(discard(context, request))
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
    kept: String?,
  ): NotificationCompat.Action {
    val asks = button.needsText && kept == null
    val intent = Intent(context, PushActionReceiver::class.java).apply {
      // The data tells one button's intent from another's: extras alone do not.
      val path = if (kept == null) button.id else "${button.id}/again"
      data = Uri.parse("arlesh-press:${Uri.encode(notice.tag)}/$path")
      putExtra(PushActionReceiver.BUTTON_EXTRA, button.id)
      kept?.let { putExtra(PushActionWorker.REQUEST_ID, it) }
      for ((name, value) in notice.fields()) putExtra(name, value)
    }
    // The system writes what is typed into the intent, so that one alone is mutable; it names its
    // receiver, so nothing else can be made of it.
    val mutability =
      if (!asks) PendingIntent.FLAG_IMMUTABLE
      else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE
      else 0
    val press = PendingIntent.getBroadcast(
      context, intent.data.toString().hashCode(), intent,
      mutability or PendingIntent.FLAG_UPDATE_CURRENT
    )
    val label = context.getString(if (retry) R.string.push_try_again else label(button, notice))
    val builder = NotificationCompat.Action.Builder(0, label, press)
      // Android 12 and later ask for the unlock themselves; the receiver checks on every version.
      .setAuthenticationRequired(button.needsUnlock)
      .setShowsUserInterface(false)
    if (asks) {
      val hint = if (button == Button.REPLY) R.string.push_hint_reply else R.string.push_hint_changes
      builder.addRemoteInput(
        RemoteInput.Builder(PushActionReceiver.TEXT_INPUT).setLabel(context.getString(hint)).build()
      )
    }
    return builder.build()
  }

  /** Swiping the notification away deletes the text it was keeping. */
  private fun discard(context: Context, request: String): PendingIntent {
    val intent = Intent(context, PushActionReceiver::class.java).apply {
      data = Uri.parse("arlesh-discard:$request")
      putExtra(PushActionWorker.REQUEST_ID, request)
    }
    return PendingIntent.getBroadcast(
      context, intent.data.toString().hashCode(), intent,
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
  }

  private fun label(button: Button, notice: Notice): Int = when (button) {
    Button.DONE -> R.string.push_button_done
    Button.START -> R.string.push_button_start
    Button.SKIP -> R.string.push_button_skip
    Button.KEPT -> R.string.push_button_kept
    Button.BROKEN -> R.string.push_button_broken
    Button.ASK_LATER -> R.string.push_button_ask_later
    Button.APPROVE ->
      if (notice.merges) R.string.push_button_approve_merge else R.string.push_button_approve
    Button.REQUEST_CHANGES -> R.string.push_button_request_changes
    Button.REPLY -> R.string.push_button_reply
    Button.UNLOCK -> R.string.push_button_unlock
  }

  private fun word(context: Context, line: Line, argument: String?): String {
    val id = when (line) {
      Line.SENDING -> R.string.push_sending
      Line.DONE -> R.string.push_done
      Line.STARTED -> R.string.push_started
      Line.SKIPPED -> R.string.push_skipped
      Line.KEPT -> R.string.push_kept
      Line.BROKEN -> R.string.push_broken
      Line.ASK_AGAIN_AT -> R.string.push_ask_again_at
      Line.APPROVED -> R.string.push_approved
      Line.CHANGES_REQUESTED -> R.string.push_changes_requested
      Line.REPLIED -> R.string.push_replied
      Line.NOTHING_TYPED -> R.string.push_nothing_typed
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
