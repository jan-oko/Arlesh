package com.atai.arlesh

import android.content.Context
import android.os.SystemClock
import android.util.Log
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import org.json.JSONObject

/**
 * Sends one press through the app's Rust ([PushNative]) and draws what came back. It never asks to
 * be run again: a press is not queued for later.
 */
class PushActionWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
  override fun doWork(): Result {
    val fields = inputData.keyValueMap
      .mapNotNull { (name, value) -> (value as? String)?.let { name to it } }
      .toMap()
    val notice = Notice.of(fields) ?: return Result.success()
    val button = Button.of(fields[PushActionReceiver.BUTTON_EXTRA]) ?: return Result.success()
    val request = fields[REQUEST_ID].orEmpty()
    val typed = if (button.needsText) KeptText.read(applicationContext, request) else null
    val late = PushLook.tooLate(inputData.getLong(PRESSED_AT, 0), SystemClock.elapsedRealtime())
    val state =
      if (late) State.TooLate(button)
      else State.Answered(button, send(notice, button, request, typed))
    if (state is State.Answered && !PushLook.keepsText(state.reply)) {
      KeptText.delete(applicationContext, request)
    }
    val stays = PushLook.staysMillis(PushNotifications.resultSeconds(applicationContext))
    val today = SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date())
    val look = PushLook.of(notice, state, typed, stays, today)
    PushNotifications.post(applicationContext, look, request)
    return Result.success()
  }

  private fun send(notice: Notice, button: Button, request: String, typed: String?): Reply {
    val press = JSONObject()
      .put("key", notice.tag)
      .put("action", if (button.undoes) Button.UNDO.id else button.id)
      .put("request_id", request)
    if (button.undoes) notice.step?.let { press.put("step", it) }
    else notice.basis?.let { press.put("basis", it) }
    typed?.let { press.put("text", it) }
    if (button == Button.ASK_LATER) {
      press.put("snooze_minutes", PushNotifications.snoozeMinutes(applicationContext))
    }
    return try {
      val dataDir = applicationContext.dataDir.absolutePath
      PushNative.act(dataDir, press.toString())?.let { reply(JSONObject(it)) } ?: FAILED
    } catch (error: Throwable) {
      // A library that will not load, or an answer that is not JSON: say it failed.
      Log.w("ArleshPush", "a button's press failed: ${error.javaClass.simpleName}")
      FAILED
    }
  }

  private fun reply(answer: JSONObject): Reply {
    val now = answer.optJSONObject("now")
    val offer = answer.optJSONObject("offer")
    val actions = offer?.optJSONArray("actions")
    return Reply(
      outcome = answer.getString("outcome"),
      what = now?.text("what"),
      verdict = now?.text("verdict"),
      reason = answer.text("reason"),
      message = answer.text("message"),
      title = answer.text("title"),
      actions = actions?.let { list -> List(list.length()) { list.getString(it) } },
      basis = offer?.text("basis"),
      resetsAt = answer.optJSONObject("note")?.text("resets_at"),
      asksAt = answer.optJSONObject("note")?.text("at"),
      step = answer.text("step"),
      unsent = answer.optJSONObject("note")?.text("text"),
    )
  }

  /** The string at `name`, or null when it is absent or JSON null. */
  private fun JSONObject.text(name: String): String? = if (isNull(name)) null else optString(name)

  companion object {
    const val REQUEST_ID = "arlesh_request"
    const val PRESSED_AT = "arlesh_pressed_at"
    private val FAILED = Reply("failed")
  }
}
