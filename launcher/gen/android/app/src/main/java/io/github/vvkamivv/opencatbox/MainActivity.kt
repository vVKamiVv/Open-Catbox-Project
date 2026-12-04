package io.github.vvkamivv.opencatbox

import android.content.Intent
import android.os.Bundle
import android.system.Os
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // before the Rust side starts, which reads RECOMPLAUNCHER once (home.rs)
    fromRecompLauncher(intent)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    fromRecompLauncher(intent)
  }

  /**
   * RecompLauncher opens the app with `RECOMPLAUNCHER` = "1" and its achievements channel `RL_SESSION` as extras. The
   * Rust side reads them as environment variables, as it does on PC; the session goes to the game on Play (lib.rs).
   * An intent without them clears them, so a later normal start in the same process doesn't reuse an old session.
   */
  private fun fromRecompLauncher(intent: Intent?) {
    for (name in arrayOf("RECOMPLAUNCHER", "RL_SESSION")) {
      val value = intent?.getStringExtra(name)
      if (value != null) Os.setenv(name, value, true) else Os.unsetenv(name)
    }
  }
}
