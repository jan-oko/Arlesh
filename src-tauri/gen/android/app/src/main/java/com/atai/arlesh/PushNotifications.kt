package com.atai.arlesh

import android.Manifest
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.RemoteInput
import androidx.core.content.ContextCompat

/**
 * Words and draws a [Look]: the first drawing of a message, *Sending…*, and what a press came to,
 * all under the fact's tag, so each replaces the last.
 */
object PushNotifications {
  private const val PROGRESS_GROUP = "arlesh_progress"
  private const val SUMMARY_TAG = "progress-summary"
  private const val PASSING_EXTRA = "arlesh_passing"
  private const val RESULT_EXTRA = "arlesh_result"
  private const val TEXT_REQUEST_EXTRA = "arlesh_text_request"
  private const val NOTICE_EXTRA = "arlesh_notice"
  private const val RESTORED = "restored:"
  private const val STAYS_SECONDS = "result_stays_seconds"
  private const val SNOOZE_MINUTES = "snooze_minutes"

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
    val unsent = look.unsent?.let { context.getString(R.string.push_unsent, it) }
    val long = listOfNotNull(line, typed, unsent, notice.body ?: subject, rest).joinToString("\n")
    val builder = NotificationCompat.Builder(context, notice.channel)
      .setSmallIcon(R.drawable.ic_stat_arlesh)
      .setContentTitle(context.getString(R.string.app_name))
      .setContentText(line ?: subject)
      .setStyle(NotificationCompat.BigTextStyle().bigText(long))
      .setContentIntent(open(context, notice))
      // A Task in progress stays put when tapped, and cannot be cleared with the rest.
      .setAutoCancel(!look.mirrors)
      .setOngoing(look.mirrors)
      .setSilent(look.silent)
      .addExtras(remembered(look, request))
    if (look.mirrors) builder.setGroup(PROGRESS_GROUP)
    PushLook.timeout(look.goesAfterMillis, shownTimeout(context, notice.tag))
      ?.let { builder.setTimeoutAfter(it) }
    for (button in look.buttons) {
      val retry = button == look.retry
      // *Try again* on a kept text sends that text: it asks for none.
      val kept = if (retry) request.takeIf { look.typed != null } else null
      builder.addAction(action(context, notice, button, retry, kept))
    }
    if (look.typed != null && request != null) {
      builder.setDeleteIntent(discard(context, request))
    } else if (look.mirrors) {
      builder.setDeleteIntent(snooze(context, notice.tag))
    }
    // Shown again, so its snooze is over.
    if (notice.channel == PushLook.PROGRESS_CHANNEL) PushSnoozes.end(context, notice.tag)
    // A withdrawal of the state the undo took back may still be on its way.
    if (look.line == Line.UNDONE) {
      withdrawals(context).edit().putLong(RESTORED + notice.tag, System.currentTimeMillis()).apply()
    }
    NotificationManagerCompat.from(context).notify(notice.tag, 0, builder.build())
    if (notice.channel == PushLook.PROGRESS_CHANNEL) {
      val tag = notice.tag
      group(context, posted = tag.takeIf { look.mirrors }, left = tag.takeUnless { look.mirrors })
    }
  }

  /** What a later withdrawal needs to know of the notification drawn from `look`. */
  private fun remembered(look: Look, request: String?) = Bundle().apply {
    putBoolean(PASSING_EXTRA, look.passing)
    putBoolean(RESULT_EXTRA, look.result)
    // Only the name of a kept text: the text itself stays in its file.
    if (look.typed != null && request != null) {
      putString(TEXT_REQUEST_EXTRA, request)
      putBundle(NOTICE_EXTRA, Bundle().apply {
        look.notice.fields().forEach { (name, value) -> putString(name, value) }
      })
    }
  }

  /** This device's setting of how long a result stays, read without the app running. */
  fun resultSeconds(context: Context): Int = PushLook.staysSeconds(stored(context, STAYS_SECONDS))

  /** This device's snooze time, of a swipe and of **Ask later**, read without the app running. */
  fun snoozeMinutes(context: Context): Int = PushLook.snoozeMinutes(stored(context, SNOOZE_MINUTES))

  fun setSnoozeMinutes(context: Context, minutes: Int) {
    settings(context).edit().putInt(SNOOZE_MINUTES, PushLook.snoozeMinutes(minutes)).apply()
  }

  private fun stored(context: Context, name: String): Int? = try {
    settings(context).takeIf { it.contains(name) }?.getInt(name, 0)
  } catch (error: ClassCastException) {
    null
  }

  fun setResultSeconds(context: Context, seconds: Int) {
    settings(context).edit().putInt(STAYS_SECONDS, PushLook.staysSeconds(seconds)).apply()
  }

  private fun settings(context: Context) =
    context.getSharedPreferences("arlesh_push_settings", Context.MODE_PRIVATE)

  /** The timer of the notification shown under `tag`; 0 when it has none or nothing is shown. */
  private fun shownTimeout(context: Context, tag: String): Long =
    context.getSystemService(NotificationManager::class.java)
      ?.activeNotifications
      ?.firstOrNull { it.tag == tag }
      ?.notification
      ?.let { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) it.timeoutAfter else 0L }
      ?: 0L

  /**
   * What `tag`'s notification told of was closed elsewhere at `sentAt`: it goes, silently, unless
   * it is showing a press or its result. A text the server never took is not lost with it.
   */
  fun withdraw(context: Context, tag: String, sentAt: Long) {
    if (PushLook.outdated(sentAt, withdrawals(context).getLong(RESTORED + tag, 0))) return
    withdrawals(context).edit().putLong(tag, sentAt).apply()
    PushSnoozes.end(context, tag)
    val manager = context.getSystemService(NotificationManager::class.java) ?: return
    val extras = manager.activeNotifications.firstOrNull { it.tag == tag }?.notification?.extras
    val request = extras?.getString(TEXT_REQUEST_EXTRA)
    val typed = request?.let { KeptText.read(context, it) }
    val does = PushLook.onWithdrawal(
      passing = extras?.getBoolean(PASSING_EXTRA) == true,
      result = extras?.getBoolean(RESULT_EXTRA) == true,
      unsentText = typed != null,
    )
    if (does == Withdrawn.KEEP) return
    if (does == Withdrawn.SAY_ANSWERED && typed != null) {
      val fields = extras?.getBundle(NOTICE_EXTRA)
      val notice = fields?.let { kept ->
        Notice.of(kept.keySet().mapNotNull { name -> kept.getString(name)?.let { name to it } }.toMap())
      }
      if (notice != null) {
        post(context, PushLook.answeredElsewhere(notice, typed), request)
        return
      }
    }
    NotificationManagerCompat.from(context).cancel(tag, 0)
    // Only a Task in progress is grouped: news of the same Task going leaves that one alone.
    if (PushLook.isProgress(tag)) group(context, posted = null, left = tag)
  }

  /**
   * A notification of `tag` sent at `sentAt` is up: a withdrawal sent before it is late, since FCM
   * does not promise order, and is not for this one.
   */
  fun arrived(context: Context, tag: String, sentAt: Long) {
    val newest = maxOf(sentAt, withdrawals(context).getLong(RESTORED + tag, 0))
    withdrawals(context).edit().putLong(RESTORED + tag, newest).apply()
  }

  /** Whether a message of `tag` sent at `sentAt` was overtaken by its withdrawal. */
  fun outdated(context: Context, tag: String, sentAt: Long): Boolean =
    PushLook.outdated(sentAt, withdrawals(context).getLong(tag, 0))

  private fun withdrawals(context: Context) =
    context.getSharedPreferences("arlesh_push_withdrawn", Context.MODE_PRIVATE)

  /** Keeps the summary that groups the Tasks in progress while any of them is shown. */
  private fun group(context: Context, posted: String?, left: String?) {
    val manager = context.getSystemService(NotificationManager::class.java) ?: return
    val shown = grouped(manager)
    val compat = NotificationManagerCompat.from(context)
    if (!PushLook.summaryWanted(shown, posted, left)) {
      compat.cancel(SUMMARY_TAG, 0)
      return
    }
    if (!canPost(context)) return
    val summary = NotificationCompat.Builder(context, PushLook.PROGRESS_CHANNEL)
      .setSmallIcon(R.drawable.ic_stat_arlesh)
      .setContentTitle(context.getString(R.string.channel_task_progress))
      .setGroup(PROGRESS_GROUP)
      .setGroupSummary(true)
      .setOngoing(true)
      .setSilent(true)
      .build()
    compat.notify(SUMMARY_TAG, 0, summary)
  }

  /** The tags of the Tasks in progress shown in their group. */
  private fun grouped(manager: NotificationManager): Set<String> = manager.activeNotifications
    .filter { it.notification.group == PROGRESS_GROUP && it.tag != SUMMARY_TAG }
    .mapNotNull { it.tag }
    .toSet()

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
    // Not `setAuthenticationRequired`: for it Android dismisses a lock screen that is up over an
    // already unlocked phone, showing whatever app is beneath. The receiver checks the lock.
    val builder = NotificationCompat.Action.Builder(0, label, press)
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

  /** The user swiped `tag`'s notification of a Task in progress away: it is snoozed. */
  fun swiped(context: Context, tag: String) {
    PushSnoozes.start(context, tag)
    val manager = context.getSystemService(NotificationManager::class.java) ?: return
    // The group's own summary goes with its last one. Never posted here: it was just swiped.
    if (!PushLook.summaryWanted(grouped(manager), posted = null, left = tag)) {
      NotificationManagerCompat.from(context).cancel(SUMMARY_TAG, 0)
    }
  }

  private fun snooze(context: Context, tag: String): PendingIntent {
    val intent = Intent(context, PushActionReceiver::class.java).apply {
      data = Uri.parse("arlesh-snooze:${Uri.encode(tag)}")
      putExtra(PushActionReceiver.SWIPED_EXTRA, tag)
    }
    return PendingIntent.getBroadcast(
      context, intent.data.toString().hashCode(), intent,
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
  }

  private fun label(button: Button, notice: Notice): Int = when (button) {
    Button.DONE -> R.string.push_button_done
    Button.START -> R.string.push_button_start
    Button.PAUSE -> R.string.push_button_pause
    Button.SKIP -> R.string.push_button_skip
    Button.KEPT -> R.string.push_button_kept
    Button.BROKEN -> R.string.push_button_broken
    Button.ASK_LATER -> R.string.push_button_ask_later
    Button.APPROVE ->
      if (notice.merges) R.string.push_button_approve_merge else R.string.push_button_approve
    Button.REQUEST_CHANGES -> R.string.push_button_request_changes
    Button.UNDO, Button.UNDO_ANSWER -> R.string.push_button_undo
    Button.REPLY -> R.string.push_button_reply
    Button.UNLOCK -> R.string.push_button_unlock
  }

  private fun word(context: Context, line: Line, argument: String?): String {
    val id = when (line) {
      Line.SENDING -> R.string.push_sending
      Line.DONE -> R.string.push_done
      Line.STARTED -> R.string.push_started
      Line.PAUSED -> R.string.push_paused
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
      Line.UNDONE -> R.string.push_undone
      Line.NOT_UNDONE -> R.string.push_not_undone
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
