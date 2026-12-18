package app.murmel

import android.content.Context
import android.media.AudioManager

/**
 * Schaltet die Medienlautstärke (Musik, Videos, Podcasts) stumm, solange Murmel zuhört.
 *
 * Der Zustand steht auch in den SharedPreferences: wird der Prozess beendet, während stumm
 * geschaltet ist, hebt der Knopf-Dienst beim nächsten Start die Stummschaltung wieder auf, damit
 * das Handy nicht stumm bleibt.
 */
object MediaMute {
  private const val PREFS = "murmel"
  private const val KEY = "media_muted_by_murmel"

  @Synchronized
  fun set(context: Context, muted: Boolean) {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    if (muted) {
      // War es schon stumm (vom Nutzer), bleibt es auch danach stumm.
      if (prefs.getBoolean(KEY, false) || audio.isStreamMute(AudioManager.STREAM_MUSIC)) return
      audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_MUTE, 0)
      prefs.edit().putBoolean(KEY, true).apply()
    } else if (prefs.getBoolean(KEY, false)) {
      audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_UNMUTE, 0)
      prefs.edit().putBoolean(KEY, false).apply()
    }
  }

  /** Beim Start des Dienstes: eine von Murmel gesetzte, übrig gebliebene Stummschaltung aufheben. */
  fun restoreLeftover(context: Context) = set(context, false)
}
