package app.murmel

import android.content.Context
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent

/**
 * Hält den Medienton an, solange Murmel zuhört: Die Medienlautstärke wird stumm geschaltet, und lief
 * gerade Musik oder ein Video, wird die Wiedergabe pausiert und danach wieder gestartet.
 *
 * Das Pausieren ist nötig, weil manche Apps bei stummer Lautstärke von selbst pausieren und danach
 * nicht von allein weiterspielen. Läuft nichts, schickt Murmel auch keine Medientaste.
 *
 * Der Zustand steht auch in den SharedPreferences: wird der Prozess beendet, während stumm
 * geschaltet ist, hebt der Knopf-Dienst beim nächsten Start die Stummschaltung wieder auf, damit
 * das Handy nicht stumm bleibt.
 */
object MediaMute {
  private const val PREFS = "murmel"
  private const val KEY = "media_muted_by_murmel"
  private const val KEY_PLAYING = "media_was_playing"

  private fun key(audio: AudioManager, code: Int) {
    audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
    audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
  }

  @Synchronized
  fun set(context: Context, muted: Boolean) {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    if (muted) {
      // War es schon stumm (vom Nutzer) oder von Murmel, bleibt alles, wie es ist.
      if (prefs.getBoolean(KEY, false) || audio.isStreamMute(AudioManager.STREAM_MUSIC)) return
      // Vor dem Stummschalten prüfen, ob gerade etwas spielt: nur dann später wieder starten.
      val playing = audio.isMusicActive
      prefs.edit().putBoolean(KEY, true).putBoolean(KEY_PLAYING, playing).apply()
      if (playing) key(audio, KeyEvent.KEYCODE_MEDIA_PAUSE)
      audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_MUTE, 0)
    } else if (prefs.getBoolean(KEY, false)) {
      val playing = prefs.getBoolean(KEY_PLAYING, false)
      audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_UNMUTE, 0)
      prefs.edit().putBoolean(KEY, false).putBoolean(KEY_PLAYING, false).apply()
      if (playing) {
        // Kurz warten, damit die Lautstärke wieder anliegt, bevor die Wiedergabe startet.
        Handler(Looper.getMainLooper()).postDelayed({ key(audio, KeyEvent.KEYCODE_MEDIA_PLAY) }, 250)
      }
    }
  }

  /** Beim Start des Dienstes: eine von Murmel gesetzte, übrig gebliebene Stummschaltung aufheben. */
  fun restoreLeftover(context: Context) = set(context, false)
}
