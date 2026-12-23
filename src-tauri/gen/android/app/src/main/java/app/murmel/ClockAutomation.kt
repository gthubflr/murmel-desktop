package app.murmel

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.content.Intent
import android.provider.AlarmClock
import android.view.accessibility.AccessibilityNodeInfo
import app.tauri.plugin.JSObject

/**
 * Timer löschen, pausieren und fortsetzen durch Bedienen der Uhr-App über die
 * Bedienungshilfe: Die Timer-Seite wird geöffnet und der passende Knopf angetippt, wie es
 * ein Mensch täte. Nötig, weil Uhr-Apps diese Aufträge über die offizielle Schnittstelle
 * nicht annehmen. Abhängig von der Beschriftung der Knöpfe in der Uhr-App.
 */
object ClockAutomation {
  private const val GOOGLE_CLOCK = "com.google.android.deskclock"

  private fun ok(message: String? = null) = JSObject().put("ok", true).also {
    if (message != null) it.put("message", message)
  }

  private fun fail(message: String) = JSObject().put("ok", false).put("message", message)

  /** Wörter in der Beschriftung (Text oder Bedienungshilfe-Beschreibung) pro Aktion. */
  private fun labels(action: String): List<String> = when (action) {
    "delete", "deleteAll" -> listOf("lösch", "delete", "entfern", "remove")
    "pause" -> listOf("pause", "pausier", "anhalten")
    else -> listOf("fortsetz", "weiter", "resume", "start", "play", "abspiel")
  }

