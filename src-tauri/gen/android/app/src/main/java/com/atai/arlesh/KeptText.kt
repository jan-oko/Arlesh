package com.atai.arlesh

import android.content.Context
import java.io.File

/**
 * A reply or a note the server has not accepted, in a private file named by the press's request id.
 * Never backed up, and never in an intent or a work request once it has been written here.
 */
object KeptText {
  private const val KEPT_MILLIS = 7L * 24 * 60 * 60 * 1000

  fun write(context: Context, request: String, text: String) {
    val folder = folder(context).apply { mkdirs() }
    // One whose notification a newer message replaced is never swiped away.
    folder.listFiles()
      ?.filter { System.currentTimeMillis() - it.lastModified() > KEPT_MILLIS }
      ?.forEach { it.delete() }
    File(folder, request).writeText(text)
  }

  fun read(context: Context, request: String): String? =
    File(folder(context), request).takeIf { it.isFile }?.readText()

  fun delete(context: Context, request: String) {
    File(folder(context), request).delete()
  }

  private fun folder(context: Context) = File(context.noBackupFilesDir, "push_text")
}
