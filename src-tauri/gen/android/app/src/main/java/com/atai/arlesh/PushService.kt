package com.atai.arlesh

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/**
 * Receives the server's data messages and has the notification built here, so the app owns the
 * channel, the text, the tap and the buttons. A message carries `channel`, `tag` (the fact's key,
 * so a repeat replaces), for a Task `task` (its board key) and `title`, and, for an app that says it
 * draws them, `actions` and `basis`. Kept by `proguard-rules.pro`: Firebase starts it by the name in
 * the manifest.
 */
class PushService : FirebaseMessagingService() {
  override fun onMessageReceived(message: RemoteMessage) {
    val notice = Notice.of(message.data) ?: return
    if (message.data["withdraw"] == "1") {
      PushNotifications.withdraw(this, notice.tag, message.sentTime)
      return
    }
    if (PushNotifications.outdated(this, notice.tag, message.sentTime)) return
    PushNotifications.post(this, PushLook.of(notice, State.Fresh))
  }

  /** A rotated token is kept for the next start, which registers it; a running page hears at once. */
  override fun onNewToken(token: String) {
    PushBridge.tokenRotated(token)
  }
}