  fun timer(context: Context, action: String): JSObject {
    val service = PasteAccessibilityService.instance
      ?: return fail("Die Bedienungshilfe ist aus")
    val pkg = CommandActions.clockPackage.ifEmpty {
      if (isInstalled(context, GOOGLE_CLOCK)) GOOGLE_CLOCK else ""
    }
    val intent = Intent(AlarmClock.ACTION_SHOW_TIMERS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    if (pkg.isNotEmpty()) intent.setPackage(pkg)
    try {
      context.startActivity(intent)
    } catch (e: Exception) {
      return fail("Uhr-App lässt sich nicht öffnen")
    }

    val words = labels(action)
    var clicked = 0
    val repeat = if (action == "deleteAll") 12 else 1
    for (round in 0 until repeat) {
      val found = waitForButton(service, pkg, words, 5000)
      if (found == null) {
        if (clicked > 0) break
        return fail("Knopf nicht gefunden (gesehen: ${seen(service)})")
      }
      if (!click(found)) {
        if (clicked > 0) break
        return fail("Knopf lässt sich nicht antippen")
      }
      clicked++
      Thread.sleep(700)
    }
    // Zurück in die vorherige App.
    Thread.sleep(300)
    service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
    return ok()
  }

  /** Uhrzeit (Stunde 0–23, Minute) aus einem Text wie „7:30“, „07:30“, „7:30 PM“ oder „7 Uhr 30“. */
  fun parseClockTime(text: String): Pair<Int, Int>? {
    val colon = Regex("""(\d{1,2}):(\d{2})\s*([AaPp]\.?[Mm]\.?)?""").find(text)
    val words = Regex("""(\d{1,2}) Uhr (\d{1,2})""").find(text)
    val (h, m, suffix) = when {
      colon != null -> Triple(colon.groupValues[1].toInt(), colon.groupValues[2].toInt(), colon.groupValues[3])
      words != null -> Triple(words.groupValues[1].toInt(), words.groupValues[2].toInt(), "")
      else -> return null
    }
    if (m > 59) return null
    val pm = suffix.startsWith("p", ignoreCase = true)
    val am = suffix.startsWith("a", ignoreCase = true)
    val hour = when {
      pm && h in 1..11 -> h + 12
      am && h == 12 -> 0
      else -> h
    }
    return if (hour in 0..23) hour to m else null
  }

  private fun allText(node: AccessibilityNodeInfo): String {
    val sb = StringBuilder()
    fun walk(n: AccessibilityNodeInfo) {
      n.text?.let { sb.append(it).append(' ') }
      n.contentDescription?.let { sb.append(it).append(' ') }
      for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it) }
    }
    walk(node)
    return sb.toString()
  }

  /** Uhrzeit der Weckerzeile, zu der der Schalter gehört: im kleinsten Elternteil, das eine Zeit zeigt. */
  private fun rowTime(switch: AccessibilityNodeInfo): Pair<Pair<Int, Int>, String>? {
    var current: AccessibilityNodeInfo? = switch.parent
    var depth = 0
    while (current != null && depth < 6) {
      val text = allText(current)
      parseClockTime(text)?.let { return it to text }
      current = current.parent
      depth++
    }
    return null
  }

  private fun switches(root: AccessibilityNodeInfo): List<AccessibilityNodeInfo> {
    val list = mutableListOf<AccessibilityNodeInfo>()
    fun walk(n: AccessibilityNodeInfo) {
      if (n.isCheckable && n.className?.toString()?.contains("Switch", ignoreCase = true) == true) list += n
      for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it) }
    }
    walk(root)
    return list
  }

  private fun scrollable(root: AccessibilityNodeInfo): AccessibilityNodeInfo? {
    var found: AccessibilityNodeInfo? = null
    fun walk(n: AccessibilityNodeInfo) {
      if (found == null && n.isScrollable) found = n
      for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it) }
    }
    walk(root)
    return found
  }

  /**
   * Alle Wecker (hour < 0) oder alle einer Uhrzeit ein- oder ausschalten, ohne sie zu löschen:
   * die Weckerliste der Uhr-App öffnen und die Schalter antippen, die nicht schon richtig stehen.
   */
  fun alarmSwitch(context: Context, on: Boolean, hour: Int, minute: Int): JSObject {
    val service = PasteAccessibilityService.instance
      ?: return fail("Die Bedienungshilfe ist aus")
    val pkg = CommandActions.clockPackage.ifEmpty {
      if (isInstalled(context, GOOGLE_CLOCK)) GOOGLE_CLOCK else ""
    }
    val intent = Intent(AlarmClock.ACTION_SHOW_ALARMS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    if (pkg.isNotEmpty()) intent.setPackage(pkg)
    try {
      context.startActivity(intent)
    } catch (e: Exception) {
      return fail("Uhr-App lässt sich nicht öffnen")
    }
    // Warten, bis die Weckerliste mit Schaltern da ist.
    val end = System.currentTimeMillis() + 6000
    while (System.currentTimeMillis() < end) {
      val root = service.rootInActiveWindow
      if (root != null && (pkg.isEmpty() || root.packageName == pkg) && switches(root).isNotEmpty()) break
      Thread.sleep(300)
    }
    var matched = 0
    var changed = 0
    val rows = mutableSetOf<String>()
    for (round in 0 until 20) {
      val root = service.rootInActiveWindow ?: break
      if (pkg.isNotEmpty() && root.packageName != pkg) break
      var fresh = false
      for (node in switches(root)) {
        val (time, text) = rowTime(node) ?: continue
        if (hour >= 0 && time != (hour to minute)) continue
        if (rows.add(text)) fresh = true
        matched++
        if (node.isChecked != on && click(node)) {
          changed++
          Thread.sleep(250)
        }
      }
      val list = scrollable(root)
      if (list == null || (!fresh && round > 0)) break
      if (!list.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) break
      Thread.sleep(600)
    }
    val sample = seen(service)
    Thread.sleep(300)
    service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
    val state = if (on) "eingeschaltet" else "ausgeschaltet"
    val which = if (hour >= 0) "um %02d:%02d ".format(hour, minute) else ""
    return when {
      matched == 0 && hour >= 0 -> fail("Kein Wecker um %02d:%02d gefunden".format(hour, minute))
      matched == 0 -> fail("Keine Wecker gefunden (gesehen: $sample)")
      changed == 0 -> ok("Die Wecker ${which}waren schon $state")
      else -> ok("$changed Wecker ${which}$state")
    }
  }

  private fun isInstalled(context: Context, pkg: String): Boolean =
    runCatching { context.packageManager.getPackageInfo(pkg, 0) }.isSuccess

  /** Wartet, bis die Uhr-App vorne ist und einen passenden Knopf zeigt. */
  private fun waitForButton(
    service: AccessibilityService, pkg: String, words: List<String>, timeoutMs: Long
  ): AccessibilityNodeInfo? {
    val end = System.currentTimeMillis() + timeoutMs
    while (System.currentTimeMillis() < end) {
      val root = service.rootInActiveWindow
      if (root != null && (pkg.isEmpty() || root.packageName == pkg)) {
        findButton(root, words)?.let { return it }
      }
      Thread.sleep(300)
    }
    return null
  }

  private fun label(node: AccessibilityNodeInfo): String =
    listOfNotNull(node.contentDescription, node.text).joinToString(" ").lowercase()

  /** Erster antippbarer Knopf (von oben nach unten, links nach rechts), dessen Beschriftung passt. */
  private fun findButton(root: AccessibilityNodeInfo, words: List<String>): AccessibilityNodeInfo? {
    var best: AccessibilityNodeInfo? = null
    fun walk(node: AccessibilityNodeInfo) {
      val text = label(node)
      if (text.isNotEmpty() && words.any { text.contains(it) }) {
        val target = clickableSelfOrParent(node)
        if (target != null && best == null) best = target
      }
      for (i in 0 until node.childCount) node.getChild(i)?.let { walk(it) }
    }
    walk(root)
    return best
  }

  private fun clickableSelfOrParent(node: AccessibilityNodeInfo): AccessibilityNodeInfo? {
    var current: AccessibilityNodeInfo? = node
    var depth = 0
    while (current != null && depth < 4) {
      if (current.isClickable) return current
      current = current.parent
      depth++
    }
    return null
  }

  private fun click(node: AccessibilityNodeInfo): Boolean =
    node.performAction(AccessibilityNodeInfo.ACTION_CLICK)

  /** Beschriftungen auf dem Bildschirm, für die Fehlermeldung (hilft beim Nachbessern). */
  private fun seen(service: AccessibilityService): String {
    val root = service.rootInActiveWindow ?: return "nichts"
    val labels = linkedSetOf<String>()
    fun walk(node: AccessibilityNodeInfo) {
      val text = listOfNotNull(node.contentDescription, node.text).joinToString(" ").trim()
      if (text.isNotEmpty() && node.isClickable) labels.add(text.take(24))
      for (i in 0 until node.childCount) node.getChild(i)?.let { walk(it) }
    }
    walk(root)
    return labels.take(10).joinToString(" | ").ifEmpty { "keine Knöpfe" }
  }
}
