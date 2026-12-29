package app.murmel

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.provider.Settings
import android.text.TextUtils
import android.webkit.WebView
import android.widget.Toast
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class FieldArgs {
  lateinit var text: String
  var start: Int = 0
  var end: Int = 0
}

@InvokeArg
class ScrollArgs {
  var down: Boolean = true
  var amount: String = "normal"
}

@InvokeArg
class TextArgs {
  lateinit var text: String
  var method: String? = null
}

@InvokeArg
class StateArgs {
  lateinit var state: String
}

@InvokeArg
class KindArgs {
  lateinit var kind: String
}

@InvokeArg
class PkgArgs {
  lateinit var pkg: String
}

@InvokeArg
class ModeArgs {
  lateinit var mode: String
}

@InvokeArg
class ActionArgs {
  lateinit var action: String
}

@InvokeArg
class DirectionArgs {
  lateinit var direction: String
}

@InvokeArg
class SecondsArgs {
  var seconds: Int = 0
}

@InvokeArg
class TimeArgs {
  var hour: Int = 0
  var minute: Int = 0
  var weekday: Int = 0
}

@InvokeArg
class ModelExportArgs {
  var path: String = ""
  var name: String = ""
}

@InvokeArg
class ModelImportArgs {
  var dir: String = ""
}

@InvokeArg
class BackupArgs {
  var json: String = ""
  var password: String = ""
}

@InvokeArg
class EventArgs {
  var title: String = "Termin"
  var kind: String = "none"
  var value: Int = 0
  var month: Int = 0
  var hour: Int = 0
  var minute: Int = 0
  var durationMin: Int = 60
  var pkg: String = ""
}

@InvokeArg
class SearchArgs {
  var query: String = ""
  var readAloud: Boolean = false
  var pkg: String = ""
  var readCount: Int = 0
}

@InvokeArg
class DayArgs {
  var kind: String = "today"
  var value: Int = 0
  var month: Int = 0
  var readCount: Int = 0
}

@InvokeArg
class FinishArgs {
  var save: Boolean = true
}

@InvokeArg
class CallArgs {
  var name: String = ""
  var n: Int = 0
}

@InvokeArg
class ShellyDev {
  var id: String = ""
  var password: String = ""
}

@InvokeArg
class ShellyArgs {
  var devices: Array<ShellyDev> = arrayOf()
  var on: Boolean = false
}

@InvokeArg
class UrlArgs {
  lateinit var url: String
  var pkg: String = ""
}

@InvokeArg
class AlarmSwitchArgs {
  var on: Boolean = false
  var hour: Int = -1
  var minute: Int = -1
  var days: IntArray = IntArray(0)
  var label: String = ""
}

@InvokeArg
class AlarmEnsureArgs {
  var hour: Int = 0
  var minute: Int = 0
  var days: IntArray = IntArray(0)
  var label: String = ""
}

@InvokeArg
class PercentArgs {
  var percent: Int = 0
}

@InvokeArg
class MuteAllArgs {
  var on: Boolean = true
}

@InvokeArg
class CountdownArgs {
  var seconds: Int = 0
}

@InvokeArg
class ClockArgs {
  lateinit var what: String
  var delete: Boolean = false
}

@InvokeArg
class PageArgs {
  lateinit var page: String
}

@InvokeArg
class ConfigArgs {
  var longpress: Boolean = false
  var clockApp: String = ""
  var calendarApp: String = ""
  var phoneApp: String = ""
  var calendarShift: Boolean = false
  var searchNet: String = ""
  var hostSuffix: String = "local"
}

@InvokeArg
class ShellyNameArgs {
  var id: String = ""
  var name: String = ""
}

@InvokeArg
class ShellyCheckArgs {
  var devices: Array<ShellyNameArgs> = arrayOf()
}

@InvokeArg
class MuteArgs {
  var muted: Boolean = false
}

@InvokeArg
class KindOnlyArgs {
  var kind: String = "calendar"
}

@InvokeArg
class SpeakTextArgs {
  lateinit var text: String
  lateinit var lang: String
  var voice: String = ""
  var rate: Float = 1f
  var pitch: Float = 1f
}

