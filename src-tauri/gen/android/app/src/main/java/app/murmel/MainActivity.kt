package app.murmel

import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  companion object {
    /** Die App wurde nur gestartet, um Murmels Kern zu laden: danach wieder nach hinten. */
    const val EXTRA_BACKGROUND = "murmel_background_start"
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Dunkler Hintergrund: Status- und Navigationsleiste mit hellen Symbolen.
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
    if (intent?.getBooleanExtra(EXTRA_BACKGROUND, false) == true) sendToBackWhenReady()
  }

  /** Wartet, bis der Kern läuft, und schiebt die App dann zurück: der Nutzer bleibt in seiner App. */
  private fun sendToBackWhenReady() {
    val handler = Handler(Looper.getMainLooper())
    val deadline = System.currentTimeMillis() + 20_000
    val check = object : Runnable {
      override fun run() {
        if (isFinishing) return
        if (OverlayService.coreReady || System.currentTimeMillis() > deadline) {
          moveTaskToBack(true)
        } else {
          handler.postDelayed(this, 100)
        }
      }
    }
    handler.post(check)
  }
}
