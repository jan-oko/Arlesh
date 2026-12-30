package com.atai.arlesh

import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.SystemClock
import androidx.core.app.RemoteInput
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkManager
import androidx.work.workDataOf
import java.util.UUID

/**
 * A notification's button: shows *Sending…* and hands the press to [PushActionWorker], since a
 * receiver's process may be killed as soon as this returns. Not exported: only the app's own
 * immutable intents reach it.
 */
class PushActionReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    intent.getStringExtra(SWIPED_EXTRA)?.let {
      PushNotifications.swiped(context, it)
      return
    }
    val kept = intent.getStringExtra(PushActionWorker.REQUEST_ID)
    val button = Button.of(intent.getStringExtra(BUTTON_EXTRA))
    if (button == null) {
      // The notification that was keeping a text has been swiped away.
      kept?.let { KeptText.delete(context, it) }
      return
    }
    val fields = intent.extras?.keySet().orEmpty()
      .mapNotNull { name -> intent.getStringExtra(name)?.let { name to it } }
      .toMap()
    val notice = Notice.of(fields) ?: return
    val request = kept ?: UUID.randomUUID().toString()
    var typed: String? = null
    if (button.needsText) {
      val input = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(TEXT_INPUT)
      typed = input?.toString() ?: KeptText.read(context, request)
      if (typed.isNullOrBlank()) {
        PushNotifications.post(context, PushLook.of(notice, State.Empty))
        return
      }
      KeptText.write(context, request, typed)
    }
    if (button.needsUnlock && isLocked(context)) {
      PushNotifications.post(context, PushLook.of(notice, State.Locked(button), typed), request)
      return
    }
    PushNotifications.post(context, PushLook.of(notice, State.Sending))

    // The typed text stays in its file: a work request's data is limited in size.
    val data = workDataOf(
      *notice.fields().map { it.key to it.value }.toTypedArray(),
      BUTTON_EXTRA to button.id,
      PushActionWorker.REQUEST_ID to request,
      PushActionWorker.PRESSED_AT to SystemClock.elapsedRealtime(),
    )
    val work = OneTimeWorkRequestBuilder<PushActionWorker>().setInputData(data)
    // Below Android 12 expedited work needs a foreground service with a notification of its own.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      work.setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
    }
    // No network constraint: being offline is said at once, never waited out.
    WorkManager.getInstance(context)
      .enqueueUniqueWork(notice.tag, ExistingWorkPolicy.APPEND_OR_REPLACE, work.build())
  }

  private fun isLocked(context: Context): Boolean =
    context.getSystemService(KeyguardManager::class.java)?.isDeviceLocked ?: true

  companion object {
    const val BUTTON_EXTRA = "arlesh_button"
    /** The tag of a Task in progress that was swiped away. */
    const val SWIPED_EXTRA = "arlesh_swiped"
    /** The name what is typed comes back under. */
    const val TEXT_INPUT = "arlesh_text"
  }
}
