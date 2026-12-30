package com.atai.arlesh

import android.app.NotificationManager
import android.content.Context
import android.util.Log
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

/**
 * Asks the server for the notifications of Tasks in progress this phone lost, by saying which it
 * still has (`docs/spec/notifications.md`, *Lost notifications*). The server sends the rest as
 * ordinary messages. Unlike a press it waits for a network and tries again, longer apart each time.
 */
class PushRestoreWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
  override fun doWork(): Result {
    val manager = applicationContext.getSystemService(NotificationManager::class.java)
      ?: return Result.success()
    val shown = manager.activeNotifications.mapNotNull { it.tag }
    val kept = PushLook.kept(shown, PushSwiped.all(applicationContext))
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

    /** Asks as soon as there is a network. A later call starts over, its waits short again. */
    fun ask(context: Context) {
      val network = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()
      val work = OneTimeWorkRequestBuilder<PushRestoreWorker>().setConstraints(network).build()
      WorkManager.getInstance(context).enqueueUniqueWork(WORK, ExistingWorkPolicy.REPLACE, work)
    }
  }
}
