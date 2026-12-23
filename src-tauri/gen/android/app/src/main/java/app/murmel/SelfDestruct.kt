package app.murmel

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.accessibility.AccessibilityNodeInfo
import app.tauri.plugin.JSObject

/**
 * „Selbstzerstörungssequenz“: ein Countdown mit roter Restzeit-Blase. Nach Ablauf öffnet Murmel das
 * Ausschaltmenü und tippt „Ausschalten“ über die Bedienungshilfe (eine App darf das Handy sonst nicht
 * ausschalten). Hängt von der Beschriftung des Menüs auf dem Gerät ab.
 */
object SelfDestruct {
  private val main = Handler(Looper.getMainLooper())
  private var endAt = 0L
  private var running = false

  private fun ok() = JSObject().put("ok", true)
  private fun fail(message: String) = JSObject().put("ok", false).put("message", message)

  private val tick = object : Runnable {
    override fun run() {
      if (!running) return
      val left = ((endAt - SystemClock.elapsedRealtime() + 999) / 1000).toInt()
      if (left <= 0) {
        running = false
        OverlayService.showBubble("Herunterfahren …", "danger")
        Thread { shutDown() }.start()
        return
      }
      OverlayService.showBubble("Selbstzerstörung in ${text(left)}", "danger")
      main.postDelayed(this, 500)
    }
  }

  /** „1:30:00“, „2:30“ oder „15 Sekunden“, wie in der Rust-Logik. */
  private fun text(seconds: Int): String {
    val h = seconds / 3600
    val m = seconds % 3600 / 60
    val s = seconds % 60
    return when {
      h > 0 -> "%d:%02d:%02d".format(h, m, s)
      m > 0 -> "%d:%02d".format(m, s)
      else -> "$s Sekunden"
    }
  }

  fun start(context: Context, seconds: Int): JSObject {
    if (seconds <= 0) return fail("Countdown fehlt")
    if (PasteAccessibilityService.instance == null) {
      return fail("Die Bedienungshilfe ist aus: Murmel könnte am Ende nicht ausschalten")
    }
    main.removeCallbacks(tick)
    endAt = SystemClock.elapsedRealtime() + seconds * 1000L
    running = true
    main.post(tick)
    return ok()
  }

  fun cancel(): JSObject {
    if (!running) return fail("Es läuft keine Selbstzerstörung")
    running = false
    main.removeCallbacks(tick)
    OverlayService.hideBubble()
    return ok()
  }

  // ---- Ausschalten über das Ausschaltmenü ----

  private val offWords = listOf("ausschalten", "herunterfahren", "power off", "shut down", "ausschalt", "poweroff")
  private val notWords = listOf("neu", "restart", "reboot", "notruf", "emergency")

  private fun label(node: AccessibilityNodeInfo): String =
    listOfNotNull(node.text, node.contentDescription).joinToString(" ").lowercase()

  private fun findOff(root: AccessibilityNodeInfo): AccessibilityNodeInfo? {
    var found: AccessibilityNodeInfo? = null
    fun walk(n: AccessibilityNodeInfo) {
      if (found != null) return
      val text = label(n)
      if (text.isNotEmpty() && offWords.any { text.contains(it) } && notWords.none { text.contains(it) }) {
        var current: AccessibilityNodeInfo? = n
        var depth = 0
        while (current != null && depth < 4) {
          if (current.isClickable) { found = current; return }
          current = current.parent
          depth++
        }
      }
      for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it) }
    }
    walk(root)
    return found
  }

  private fun clickOff(service: AccessibilityService, timeoutMs: Long): Boolean {
    val end = System.currentTimeMillis() + timeoutMs
    while (System.currentTimeMillis() < end) {
      service.rootInActiveWindow?.let { root ->
        findOff(root)?.let { if (it.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return true }
      }
      Thread.sleep(300)
    }
    return false
  }

  private fun shutDown() {
    val service = PasteAccessibilityService.instance
    if (service == null) {
      OverlayService.showBubble("Ausschalten nicht möglich: Bedienungshilfe aus", "fail")
      return
    }
    service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_POWER_DIALOG)
    if (!clickOff(service, 6000)) {
      OverlayService.showBubble("Ausschalten-Knopf nicht gefunden", "fail")
      return
    }
    // Manche Geräte fragen noch einmal nach.
    Thread.sleep(800)
    clickOff(service, 3000)
  }
}
