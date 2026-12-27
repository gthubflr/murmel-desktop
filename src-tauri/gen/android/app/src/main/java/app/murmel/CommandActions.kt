package app.murmel

import android.accessibilityservice.AccessibilityService
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.provider.AlarmClock
import android.provider.Settings
import android.view.KeyEvent
import app.tauri.plugin.JSObject

/** Einfache Bausteine für Sprachbefehle. Jeder liefert `{ok, message}` an Rust. */
object CommandActions {

  private fun ok() = JSObject().put("ok", true)
  private fun fail(message: String) = JSObject().put("ok", false).put("message", message)

  /** Alle startbaren Apps: Name und Paketname. */
  fun listApps(context: Context): List<Pair<String, String>> {
    val pm = context.packageManager
    val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
    return pm.queryIntentActivities(intent, 0)
      .map { Pair(it.loadLabel(pm).toString(), it.activityInfo.packageName) }
      .distinctBy { it.second }
  }

  fun launch(context: Context, pkg: String): JSObject {
    val intent = context.packageManager.getLaunchIntentForPackage(pkg)
      ?: return fail("App lässt sich nicht starten")
    intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    return try {
      context.startActivity(intent)
      ok()
    } catch (e: Exception) {
      fail("App lässt sich nicht starten")
    }
  }

  // ---- Taschenlampe ----
  private var torchOn = false
  private var torchRegistered = false

  fun torch(context: Context, mode: String): JSObject {
    val cm = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
    val id = cm.cameraIdList.firstOrNull {
      cm.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true
    } ?: return fail("Dieses Handy hat keine Taschenlampe")
    if (!torchRegistered) {
      torchRegistered = true
      cm.registerTorchCallback(object : CameraManager.TorchCallback() {
        override fun onTorchModeChanged(cameraId: String, enabled: Boolean) {
          if (cameraId == id) torchOn = enabled
        }
      }, null)
    }
    val enable = when (mode) {
      "on" -> true
      "off" -> false
      else -> !torchOn
    }
    return try {
      cm.setTorchMode(id, enable)
      torchOn = enable
      ok()
    } catch (e: Exception) {
      fail("Taschenlampe nicht verfügbar")
    }
  }

  // ---- Musik und Lautstärke ----
  /** Ist der Benachrichtigungszugriff für Murmel eingeschaltet (nötig für die Wiedergabeliste)? */
  fun mediaAccess(context: Context): Boolean =
    androidx.core.app.NotificationManagerCompat.getEnabledListenerPackages(context)
      .contains(context.packageName)

  /** Springt in der Wiedergabeliste des laufenden Players zum ersten oder letzten Eintrag. */
  private fun queueEdge(context: Context, last: Boolean): JSObject {
    if (!mediaAccess(context)) {
      return fail("Für den Sprung zum ersten oder letzten Lied fehlt der Wiedergabe-Zugriff. Bitte in Murmel unter Start „Wiedergabe-Zugriff“ erlauben.")
    }
    val manager = context.getSystemService(Context.MEDIA_SESSION_SERVICE) as android.media.session.MediaSessionManager
    val sessions = try {
      manager.getActiveSessions(android.content.ComponentName(context, MurmelMediaListener::class.java))
    } catch (e: SecurityException) {
      return fail("Der Wiedergabe-Zugriff ist nicht aktiv. Bitte in den Android-Einstellungen für Murmel einschalten.")
    }
    val session = sessions.firstOrNull { it.playbackState?.state == android.media.session.PlaybackState.STATE_PLAYING }
      ?: sessions.firstOrNull()
      ?: return fail("Es läuft kein Player.")
    val queue = session.queue
    if (queue.isNullOrEmpty()) return fail("Dieser Player stellt keine Wiedergabeliste bereit.")
    val target = if (last) queue.last() else queue.first()
    session.transportControls.skipToQueueItem(target.queueId)
    return ok()
  }

  fun media(context: Context, action: String): JSObject {
    if (action == "first" || action == "last") return queueEdge(context, action == "last")
    val code = when (action) {
      "play" -> KeyEvent.KEYCODE_MEDIA_PLAY
      "pause" -> KeyEvent.KEYCODE_MEDIA_PAUSE
      "next" -> KeyEvent.KEYCODE_MEDIA_NEXT
      "previous" -> KeyEvent.KEYCODE_MEDIA_PREVIOUS
      else -> return fail("Unbekannte Medientaste")
    }
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
    audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
    return ok()
  }