@InvokeArg
class VoicesArgs {
  lateinit var lang: String
}

@InvokeArg
class FeedbackArgs {
  lateinit var kind: String
  lateinit var text: String
  lateinit var mode: String
  var vibrate: Boolean = false
  var rate: Float = 1f
  var pitch: Float = 1f
}

/**
 * Brücke zwischen Murmels Rust-Kern und Android: Berechtigungen, schwebender
 * Knopf (Vordergrunddienst) und Einfügen per Bedienungshilfe. Wird von Rust
 * über `run_mobile_plugin` aufgerufen.
 */
@TauriPlugin
class MurmelPlugin(private val activity: Activity) : Plugin(activity) {

  /** Gibt Rust den Android-Kontext (für das Mikrofon). Siehe android_bridge.rs. */
  private external fun nativeInit(context: Activity)

  override fun load(webView: WebView) {
    super.load(webView)
    nativeInit(activity)
    OverlayService.coreReady = true
  }

  private fun granted(permission: String) =
    ContextCompat.checkSelfPermission(activity, permission) == PackageManager.PERMISSION_GRANTED

  private fun accessibilityEnabled(): Boolean {
    val enabled = Settings.Secure.getString(
      activity.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES
    ) ?: return false
    val me = "${activity.packageName}/${PasteAccessibilityService::class.java.name}"
    val splitter = TextUtils.SimpleStringSplitter(':')
    splitter.setString(enabled)
    while (splitter.hasNext()) {
      if (splitter.next().equals(me, ignoreCase = true)) return true
    }
    return false
  }

  @Command
  fun status(invoke: Invoke) {
    val power = activity.getSystemService(Activity.POWER_SERVICE) as PowerManager
    val ret = JSObject()
    ret.put("microphone", granted(Manifest.permission.RECORD_AUDIO))
    ret.put("notifications", granted(Manifest.permission.POST_NOTIFICATIONS))
    ret.put("overlay", Settings.canDrawOverlays(activity))
    ret.put("accessibility", accessibilityEnabled() && PasteAccessibilityService.instance != null)
    ret.put("battery", power.isIgnoringBatteryOptimizations(activity.packageName))
    ret.put("media_access", CommandActions.mediaAccess(activity))
    ret.put(
      "calls",
      granted(Manifest.permission.READ_CONTACTS) && granted(Manifest.permission.CALL_PHONE)
    )
    ret.put("calendar", granted(Manifest.permission.READ_CALENDAR))
    ret.put("running", OverlayService.isRunning())
    ret.put("last_insert", PasteAccessibilityService.lastDetail)
    invoke.resolve(ret)
  }

