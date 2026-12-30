package com.atai.arlesh

import android.content.Context

/**
 * The tags of the Tasks in progress whose notification the user swiped away, until one is posted or
 * withdrawn again. It is all the phone keeps of them: what to draw comes from the server.
 */
object PushSwiped {
  fun add(context: Context, tag: String) {
    swiped(context).edit().putBoolean(tag, true).apply()
  }

  fun remove(context: Context, tag: String) {
    swiped(context).edit().remove(tag).apply()
  }

  fun all(context: Context): Set<String> = swiped(context).all.keys.toSet()

  private fun swiped(context: Context) =
    context.getSharedPreferences("arlesh_push_swiped", Context.MODE_PRIVATE)
}