  fun volume(context: Context, direction: String): JSObject {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    audio.adjustStreamVolume(
      AudioManager.STREAM_MUSIC,
      if (direction == "up") AudioManager.ADJUST_RAISE else AudioManager.ADJUST_LOWER,
      AudioManager.FLAG_SHOW_UI
    )
    return ok()
  }

  /** Medienlautstärke um `percent` Prozent des Bereichs ändern (mindestens eine Stufe), mit Anzeige. */
  fun volumeBy(context: Context, percent: Int): JSObject {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val stream = AudioManager.STREAM_MUSIC
    val max = audio.getStreamMaxVolume(stream)
    var steps = Math.round(max * Math.abs(percent) / 100.0).toInt()
    if (steps < 1) steps = 1
    val current = audio.getStreamVolume(stream)
    val wanted = (if (percent >= 0) current + steps else current - steps).coerceIn(0, max)
    audio.setStreamVolume(stream, wanted, AudioManager.FLAG_SHOW_UI)
    return ok()
  }

  /** Medienlautstärke auf `percent` Prozent des Bereichs stellen (gerundet), mit Anzeige. */
  fun volumeSet(context: Context, percent: Int): JSObject {
    val audio = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val stream = AudioManager.STREAM_MUSIC
    val max = audio.getStreamMaxVolume(stream)
    val wanted = Math.round(max * percent.coerceIn(0, 100) / 100.0).toInt().coerceIn(0, max)
    audio.setStreamVolume(stream, wanted, AudioManager.FLAG_SHOW_UI)
    return ok()
  }

  // ---- Globale Aktionen (über die Bedienungshilfe) ----
  fun global(action: String): JSObject {
    val service = PasteAccessibilityService.instance
      ?: return fail("Die Bedienungshilfe ist aus")
    val code = when (action) {
      "home" -> AccessibilityService.GLOBAL_ACTION_HOME
      "back" -> AccessibilityService.GLOBAL_ACTION_BACK
      "lock" -> AccessibilityService.GLOBAL_ACTION_LOCK_SCREEN
      "screenshot" -> AccessibilityService.GLOBAL_ACTION_TAKE_SCREENSHOT
      "power" -> AccessibilityService.GLOBAL_ACTION_POWER_DIALOG
      else -> return fail("Unbekannte Aktion")
    }
    return if (service.performGlobalAction(code)) ok() else fail("Das hat Android nicht erlaubt")
  }

  // ---- Timer, Wecker, Einstellungen ----
  /** Gewählte Uhr-App für Timer und Wecker (Paketname), leer = Android entscheidet. */
  @Volatile
  var clockPackage: String = ""

  /** Apps, die einen Timer stellen können. */
  fun clockApps(context: Context): List<Pair<String, String>> {
    val pm = context.packageManager
    return pm.queryIntentActivities(Intent(AlarmClock.ACTION_SET_TIMER), 0)
      .map { Pair(it.loadLabel(pm).toString(), it.activityInfo.packageName) }
      .distinctBy { it.second }
  }

  private fun start(context: Context, intent: Intent, what: String, clock: Boolean = false): JSObject {
    if (clock && clockPackage.isNotEmpty()) intent.setPackage(clockPackage)
    intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    return try {
      context.startActivity(intent)
      ok()
    } catch (e: ActivityNotFoundException) {
      fail("Keine App für $what gefunden")
    } catch (e: Exception) {
      fail("$what nicht möglich")
    }
  }

  fun timer(context: Context, seconds: Int): JSObject = start(
    context,
    Intent(AlarmClock.ACTION_SET_TIMER)
      .putExtra(AlarmClock.EXTRA_LENGTH, seconds)
      .putExtra(AlarmClock.EXTRA_SKIP_UI, true),
    "Timer",
    clock = true
  )

