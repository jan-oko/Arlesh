package com.atai.arlesh

/**
 * The app's Rust, called with no activity and no Tauri running (`src-tauri/src/push_action.rs`).
 * It reads the server's address and token itself: neither ever reaches Kotlin. Kept by
 * `proguard-rules.pro`: the native function is found by this class's and its own name.
 */
object PushNative {
  init {
    System.loadLibrary("arlesh_lib")
  }

  /** Sends the press `press` (JSON) and returns the answer (JSON). Blocks: call off the main thread. */
  external fun act(dataDir: String, press: String): String?
}