  /** Öffnet den passenden Dialog bzw. die passende Einstellungsseite. */
  @Command
  fun request(invoke: Invoke) {
    val kind = invoke.parseArgs(KindArgs::class.java).kind
    val pkg = Uri.parse("package:${activity.packageName}")
    when (kind) {
      "microphone" ->
        ActivityCompat.requestPermissions(activity, arrayOf(Manifest.permission.RECORD_AUDIO), 1)
      "notifications" ->
        ActivityCompat.requestPermissions(
          activity, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 2
        )
      "calls" ->
        ActivityCompat.requestPermissions(
          activity,
          arrayOf(Manifest.permission.READ_CONTACTS, Manifest.permission.CALL_PHONE),
          3
        )
      "calendar" ->
        ActivityCompat.requestPermissions(activity, arrayOf(Manifest.permission.READ_CALENDAR), 4)
      "overlay" ->
        activity.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, pkg))
      "accessibility" ->
        activity.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
      "battery" ->
        activity.startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg))
      "media_access" ->
        activity.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
      else -> {
        invoke.reject("Unbekannte Berechtigung: $kind")
        return
      }
    }
    invoke.resolve()
  }

  @Command
  fun startOverlay(invoke: Invoke) {
    if (!granted(Manifest.permission.RECORD_AUDIO)) {
      invoke.reject("Mikrofon-Berechtigung fehlt")
      return
    }
    if (!Settings.canDrawOverlays(activity)) {
      invoke.reject("Berechtigung \"Über anderen Apps anzeigen\" fehlt")
      return
    }
    ContextCompat.startForegroundService(activity, Intent(activity, OverlayService::class.java))
    invoke.resolve()
  }

  @Command
  fun stopOverlay(invoke: Invoke) {
    activity.stopService(Intent(activity, OverlayService::class.java))
    invoke.resolve()
  }

  @Command
  fun setState(invoke: Invoke) {
    OverlayService.setState(invoke.parseArgs(StateArgs::class.java).state)
    invoke.resolve()
  }

  // ---- Sprachbefehle ----

  private val appContext get() = activity.applicationContext

  @Command
  fun configure(invoke: Invoke) {
    val args = invoke.parseArgs(ConfigArgs::class.java)
    OverlayService.commandsLongPress = args.longpress
    CommandActions.clockPackage = args.clockApp
    ContactActions.calendarPackage = args.calendarApp
    ContactActions.phonePackage = args.phoneApp
    ContactActions.calendarShift = args.calendarShift
    ShellyControl.searchNet = args.searchNet
    ShellyControl.hostSuffix = args.hostSuffix
    invoke.resolve()
  }

  @Command
  fun shellyCheck(invoke: Invoke) {
    val args = invoke.parseArgs(ShellyCheckArgs::class.java)
    val devices = args.devices.map { it.id to it.name }
    Thread {
      val lines = ShellyControl.check(devices)
      val out = JSObject()
      val array = JSArray()
      lines.forEach { array.put(it) }
      out.put("lines", array)
      invoke.resolve(out)
    }.start()
  }

  @Command
  fun setMute(invoke: Invoke) {
    val muted = invoke.parseArgs(MuteArgs::class.java).muted
    MediaMute.set(appContext, muted)
    invoke.resolve()
  }

  @Command
  fun intentApps(invoke: Invoke) {
    val kind = invoke.parseArgs(KindOnlyArgs::class.java).kind
    val apps = JSArray()
    for ((label, pkg) in ContactActions.apps(appContext, kind)) {
      apps.put(JSObject().put("label", label).put("pkg", pkg))
    }
    invoke.resolve(JSObject().put("apps", apps))
  }

  @Command
  fun clockApps(invoke: Invoke) {
    val apps = JSArray()
    for ((label, pkg) in CommandActions.clockApps(appContext)) {
      apps.put(JSObject().put("label", label).put("pkg", pkg))
    }
    invoke.resolve(JSObject().put("apps", apps))
  }

  /** War die letzte Aufnahme ein Befehl (langer Druck)? Setzt den Merker zurück. */
  @Command
  fun takeCommandFlag(invoke: Invoke) {
    invoke.resolve(JSObject().put("value", OverlayService.takeCommandFlag()))
  }

  @Command
  fun listApps(invoke: Invoke) {
    val apps = JSArray()
    for ((label, pkg) in CommandActions.listApps(appContext)) {
      apps.put(JSObject().put("label", label).put("pkg", pkg))
    }
    invoke.resolve(JSObject().put("apps", apps))
  }

  @Command
  fun launchApp(invoke: Invoke) {
    invoke.resolve(CommandActions.launch(appContext, invoke.parseArgs(PkgArgs::class.java).pkg))
  }

  @Command
  fun torch(invoke: Invoke) {
    invoke.resolve(CommandActions.torch(appContext, invoke.parseArgs(ModeArgs::class.java).mode))
  }

  @Command
  fun media(invoke: Invoke) {
    invoke.resolve(CommandActions.media(appContext, invoke.parseArgs(ActionArgs::class.java).action))
  }

  @Command
  fun volume(invoke: Invoke) {
    invoke.resolve(
      CommandActions.volume(appContext, invoke.parseArgs(DirectionArgs::class.java).direction)
    )
  }

  @Command
  fun global(invoke: Invoke) {
    invoke.resolve(CommandActions.global(invoke.parseArgs(ActionArgs::class.java).action))
  }

  @Command
  fun timer(invoke: Invoke) {
    invoke.resolve(CommandActions.timer(appContext, invoke.parseArgs(CountdownArgs::class.java).seconds))
  }

  @Command
  fun alarm(invoke: Invoke) {
    val args = invoke.parseArgs(TimeArgs::class.java)
    invoke.resolve(CommandActions.alarm(appContext, args.hour, args.minute, args.weekday))
  }

  @Command
  fun shelly(invoke: Invoke) {
    val args = invoke.parseArgs(ShellyArgs::class.java)
    // Netzwerk darf nicht auf dem Hauptthread laufen.
    Thread {
      val failed = ShellyControl.set(appContext, args.devices.map { Pair(it.id, it.password) }, args.on)
      val list = JSArray()
      failed.forEach { list.put(it) }
      invoke.resolve(JSObject().put("failed", list))
    }.start()
  }

  @Command
  fun alarmEnsure(invoke: Invoke) {
    val args = invoke.parseArgs(AlarmEnsureArgs::class.java)
    Thread { invoke.resolve(ClockAutomation.alarmEnsure(appContext, args.hour, args.minute, args.days, args.label)) }.start()
  }

  @Command
  fun nextAlarm(invoke: Invoke) {
    invoke.resolve(CommandActions.nextAlarm(appContext))
  }

  @Command
  fun calendarOpen(invoke: Invoke) {
    invoke.resolve(ContactActions.calendarOpen(appContext))
  }

  @Command
  fun calendarEvent(invoke: Invoke) {
    val a = invoke.parseArgs(EventArgs::class.java)
    invoke.resolve(
      ContactActions.calendarEvent(
        appContext, a.title, a.kind, a.value, a.month, a.hour, a.minute, a.durationMin, a.pkg
      )
    )
  }

  @Command
  fun calendarSearch(invoke: Invoke) {
    val a = invoke.parseArgs(SearchArgs::class.java)
    // Eigener Thread: die Suche wartet auf die Kalender-App.
    Thread { invoke.resolve(ContactActions.calendarSearch(appContext, a.query, a.readAloud, a.pkg, a.readCount)) }.start()
  }

  @Command
  fun calendarDay(invoke: Invoke) {
    val a = invoke.parseArgs(DayArgs::class.java)
    Thread { invoke.resolve(ContactActions.calendarDay(appContext, a.kind, a.value, a.month, a.readCount)) }.start()
  }

  @Command
  fun stopSpeech(invoke: Invoke) {
    Feedback.stop()
    invoke.resolve(JSObject().put("ok", true))
  }

  @Command
  fun call(invoke: Invoke) {
    invoke.resolve(ContactActions.call(appContext, invoke.parseArgs(CallArgs::class.java).name))
  }

  @Command
  fun callChoice(invoke: Invoke) {
    invoke.resolve(ContactActions.choose(appContext, invoke.parseArgs(CallArgs::class.java).n))
  }

  @Command
  fun callPending(invoke: Invoke) {
    invoke.resolve(JSObject().put("ok", ContactActions.awaiting()))
  }

  @Command
  fun calendarFinish(invoke: Invoke) {
    val save = invoke.parseArgs(FinishArgs::class.java).save
    // Läuft auf einem eigenen Thread: das Warten auf den Knopf darf den Hauptthread nicht blockieren.
    Thread { invoke.resolve(ContactActions.finishEvent(save)) }.start()
  }

  @Command
  fun showAlarms(invoke: Invoke) {
    invoke.resolve(CommandActions.showAlarms(appContext))
  }

  @Command
  fun openUrl(invoke: Invoke) {
    val args = invoke.parseArgs(UrlArgs::class.java)
    invoke.resolve(CommandActions.openUrl(appContext, args.url, args.pkg))
  }

  @Command
  fun openSettings(invoke: Invoke) {
    invoke.resolve(CommandActions.settings(appContext, invoke.parseArgs(PageArgs::class.java).page))
  }

  @Command
  fun foregroundApp(invoke: Invoke) {
    invoke.resolve(JSObject().put("pkg", CommandActions.foreground()))
  }

  // ---- Sicherung der Einstellungen (verschlüsselte Datei) ----

  private fun backupResult(ok: Boolean, message: String? = null, json: String? = null): JSObject {
    val result = JSObject().put("ok", ok)
    if (message != null) result.put("message", message)
    if (json != null) result.put("json", json)
    return result
  }



  private var cameraPhotoUri: android.net.Uri? = null

  /** Öffnet die Kamera für OCR in voller Auflösung. */
  @Command
  fun captureImage(invoke: Invoke) {
    val photoFile = java.io.File(activity.cacheDir, "ocr_capture_${System.currentTimeMillis()}.jpg")
    cameraPhotoUri = androidx.core.content.FileProvider.getUriForFile(
      activity,
      "${activity.packageName}.fileprovider",
      photoFile
    )
    val intent = Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE)
      .putExtra(android.provider.MediaStore.EXTRA_OUTPUT, cameraPhotoUri)
    startActivityForResult(invoke, intent, "captureImageDone")
  }

  @app.tauri.annotation.ActivityCallback
  fun captureImageDone(invoke: Invoke, result: androidx.activity.result.ActivityResult) {
    val uri = cameraPhotoUri
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.resolve(JSObject().put("ok", false).put("message", "Abgebrochen"))
      return
    }
    Thread {
      try {
        val bytes = activity.contentResolver.openInputStream(uri)!!.use { it.readBytes() }
        val base64 = android.util.Base64.encodeToString(bytes, android.util.Base64.NO_WRAP)
        invoke.resolve(JSObject().put("ok", true).put("json", base64))
      } catch (e: Exception) {
        invoke.resolve(JSObject().put("ok", false).put("message", e.message))
      }
    }.start()
  }

  /** Öffnet den Bild-Dateidialog für OCR. */
  @Command
  fun pickImage(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("image/*")
    startActivityForResult(invoke, intent, "pickImageDone")
  }

  @app.tauri.annotation.ActivityCallback
  fun pickImageDone(invoke: Invoke, result: androidx.activity.result.ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.resolve(JSObject().put("ok", false).put("message", "Abgebrochen"))
      return
    }
    Thread {
      try {
        val bytes = activity.contentResolver.openInputStream(uri)!!.use { it.readBytes() }
        val base64 = android.util.Base64.encodeToString(bytes, android.util.Base64.NO_WRAP)
        val res = JSObject().put("ok", true).put("json", base64)
        invoke.resolve(res)
      } catch (e: Exception) {
        invoke.resolve(JSObject().put("ok", false).put("message", e.message))
      }
    }.start()
  }

  /** Öffnet den Android-Dateidialog „Speichern unter“ und schreibt die verschlüsselte Sicherung. */
  @Command
  fun backupExport(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("application/octet-stream")
      .putExtra(Intent.EXTRA_TITLE, "murmel-einstellungen.murmelbackup")
    startActivityForResult(invoke, intent, "backupExportDone")
  }

  @app.tauri.annotation.ActivityCallback
  fun backupExportDone(invoke: Invoke, result: androidx.activity.result.ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.resolve(backupResult(false, "Abgebrochen"))
      return
    }
    val args = invoke.parseArgs(BackupArgs::class.java)
    Thread {
      try {
        val bytes = SettingsBackup.encrypt(args.json.toByteArray(), args.password)
        activity.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(bytes) }
        invoke.resolve(backupResult(true))
      } catch (e: Exception) {
        invoke.resolve(backupResult(false, "Speichern fehlgeschlagen"))
      }
    }.start()
  }

  /** Öffnet den Android-Dateidialog, liest die Sicherung und entschlüsselt sie. */
  @Command
  fun backupImport(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("*/*")
    startActivityForResult(invoke, intent, "backupImportDone")
  }

  @app.tauri.annotation.ActivityCallback
  fun backupImportDone(invoke: Invoke, result: androidx.activity.result.ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.resolve(backupResult(false, "Abgebrochen"))
      return
    }
    val args = invoke.parseArgs(BackupArgs::class.java)
    Thread {
      try {
        val data = activity.contentResolver.openInputStream(uri)!!.use { it.readBytes() }
        val plain = SettingsBackup.decrypt(data, args.password)
        if (plain == null) {
          invoke.resolve(backupResult(false, "Falsches Passwort oder keine Murmel-Sicherung"))
        } else {
          invoke.resolve(backupResult(true, json = String(plain)))
        }
      } catch (e: Exception) {
        invoke.resolve(backupResult(false, "Datei lässt sich nicht lesen"))
      }
    }.start()
  }

  // ---- Modelldateien sichern und einlesen ----

  /** Dateidialog „Speichern unter“, dann wird die Modelldatei dorthin kopiert. */
  @Command
  fun modelExport(invoke: Invoke) {
    val args = invoke.parseArgs(ModelExportArgs::class.java)
    val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("application/octet-stream")
      .putExtra(Intent.EXTRA_TITLE, args.name)
    startActivityForResult(invoke, intent, "modelExportDone")
  }

  @app.tauri.annotation.ActivityCallback
  fun modelExportDone(invoke: Invoke, result: androidx.activity.result.ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.resolve(backupResult(false, "Abgebrochen"))
      return
    }
    val args = invoke.parseArgs(ModelExportArgs::class.java)
    Thread {
      try {
        java.io.File(args.path).inputStream().use { input ->
          activity.contentResolver.openOutputStream(uri, "wt")!!.use { out -> input.copyTo(out, 1 shl 20) }
        }
        invoke.resolve(backupResult(true))
      } catch (e: Exception) {
        invoke.resolve(backupResult(false, "Sichern fehlgeschlagen"))
      }
    }.start()
  }

  /** Dateidialog „Öffnen“, dann wird die Datei in den Modellordner kopiert (mit Prüfsumme). */
  @Command
  fun modelImport(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
      .addCategory(Intent.CATEGORY_OPENABLE)
      .setType("*/*")
    startActivityForResult(invoke, intent, "modelImportDone")
  }

  @app.tauri.annotation.ActivityCallback
  fun modelImportDone(invoke: Invoke, result: androidx.activity.result.ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.resolve(backupResult(false, "Abgebrochen"))
      return
    }
    val args = invoke.parseArgs(ModelImportArgs::class.java)
    Thread {
      try {
        val name = activity.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
          val column = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
          if (column >= 0 && cursor.moveToFirst()) cursor.getString(column) else null
        } ?: uri.lastPathSegment?.substringAfterLast('/') ?: "modell"
        val tmp = java.io.File(args.dir, "murmel-import.tmp")
        val digest = java.security.MessageDigest.getInstance("SHA-256")
        activity.contentResolver.openInputStream(uri)!!.use { input ->
          tmp.outputStream().use { out ->
            val buffer = ByteArray(1 shl 20)
            while (true) {
              val n = input.read(buffer)
              if (n < 0) break
              digest.update(buffer, 0, n)
              out.write(buffer, 0, n)
            }
          }
        }
        val sha = digest.digest().joinToString("") { "%02x".format(it) }
        val json = JSObject().put("name", name).put("sha256", sha).put("tmp", tmp.absolutePath)
        invoke.resolve(backupResult(true, json = json.toString()))
      } catch (e: Exception) {
        invoke.resolve(backupResult(false, "Datei lässt sich nicht lesen"))
      }
    }.start()
  }

  /** Timer löschen/pausieren/fortsetzen durch Bedienen der Uhr-App (dauert ein paar Sekunden). */
  @Command
  fun clockTimer(invoke: Invoke) {
    val action = invoke.parseArgs(ActionArgs::class.java).action
    Thread { invoke.resolve(ClockAutomation.timer(appContext, action)) }.start()
  }

  /** Alle Wecker (oder alle einer Uhrzeit) ein- oder ausschalten, ohne sie zu löschen. */
  @Command
  fun alarmSwitch(invoke: Invoke) {
    val args = invoke.parseArgs(AlarmSwitchArgs::class.java)
    Thread { invoke.resolve(ClockAutomation.alarmSwitch(appContext, args.on, args.hour, args.minute, args.days, args.label)) }.start()
  }

  /** Medienlautstärke auf einen Zielwert in Prozent stellen. */
  @Command
  fun volumeSet(invoke: Invoke) {
    invoke.resolve(CommandActions.volumeSet(appContext, invoke.parseArgs(PercentArgs::class.java).percent))
  }

  /** Medienlautstärke um Prozent des Bereichs ändern. */
  @Command
  fun volumeBy(invoke: Invoke) {
    invoke.resolve(CommandActions.volumeBy(appContext, invoke.parseArgs(PercentArgs::class.java).percent))
  }

  /** Alles stumm schalten (Medien, Klingelton, Benachrichtigungen) und die Lautstärken merken, oder zurückstellen. */
  @Command
  fun muteAll(invoke: Invoke) {
    val on = invoke.parseArgs(MuteAllArgs::class.java).on
    invoke.resolve(VolumeMute.set(appContext, on))
  }

  @Command
  fun selfDestruct(invoke: Invoke) {
    invoke.resolve(SelfDestruct.start(appContext, invoke.parseArgs(SecondsArgs::class.java).seconds))
  }

  @Command
  fun selfDestructCancel(invoke: Invoke) {
    invoke.resolve(SelfDestruct.cancel())
  }

  @Command
  fun stopClock(invoke: Invoke) {
    val args = invoke.parseArgs(ClockArgs::class.java)
    invoke.resolve(CommandActions.stopClock(appContext, args.what, args.delete))
  }

  @Command
  fun feedback(invoke: Invoke) {
    val args = invoke.parseArgs(FeedbackArgs::class.java)
    Feedback.show(appContext, args.kind, args.text, args.mode, args.vibrate, args.rate, args.pitch)
    invoke.resolve()
  }

  @Command
  fun speakText(invoke: Invoke) {
    val args = invoke.parseArgs(SpeakTextArgs::class.java)
    Feedback.speakText(appContext, args.text, args.lang, args.voice, args.rate, args.pitch)
    invoke.resolve()
  }

  @Command
  fun listVoices(invoke: Invoke) {
    val args = invoke.parseArgs(VoicesArgs::class.java)
    Feedback.voices(appContext, args.lang) { names ->
      val result = JSObject()
      result.put("voices", org.json.JSONArray(names))
      invoke.resolve(result)
    }
  }

  @Command
  fun openVoiceSettings(invoke: Invoke) {
    Feedback.openVoiceSettings(appContext)
    invoke.resolve()
  }

  @Command
  fun fieldState(invoke: Invoke) {
    invoke.resolve(PasteAccessibilityService.fieldState())
  }

  @Command
  fun setField(invoke: Invoke) {
    val args = invoke.parseArgs(FieldArgs::class.java)
    invoke.resolve(PasteAccessibilityService.setField(args.text, args.start, args.end))
  }

  @Command
  fun fieldAction(invoke: Invoke) {
    invoke.resolve(PasteAccessibilityService.fieldAction(invoke.parseArgs(ActionArgs::class.java).action))
  }

  @Command
  fun scroll(invoke: Invoke) {
    val args = invoke.parseArgs(ScrollArgs::class.java)
    invoke.resolve(PasteAccessibilityService.scroll(args.down, args.amount))
  }

  @Command
  fun insertText(invoke: Invoke) {
    val args = invoke.parseArgs(TextArgs::class.java)
    val result = PasteAccessibilityService.insert(args.text, args.method)
    if (result != PasteAccessibilityService.INSERTED) {
      // Kurze Meldung, warum der Text nur in der Zwischenablage liegt.
      val reason = PasteAccessibilityService.lastDetail
      Handler(Looper.getMainLooper()).post {
        Toast.makeText(
          activity.applicationContext,
          "Murmel: $reason. Text liegt in der Zwischenablage.",
          Toast.LENGTH_LONG
        ).show()
      }
    }
    invoke.resolve(JSObject().put("result", result))
  }
}
