package com.atai.arlesh

import android.app.NotificationManager
import android.content.Context
import android.util.Log
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequest
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import java.util.UUID
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject

/**
 * Asks the server for the notifications of Tasks in progress this phone is missing, by saying which
 * it shows or has snoozed (`docs/spec/notifications.md`, *Lost notifications*). The server sends
 * the rest as ordinary messages. Unlike a press it waits for a network and tries again, longer
 * apart each time.
 */
class PushRestoreWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
  override fun doWork(): Result {
    val manager = applicationContext.getSystemService(NotificationManager::class.java)
      ?: return Result.success()
    // Run for a snooze that is over, whatever the clock has done since it began.
    inputData.getString(ENDED)?.let { PushSnoozes.end(applicationContext, it) }
    val shown = manager.activeNotifications.mapNotNull { it.tag }
    val ends = PushSnoozes.ends(applicationContext)
    val kept = PushLook.kept(shown, ends, System.currentTimeMillis())
    val press = JSONObject()
      .put("action", "restore")
      .put("kept", JSONArray(kept))
      .put("request_id", UUID.randomUUID().toString())
    val outcome = try {
      PushNative.act(applicationContext.dataDir.absolutePath, press.toString())
        ?.let { JSONObject(it).getString("outcome") }
    } catch (error: Throwable) {
      Log.w("ArleshPush", "asking for lost notifications failed: ${error.javaClass.simpleName}")
      null
    }
    return if (PushLook.asksAgain(outcome ?: "failed")) Result.retry() else Result.success()
  }

  companion object {
    private const val WORK = "arlesh-push-restore"
    private const val SNOOZE_WORK = "arlesh-push-snooze:"
    private const val ENDED = "ended"

    /** Asks as soon as there is a network. A later call starts over, its waits short again. */
    fun ask(context: Context) = enqueue(context, WORK, request())

    /**
     * Asks once `tag`'s snooze of `millis` is over, and there is a network. No alarm: it may be
     * some minutes late. A later snooze of the same tag takes its place.
     */
    fun askWhenSnoozeEnds(context: Context, tag: String, millis: Long) {
      val work = request()
        .setInitialDelay(millis, TimeUnit.MILLISECONDS)
        .setInputData(workDataOf(ENDED to tag))
      enqueue(context, SNOOZE_WORK + tag, work)
    }

    private fun request() = OneTimeWorkRequestBuilder<PushRestoreWorker>()
      .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())

    private fun enqueue(context: Context, name: String, work: OneTimeWorkRequest.Builder) {
      WorkManager.getInstance(context)
        .enqueueUniqueWork(name, ExistingWorkPolicy.REPLACE, work.build())
    }
  }
}
