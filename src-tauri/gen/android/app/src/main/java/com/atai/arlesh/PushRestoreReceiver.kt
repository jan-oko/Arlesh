package com.atai.arlesh

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * The phone started, or the app was updated: Android has taken notifications down. A restart is
 * said only once the phone has been unlocked, when the app's files can be read.
 */
class PushRestoreReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    when (intent.action) {
      Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED ->
        PushRestoreWorker.ask(context)
    }
  }
}
