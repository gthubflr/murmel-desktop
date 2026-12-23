package app.murmel

import android.content.Context
import android.media.AudioManager
import app.tauri.plugin.JSObject

/**
 * „Ton stumm“ und „Ton wieder an“: Medien, Klingelton und Benachrichtigungen auf Null stellen und die
 * bisherigen Lautstärken merken (überdauert einen Neustart der App), später zurückstellen. Die
 * Wecker-Lautstärke bleibt unberührt, damit kein Wecker verschlafen wird.
 */
object VolumeMute {
  private const val PREFS = "murmel_mute"
  private val streams = mapOf(
    "music" to AudioManager.STREAM_MUSIC,
    "ring" to AudioManager.STREAM_RING,
    "notification" to AudioManager.STREAM_NOTIFICATION,
  )

  private fun ok(message: String) = JSObject().put("ok", true).put("message", message)
  private fun fail(message: String) = JSObject().put("ok", false).put("message", message)

  fun set(context: Context, mute: Boolean): JSObject {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    return if (mute) muteAll(audio, prefs) else restore(audio, prefs)
  }

  private fun muteAll(audio: AudioManager, prefs: android.content.SharedPreferences): JSObject {
    val edit = prefs.edit()
    var done = 0
    for ((name, stream) in streams) {
      val current = audio.getStreamVolume(stream)
      // Schon gemerkt (zweites „stumm“): den ersten Wert behalten.
      if (!prefs.contains(name)) edit.putInt(name, current)
      try {
        audio.setStreamVolume(stream, 0, 0)
        done++
      } catch (e: SecurityException) {
        // Klingelton und Benachrichtigungen lassen sich bei aktivem „Nicht stören“ nicht ändern.
        if (!prefs.contains(name)) edit.remove(name)
      }
    }
    edit.apply()
    return if (done > 0) ok("Ton stumm") else fail("Android erlaubt das Stummschalten nicht")
  }

  private fun restore(audio: AudioManager, prefs: android.content.SharedPreferences): JSObject {
    var done = 0
    for ((name, stream) in streams) {
      val max = audio.getStreamMaxVolume(stream)
      // Ohne gemerkten Wert (z. B. nie stumm geschaltet): Medien auf etwa ein Drittel, sonst unverändert.
      val wanted = if (prefs.contains(name)) prefs.getInt(name, 0) else if (name == "music" && audio.getStreamVolume(stream) == 0) max / 3 else continue
      try {
        audio.setStreamVolume(stream, wanted.coerceIn(0, max), 0)
        done++
      } catch (e: SecurityException) {
        // Wie oben.
      }
    }
    prefs.edit().clear().apply()
    return if (done > 0) ok("Ton wieder an") else fail("Android erlaubt das nicht")
  }
}