  /** `weekday`: 1 = Sonntag … 7 = Samstag (wie Calendar), 0 = nächster passender Zeitpunkt. */
  fun alarm(context: Context, hour: Int, minute: Int, weekday: Int = 0): JSObject =
    alarmDays(context, hour, minute, if (weekday in 1..7) intArrayOf(weekday) else IntArray(0))

  /** Wecker, der an den Wochentagen `days` (1 = Sonntag … 7 = Samstag) klingelt; leer = nächster passender Zeitpunkt. */
  fun alarmDays(context: Context, hour: Int, minute: Int, days: IntArray): JSObject {
    val intent = Intent(AlarmClock.ACTION_SET_ALARM)
      .putExtra(AlarmClock.EXTRA_HOUR, hour)
      .putExtra(AlarmClock.EXTRA_MINUTES, minute)
      .putExtra(AlarmClock.EXTRA_SKIP_UI, true)
    val valid = days.filter { it in 1..7 }
    if (valid.isNotEmpty()) intent.putIntegerArrayListExtra(AlarmClock.EXTRA_DAYS, ArrayList(valid))
    return start(context, intent, "Wecker", clock = true)
  }

  /** Nächster Wecker (Android liefert nur diesen), als Satz in `message`. */
  fun nextAlarm(context: Context): JSObject {
    val manager = context.getSystemService(Context.ALARM_SERVICE) as android.app.AlarmManager
    val info = manager.nextAlarmClock
      ?: return JSObject().put("ok", true).put("message", "Kein Wecker gestellt")
    val time = java.text.SimpleDateFormat("EEEE, d. MMMM, HH:mm", java.util.Locale.GERMANY)
      .format(java.util.Date(info.triggerTime))
    return JSObject().put("ok", true).put("message", "Nächster Wecker: $time Uhr")
  }

  fun showAlarms(context: Context): JSObject =
    start(context, Intent(AlarmClock.ACTION_SHOW_ALARMS), "Wecker", clock = true)

  /** Webadresse öffnen, in `pkg` oder (leer) im Standardbrowser. Nur http und https. */
  fun openUrl(context: Context, url: String, pkg: String): JSObject {
    val uri = android.net.Uri.parse(url)
    if (uri.scheme != "https" && uri.scheme != "http") return fail("Nur Webadressen erlaubt")
    val intent = Intent(Intent.ACTION_VIEW, uri).addCategory(Intent.CATEGORY_BROWSABLE)
    if (pkg.isNotEmpty()) intent.setPackage(pkg)
    return start(context, intent, "Webseite")
  }

  /** Paketname der App im Vordergrund (leer, wenn unbekannt). */
  fun foreground(): String =
    PasteAccessibilityService.instance?.rootInActiveWindow?.packageName?.toString() ?: ""

  /** Timer oder Wecker stoppen bzw. löschen; hängt von der Uhr-App des Handys ab. */
  fun stopClock(context: Context, what: String, delete: Boolean): JSObject {
    val timer = what == "timer"
    val mode = AlarmClock.ALARM_SEARCH_MODE_NEXT
    fun intent(action: String) = Intent(action).putExtra(AlarmClock.EXTRA_SKIP_UI, true).also {
      if (!timer) it.putExtra(AlarmClock.EXTRA_ALARM_SEARCH_MODE, mode)
    }
    val label = if (timer) "Timer" else "Wecker"
    val candidates = mutableListOf<String>()
    if (delete && android.os.Build.VERSION.SDK_INT >= 34) {
      candidates += if (timer) "android.intent.action.DELETE_TIMER" else "android.intent.action.DELETE_ALARM"
    }
    candidates += if (timer) AlarmClock.ACTION_DISMISS_TIMER else AlarmClock.ACTION_DISMISS_ALARM
    var last: JSObject = fail("Keine Uhr-App für $label gefunden")
    for (action in candidates) {
      val result = start(context, intent(action), label, clock = true)
      if (result.getBoolean("ok")) return result
      last = result
    }
    return last
  }

  fun settings(context: Context, page: String): JSObject = start(
    context,
    Intent(
      when (page) {
        "wifi" -> Settings.ACTION_WIFI_SETTINGS
        "bluetooth" -> Settings.ACTION_BLUETOOTH_SETTINGS
        else -> Settings.ACTION_SETTINGS
      }
    ),
    "Einstellungen"
  )
}
