package io.github.vvkamivv.opencatbox

import android.app.NativeActivity
import android.os.Bundle
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager

/**
 * The game: Android's NativeActivity running libshin_android.so (meta-data `android.app.lib_name` in the manifest),
 * in its own process (`:game`). The launcher starts it with the game's command line in `files/launch.txt`.
 * This class only hides the system bars, which needs Java.
 */
class GameActivity : NativeActivity() {
  /** The Advanced tab's "Status bar" setting: the clock and battery shown at the top, the game below them */
  @Volatile private var statusBarShown = false

  /**
   * The Advanced tab's phone settings that need the window: called from Rust (shin/src/android.rs) when they are
   * loaded or changed, on the game's thread, so the work is posted to the UI thread
   */
  @Suppress("unused")
  fun applySettings(keepScreenOn: Boolean, showStatusBar: Boolean) {
    runOnUiThread {
      if (keepScreenOn) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
      else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
      statusBarShown = showStatusBar
      hideSystemBars()
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    window.attributes.layoutInDisplayCutoutMode =
      WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
    hideSystemBars()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) hideSystemBars()
  }

  /** Full screen; a swipe from the edge shows the bars for a moment */
  private fun hideSystemBars() {
    if (android.os.Build.VERSION.SDK_INT >= 30) {
      // the game ends at the bars that are shown: the status bar when chosen, and in a desktop window (Chromebooks,
      // BlueStacks Desktop) the window's title bar, which would otherwise cover its top
      window.setDecorFitsSystemWindows(true)
      window.insetsController?.let {
        it.hide(if (statusBarShown) WindowInsets.Type.navigationBars() else WindowInsets.Type.systemBars())
        if (statusBarShown) it.show(WindowInsets.Type.statusBars())
        it.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      }
    } else {
      @Suppress("DEPRECATION")
      window.decorView.systemUiVisibility =
        View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or View.SYSTEM_UI_FLAG_FULLSCREEN or
          View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
          View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
    }
  }
}
