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

  private val dayNames = mapOf(
    "monday" to 2, "montag" to 2, "tuesday" to 3, "dienstag" to 3, "wednesday" to 4, "mittwoch" to 4,
    "thursday" to 5, "donnerstag" to 5, "friday" to 6, "freitag" to 6, "saturday" to 7, "samstag" to 7,
    "sunday" to 1, "sonntag" to 1
  )

  // „Mon, Dec 28“ / „Mo., 28. Dez.“: ein Datum, kein Wiederholungstag (der Wecker klingelt nur einmal).
  private val datePattern = Regex(
    """\b[\p{L}]{2,10}\.?,\s+(\p{L}{3,10}\.?\s+\d{1,2}\b|\d{1,2}\.)""",
    RegexOption.IGNORE_CASE
  )

  /** Wochentage (1 = Sonntag … 7 = Samstag), an denen der Wecker der Zeile wiederholt klingelt; leer = einmalig. */
  fun rowDays(text: String): Set<Int> {
    val lower = text.lowercase()
    if (Regex("""every day|jeden tag|täglich|daily""").containsMatchIn(lower)) return (1..7).toSet()
    val found = dayNames.filter { (name, _) -> Regex("""\b$name\b""").containsMatchIn(lower) }.values.toSet()
    if (found.isEmpty()) return emptySet()
    // Ein Datum mit Wochentag zeigt einen einmaligen Wecker.
    val withoutLists = Regex("""(?:\p{L}{2,10}\.?,\s*){1,6}\p{L}{2,10}\.?""").replace(text, " ")
    if (datePattern.containsMatchIn(text) && !withoutLists.isBlank() && found.size == 1) return emptySet()
    return found
  }

  private fun switches(root: AccessibilityNodeInfo): List<AccessibilityNodeInfo> {
    val list = mutableListOf<AccessibilityNodeInfo>()
    fun walk(n: AccessibilityNodeInfo) {
      // Nur sichtbare Schalter: der Baum enthält auch wiederverwendete, nicht mehr sichtbare Zeilen.
      if (n.isCheckable && n.isVisibleToUser &&
        n.className?.toString()?.contains("Switch", ignoreCase = true) == true) list += n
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

  /** Zustand aller sichtbaren Schalter als Text: zeigt, ob sich die Liste noch bewegt oder verändert. */
  private fun snapshot(root: AccessibilityNodeInfo): String =
    switches(root).joinToString("|") { "${it.contentDescription}:${it.isChecked}:${it.className}" }

  private fun clockRoot(service: AccessibilityService, pkg: String): AccessibilityNodeInfo? {
    val root = service.rootInActiveWindow ?: return null
    return if (pkg.isEmpty() || root.packageName == pkg) root else null
  }

  /** Wartet, bis die Liste ruhig steht (zwei gleiche Abbilder hintereinander), und liefert sie. */
  private fun settled(service: AccessibilityService, pkg: String, maxMs: Long = 3000): AccessibilityNodeInfo? {
    val end = System.currentTimeMillis() + maxMs
    var last: String? = null
    var root: AccessibilityNodeInfo? = null
    while (System.currentTimeMillis() < end) {
      root = clockRoot(service, pkg)
      val now = root?.let { snapshot(it) }
      if (now != null && now == last) return root
      last = now
      Thread.sleep(120)
    }
    return clockRoot(service, pkg) ?: root
  }

  /** Ganz nach oben scrollen: die Uhr-App merkt sich die Position vom letzten Mal. */
  private fun scrollToTop(service: AccessibilityService, pkg: String) {
    for (i in 0 until 60) {
      val root = settled(service, pkg) ?: return
      val list = scrollable(root) ?: return
      val before = snapshot(root)
      if (!list.performAction(AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD)) return
      Thread.sleep(250)
      val after = settled(service, pkg)?.let { snapshot(it) }
      if (after == before) return
    }
  }

  private class Sweep(val rows: MutableSet<String> = mutableSetOf(), var changed: Int = 0, var failed: Int = 0)

  /** Einmal von oben nach unten durch die Liste: jeden passenden Schalter, der falsch steht, umlegen. */
  private fun sweep(
    service: AccessibilityService, pkg: String, on: Boolean, hour: Int, minute: Int,
    days: Set<Int>?, forward: Boolean, fromTop: Boolean
  ): Sweep {
    val result = Sweep()
    if (fromTop) scrollToTop(service, pkg)
    for (page in 0 until 80) {
      val root = settled(service, pkg) ?: break
      val visible = switches(root)
      android.util.Log.i("MurmelWecker", "Seite $page (${if (forward) "abwärts" else "aufwärts"}): ${visible.size} Schalter: " +
        visible.joinToString(",") { "${it.contentDescription}=${it.isChecked}" })
      for (node in visible) {
        val (time, text) = rowTime(node) ?: continue
        if (hour >= 0 && time != (hour to minute)) continue
        if (days != null && rowDays(text) != days) continue
        result.rows.add(text)
        if (node.isChecked == on) continue
        // Der Knoten kann nach dem Scrollen für eine andere Zeile wiederverwendet worden sein: neu lesen.
        node.refresh()
        val again = rowTime(node)
        if (again == null || again.second != text || node.isChecked == on) {
          android.util.Log.i("MurmelWecker", "übersprungen nach refresh: $text -> ${again?.second} checked=${node.isChecked}")
          continue
        }
        if (click(node)) {
          Thread.sleep(150)
          node.refresh()
          if (node.isChecked == on) result.changed++ else result.failed++
        }
      }
      val after = settled(service, pkg) ?: break
      val list = scrollable(after) ?: break
      val before = snapshot(after)
      val direction = if (forward) AccessibilityNodeInfo.ACTION_SCROLL_FORWARD else AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD
      if (!list.performAction(direction)) break
      Thread.sleep(300)
      val next = settled(service, pkg) ?: break
      if (snapshot(next) == before) break
    }
    return result
  }

  private class Outcome(
    val error: String? = null, val matched: Int = 0, val changed: Int = 0, val failed: Int = 0, val sample: String = ""
  )

  /**
   * Öffnet die Weckerliste der Uhr-App und schaltet alle Wecker, die zu Uhrzeit (hour < 0 = jede) und Tagen
   * (`null` = beliebig, leer = einmalige) passen, ein oder aus, wenn sie nicht schon so stehen.
   * Danach prüft ein zweiter Durchgang die ganze Liste, bis nichts mehr falsch steht.
   */
  private fun runSwitch(context: Context, on: Boolean, hour: Int, minute: Int, days: Set<Int>?): Outcome {
    val service = PasteAccessibilityService.instance
      ?: return Outcome(error = "Die Bedienungshilfe ist aus")
    val pkg = CommandActions.clockPackage.ifEmpty {
      if (isInstalled(context, GOOGLE_CLOCK)) GOOGLE_CLOCK else ""
    }
    val intent = Intent(AlarmClock.ACTION_SHOW_ALARMS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    if (pkg.isNotEmpty()) intent.setPackage(pkg)
    try {
      context.startActivity(intent)
    } catch (e: Exception) {
      return Outcome(error = "Uhr-App lässt sich nicht öffnen")
    }
    // Warten, bis die Weckerliste mit Schaltern da ist.
    val end = System.currentTimeMillis() + 6000
    while (System.currentTimeMillis() < end) {
      val root = clockRoot(service, pkg)
      if (root != null && switches(root).isNotEmpty()) break
      Thread.sleep(300)
    }
    var matched = 0
    var changed = 0
    var failed = 0
    for (pass in 0 until 6) {
      // Der erste Durchgang beginnt oben; jeder weitere geht zurück in die Gegenrichtung (kein erneutes Hochscrollen).
      val result = sweep(service, pkg, on, hour, minute, days, forward = pass % 2 == 0, fromTop = pass == 0)
      if (pass == 0) matched = result.rows.size
      changed += result.changed
      failed = result.failed
      android.util.Log.i("MurmelWecker", "Durchgang $pass: ${result.rows.size} Wecker, ${result.changed} umgelegt, ${result.failed} fehlgeschlagen")
      // Nichts mehr umzulegen und nichts gescheitert: fertig.
      if (result.changed == 0 && result.failed == 0) break
      if (matched == 0) break
    }
    val sample = seen(service)
    Thread.sleep(300)
    service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
    return Outcome(null, matched, changed, failed, sample)
  }

  private fun describe(hour: Int, minute: Int, label: String): String {
    val time = if (hour >= 0) "um %02d:%02d".format(hour, minute) else ""
    return listOf(time, label).filter { it.isNotEmpty() }.joinToString(" ")
  }

  /** Wecker nach Uhrzeit (hour < 0 = alle) und Tagen (leer = egal) ein- oder ausschalten, ohne sie zu löschen. */
  fun alarmSwitch(context: Context, on: Boolean, hour: Int, minute: Int, days: IntArray, label: String): JSObject {
    val out = runSwitch(context, on, hour, minute, if (days.isEmpty()) null else days.toSet())
    out.error?.let { return fail(it) }
    val state = if (on) "eingeschaltet" else "ausgeschaltet"
    val which = describe(hour, minute, label).let { if (it.isEmpty()) "" else "$it " }
    return when {
      out.matched == 0 && (hour >= 0 || days.isNotEmpty()) -> fail("Kein Wecker ${which}gefunden")
      out.matched == 0 -> fail("Keine Wecker gefunden (gesehen: ${out.sample})")
      out.failed > 0 -> fail("${out.failed} Wecker ${which}ließen sich nicht ${if (on) "ein" else "aus"}schalten")
      out.changed == 0 -> ok("Die Wecker ${which}waren schon $state")
      else -> ok("${out.changed} Wecker ${which}$state")
    }
  }

  /**
   * Wecker stellen, aber erst nachsehen: gibt es schon einen zu dieser Uhrzeit und diesen Tagen (leer = einmalig),
   * wird er eingeschaltet, falls er aus ist, und sonst nichts getan. Nur wenn es keinen gibt, wird er neu gestellt.
   * Ohne Bedienungshilfe (Liste nicht lesbar) wird wie früher einfach gestellt.
   */
  fun alarmEnsure(context: Context, hour: Int, minute: Int, days: IntArray, label: String): JSObject {
    val what = describe(hour, minute, label).replace("um ", "")
    val create = { CommandActions.alarmDays(context, hour, minute, days).also { it.put("message", "Wecker $what gestellt") } }
    val out = runSwitch(context, true, hour, minute, days.toSet())
    if (out.error != null) return create()
    return when {
      out.failed > 0 -> fail("Wecker $what ließ sich nicht einschalten")
      out.matched == 0 -> create()
      out.changed > 0 -> ok("Wecker $what war aus und ist jetzt an")
      else -> ok("Wecker $what gibt es schon und ist an")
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
