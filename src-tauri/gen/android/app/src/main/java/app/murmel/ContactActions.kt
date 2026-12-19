package app.murmel

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.CalendarContract
import android.provider.ContactsContract
import android.accessibilityservice.AccessibilityService
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.content.ContextCompat
import app.tauri.plugin.JSObject
import java.util.Calendar

/** Kalender-Termine und Anrufe per Sprache. Kontakte werden nur lokal gelesen. */
object ContactActions {

  private fun ok(message: String? = null) =
    JSObject().put("ok", true).also { if (message != null) it.put("message", message) }

  private fun fail(message: String) = JSObject().put("ok", false).put("message", message)

  // ---- Kalender ----

  /** Gewählte Kalender-App (Paketname), leer = Standard. */
  @Volatile var calendarPackage: String = ""

  /** Zeit um den Zeitzonen-Versatz zurückschieben (für Apps, die ihn doppelt addieren). */
  @Volatile var calendarShift: Boolean = false

  /** Gewählte Telefon-App (Paketname), leer = Standard. */
  @Volatile var phonePackage: String = ""

  /** Apps, die Termine anlegen (`calendar`) bzw. Nummern wählen (`phone`) können. */
  fun apps(context: Context, kind: String): List<Pair<String, String>> {
    val pm = context.packageManager
    val intent = if (kind == "calendar") {
      Intent(Intent.ACTION_INSERT, CalendarContract.Events.CONTENT_URI)
    } else {
      Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", "112", null))
    }
    return pm.queryIntentActivities(intent, 0)
      .map { Pair(it.loadLabel(pm).toString(), it.activityInfo.packageName) }
      .distinctBy { it.second }
  }

  fun calendarOpen(context: Context): JSObject {
    val chosen = calendarPackage.takeIf { it.isNotEmpty() }
      ?.let { context.packageManager.getLaunchIntentForPackage(it) }
    val intent = (chosen ?: Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_APP_CALENDAR))
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    return try {
      context.startActivity(intent)
      ok()
    } catch (e: ActivityNotFoundException) {
      fail("Keine Kalender-App gefunden")
    }
  }

  /**
   * Beginn des Termins in Millisekunden. `kind`: none, today, tomorrow, dayAfter, weekday
   * (`value` 1 = Sonntag … 7), date (`value` = Tag, `month`).
   */
  fun startMillis(
    kind: String, value: Int, month: Int, hour: Int, minute: Int, now: Calendar = Calendar.getInstance()
  ): Long {
    val c = now.clone() as Calendar
    c.set(Calendar.HOUR_OF_DAY, hour)
    c.set(Calendar.MINUTE, minute)
    c.set(Calendar.SECOND, 0)
    c.set(Calendar.MILLISECOND, 0)
    when (kind) {
      "tomorrow" -> c.add(Calendar.DAY_OF_YEAR, 1)
      "dayAfter" -> c.add(Calendar.DAY_OF_YEAR, 2)
      "weekday" -> {
        // Der nächste solche Wochentag; ist heute schon der Tag, aber die Zeit vorbei, in einer Woche.
        var diff = (value - c.get(Calendar.DAY_OF_WEEK) + 7) % 7
        if (diff == 0 && c.before(now)) diff = 7
        c.add(Calendar.DAY_OF_YEAR, diff)
      }
      "date" -> {
        c.set(Calendar.DAY_OF_MONTH, 1)
        c.set(Calendar.MONTH, month - 1)
        c.set(Calendar.DAY_OF_MONTH, value)
        if (c.before(now)) c.add(Calendar.YEAR, 1)
      }
      "none" -> if (c.before(now)) c.add(Calendar.DAY_OF_YEAR, 1)
    }
    return c.timeInMillis
  }

  fun calendarEvent(
    context: Context, title: String, kind: String, value: Int, month: Int, hour: Int, minute: Int,
    durationMin: Int, pkg: String
  ): JSObject {
    val real = startMillis(kind, value, month, hour, minute)
    // A-Kalender zeigt den Beginn sonst um den Zeitzonen-Versatz (MEZ: 1 Stunde) zu spät an.
    val begin = if (calendarShift) real - java.util.TimeZone.getDefault().getOffset(real) else real
    val intent = Intent(Intent.ACTION_INSERT, CalendarContract.Events.CONTENT_URI)
      .putExtra(CalendarContract.Events.TITLE, title)
      .putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, begin)
      .putExtra(CalendarContract.EXTRA_EVENT_END_TIME, begin + durationMin * 60_000L)
      // Zeitzone ausdrücklich mitgeben: sonst rechnen manche Kalender-Apps mit einer anderen.
      .putExtra(CalendarContract.Events.EVENT_TIMEZONE, java.util.TimeZone.getDefault().id)
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    android.util.Log.i(
      "MurmelTermin",
      "Beginn=$begin (${java.text.SimpleDateFormat("yyyy-MM-dd HH:mm z").format(java.util.Date(begin))}) " +
        "Zone=${java.util.TimeZone.getDefault().id} Angefragt=$hour:$minute"
    )
    // Genannte App, sonst die gewählte; ohne beides entscheidet Android.
    val target = pkg.ifEmpty { calendarPackage }
    if (target.isNotEmpty()) intent.setPackage(target)
    return try {
      context.startActivity(intent)
      eventAt = System.currentTimeMillis()
      ok()
    } catch (e: ActivityNotFoundException) {
      fail("Keine Kalender-App für Termine gefunden")
    }
  }


  // ---- Suche im Kalender ----

  private class Hit(val begin: Long, val title: String, val place: String, val allDay: Boolean)

  fun hasCalendarPermission(context: Context) = granted(context, Manifest.permission.READ_CALENDAR)

  /** Termine von 30 Tagen zurück bis 365 Tage voraus, deren Titel, Ort oder Beschreibung `query` enthält. */
  private fun findEvents(context: Context, query: String): List<Hit> {
    val now = System.currentTimeMillis()
    val day = 24 * 60 * 60 * 1000L
    val uri = CalendarContract.Instances.CONTENT_URI.buildUpon()
      .also {
        android.content.ContentUris.appendId(it, now - 30 * day)
        android.content.ContentUris.appendId(it, now + 365 * day)
      }.build()
    val cols = arrayOf(
      CalendarContract.Instances.BEGIN, CalendarContract.Instances.TITLE,
      CalendarContract.Instances.EVENT_LOCATION, CalendarContract.Instances.DESCRIPTION,
      CalendarContract.Instances.ALL_DAY
    )
    val needle = fold(query)
    val hits = mutableListOf<Hit>()
    context.contentResolver.query(uri, cols, null, null, CalendarContract.Instances.BEGIN + " ASC")?.use { c ->
      while (c.moveToNext()) {
        val title = c.getString(1).orEmpty()
        val place = c.getString(2).orEmpty()
        val text = fold(title + " " + place + " " + c.getString(3).orEmpty())
        if (needle.isNotEmpty() && text.contains(needle)) {
          hits += Hit(c.getLong(0), title.ifBlank { "Ohne Titel" }, place, c.getInt(4) == 1)
        }
      }
    }
    // Kommende zuerst (nach Beginn), danach die vergangenen (jüngste zuerst).
    val upcoming = hits.filter { it.begin >= now - day / 2 }.sortedBy { it.begin }
    val past = hits.filter { it.begin < now - day / 2 }.sortedByDescending { it.begin }
    return (upcoming + past).take(50)
  }

  private fun whenText(hit: Hit): String {
    val locale = java.util.Locale.GERMAN
    val date = java.text.SimpleDateFormat("EEEE, d. MMMM", locale)
    val time = java.text.SimpleDateFormat("H:mm 'Uhr'", locale)
    if (hit.allDay) {
      date.timeZone = java.util.TimeZone.getTimeZone("UTC")
      return date.format(java.util.Date(hit.begin))
    }
    return date.format(java.util.Date(hit.begin)) + ", " + time.format(java.util.Date(hit.begin))
  }

  private val SEARCH_WORDS = listOf("suche", "suchen", "search", "lupe", "find")

  /** Tippt in der offenen Kalender-App auf die Such-Taste und gibt den Begriff ein. */
  private fun searchInApp(query: String): Boolean {
    val service = PasteAccessibilityService.instance ?: return false
    var button: AccessibilityNodeInfo? = null
    val end = System.currentTimeMillis() + 5000
    while (button == null && System.currentTimeMillis() < end) {
      button = findButton(service.rootInActiveWindow, SEARCH_WORDS, true)
      if (button == null) Thread.sleep(300)
    }
    if (button == null) {
      android.util.Log.i("MurmelKalender", "Such-Taste nicht gefunden (gesehen: ${seen(service)})")
      return false
    }
    if (!click(button)) return false
    Thread.sleep(900)
    if (PasteAccessibilityService.insert(query) != PasteAccessibilityService.INSERTED) {
      android.util.Log.i("MurmelKalender", "Suchfeld nicht beschreibbar")
      return false
    }
    Thread.sleep(300)
    PasteAccessibilityService.fieldAction("enter")
    return true
  }

  fun calendarSearch(context: Context, query: String, readAloud: Boolean, pkg: String, readCount: Int): JSObject {
    val result = calendarSearchRun(context, query, readAloud, pkg, readCount)
    android.util.Log.i("MurmelKalender", "Ergebnis ok=${result.optBoolean("ok")}: ${result.optString("message")}")
    return result
  }

  private fun calendarSearchRun(context: Context, query: String, readAloud: Boolean, pkg: String, readCount: Int): JSObject {
    val opened = if (pkg.isNotEmpty()) {
      val launch = context.packageManager.getLaunchIntentForPackage(pkg)
      if (launch == null) false else try {
        context.startActivity(launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); true
      } catch (e: ActivityNotFoundException) { false }
    } else calendarOpen(context).optBoolean("ok", false)
    if (!opened) return fail("Keine Kalender-App gefunden")
    val shown = searchInApp(query)
    val permitted = hasCalendarPermission(context)
    if (!permitted && (readAloud || !shown)) {
      return if (shown) fail("Kalender lesen ist nicht erlaubt (Murmel, Start)")
      else fail("Suche in der App nicht möglich, und Kalender lesen ist nicht erlaubt (Murmel, Start)")
    }
    if (!readAloud && shown) return ok("Kalender: $query")
    val hits = findEvents(context, query)
    if (hits.isEmpty()) return ok("Nichts gefunden")
    val lines = hits.map { it.title + ", " + whenText(it) + (if (it.place.isNotBlank()) ", " + it.place else "") }
    if (!readAloud) return ok(lines.joinToString("\n"))
    // 0 = alle gefundenen Treffer vorlesen.
    val take = if (readCount <= 0) lines.size else minOf(readCount, lines.size)
    val spoken = lines.take(take).toMutableList()
    if (lines.size > take) spoken += "und noch ${lines.size - take} weitere"
    return ok(spoken.joinToString(". "))
  }

  /** „Welche Termine habe ich morgen?“: die Termine dieses Tages als Sprechtext. */
  fun calendarDay(context: Context, kind: String, value: Int, month: Int, readCount: Int): JSObject {
    val result = calendarDayRun(context, kind, value, month, readCount)
    android.util.Log.i("MurmelKalender", "Tag ok=${result.optBoolean("ok")}: ${result.optString("message")}")
    return result
  }

  private fun calendarDayRun(context: Context, kind: String, value: Int, month: Int, readCount: Int): JSObject {
    if (!hasCalendarPermission(context)) return fail("Kalender lesen ist nicht erlaubt (Murmel, Start)")
    // Mit 23:59 gerechnet, damit der heutige Tag nicht als „schon vorbei“ gilt; dann auf Mitternacht zurück.
    val begin = startMillis(if (kind == "none") "today" else kind, value, month, 23, 59) - (23 * 60 + 59) * 60_000L
    val end = begin + 24 * 60 * 60 * 1000L
    val uri = CalendarContract.Instances.CONTENT_URI.buildUpon()
      .also {
        android.content.ContentUris.appendId(it, begin)
        android.content.ContentUris.appendId(it, end - 1)
      }.build()
    val cols = arrayOf(
      CalendarContract.Instances.BEGIN, CalendarContract.Instances.TITLE, CalendarContract.Instances.ALL_DAY
    )
    val items = mutableListOf<Triple<Long, String, Boolean>>()
    context.contentResolver.query(uri, cols, null, null, CalendarContract.Instances.BEGIN + " ASC")?.use { c ->
      while (c.moveToNext()) {
        items += Triple(c.getLong(0), c.getString(1).orEmpty().ifBlank { "Ohne Titel" }, c.getInt(2) == 1)
      }
    }
    val locale = java.util.Locale.GERMAN
    val heading = java.text.SimpleDateFormat("EEEE, d. MMMM", locale).format(java.util.Date(begin))
    if (items.isEmpty()) return ok("$heading: keine Termine")
    val time = java.text.SimpleDateFormat("H:mm 'Uhr'", locale)
    val parts = items.sortedBy { it.first }.map {
      if (it.third) "${it.second} ganztägig" else "${it.second} um ${time.format(java.util.Date(it.first))}"
    }
    val take = if (readCount <= 0) parts.size else minOf(readCount, parts.size)
    val spoken = parts.take(take).toMutableList()
    if (parts.size > take) spoken += "und noch ${parts.size - take} weitere"
    return ok("$heading: " + spoken.joinToString(", "))
  }

  // ---- Termin speichern oder verwerfen (über die Bedienungshilfe) ----

  @Volatile private var eventAt = 0L
  private const val EVENT_MS = 15 * 60_000L

  private fun eventOpen() = eventAt != 0L && System.currentTimeMillis() - eventAt < EVENT_MS

  private fun labelOf(node: AccessibilityNodeInfo): String =
    (node.text?.toString() ?: node.contentDescription?.toString() ?: "").lowercase()

  /** Knopf, dessen Beschriftung eines der Wörter enthält (kurze Beschriftungen zuerst). */
  private fun canClick(node: AccessibilityNodeInfo): Boolean {
    var current: AccessibilityNodeInfo? = node
    while (current != null) {
      if (current.isClickable) return true
      current = current.parent
    }
    return false
  }

  private fun findButton(
    root: AccessibilityNodeInfo?, words: List<String>, needClickable: Boolean = false
  ): AccessibilityNodeInfo? {
    var best: AccessibilityNodeInfo? = null
    var bestLen = Int.MAX_VALUE
    fun walk(node: AccessibilityNodeInfo?) {
      if (node == null) return
      val label = labelOf(node)
      if (label.isNotEmpty() && label.length <= 24 && words.any { label.contains(it) } &&
        label.length < bestLen && (!needClickable || canClick(node))
      ) {
        best = node
        bestLen = label.length
      }
      for (i in 0 until node.childCount) walk(node.getChild(i))
    }
    walk(root)
    return best
  }

  private val SAVE_WORDS = listOf(
    "speichern", "save", "fertig", "done", "bestätigen", "confirm", "übernehmen", "apply",
    "hinzufügen", "erstellen", "create", "haken", "häkchen", "checkmark", "sichern"
  )
  private val SAVE_EXACT = listOf("ok", "add", "check", "anlegen", "eintragen")
  private val SAVE_IDS = listOf("save", "done", "confirm", "accept", "apply", "check", "ok", "commit")
  private val NOT_SAVE = listOf(
    "schließen", "close", "abbrechen", "cancel", "zurück", "back", "navigate", "mehr", "more",
    "menü", "menu", "overflow", "optionen", "options", "löschen", "delete", "teilen", "share"
  )

  /** Alle antippbaren Knoten (auch über den Elternknoten) mit Lage auf dem Bildschirm. */
  private fun clickables(root: AccessibilityNodeInfo?): List<Pair<AccessibilityNodeInfo, android.graphics.Rect>> {
    val out = mutableListOf<Pair<AccessibilityNodeInfo, android.graphics.Rect>>()
    fun walk(node: AccessibilityNodeInfo?) {
      if (node == null) return
      if (node.isClickable && node.isVisibleToUser) {
        val rect = android.graphics.Rect()
        node.getBoundsInScreen(rect)
        if (!rect.isEmpty) out += Pair(node, rect)
      }
      for (i in 0 until node.childCount) walk(node.getChild(i))
    }
    walk(root)
    return out
  }

  private fun describe(node: AccessibilityNodeInfo): String {
    val text = node.text?.toString() ?: node.contentDescription?.toString() ?: ""
    val id = node.viewIdResourceName?.substringAfterLast('/') ?: ""
    return (text + " " + id).trim().lowercase()
  }

  /** Der Knopf zum Speichern: nach Beschriftung, nach Kennung, sonst der ganz rechts oben. */
  private fun findSaveButton(service: AccessibilityService): AccessibilityNodeInfo? {
    val root = service.rootInActiveWindow ?: return null
    findButton(root, SAVE_WORDS, true)?.let { return it }
    val items = clickables(root)
    items.firstOrNull { (node, _) ->
      val label = labelOf(node)
      label in SAVE_EXACT
    }?.let { return it.first }
    items.firstOrNull { (node, _) ->
      val id = node.viewIdResourceName?.substringAfterLast('/')?.lowercase() ?: ""
      id.isNotEmpty() && SAVE_IDS.any { id.contains(it) } && NOT_SAVE.none { id.contains(it) }
    }?.let { return it.first }
    // Rückfall: ein Symbol ohne Beschriftung ganz rechts in der oberen Leiste (der Haken).
    val height = service.resources.displayMetrics.heightPixels
    val width = service.resources.displayMetrics.widthPixels
    return items
      .filter { (node, rect) ->
        rect.bottom < height * 0.2 && rect.centerX() > width / 2 &&
          NOT_SAVE.none { describe(node).contains(it) }
      }
      .maxByOrNull { it.second.right }
      ?.first
  }

  private fun seen(service: AccessibilityService): String {
    val height = service.resources.displayMetrics.heightPixels
    return clickables(service.rootInActiveWindow)
      .filter { it.second.top < height * 0.2 || it.second.bottom > height * 0.8 }
      .map { describe(it.first).ifEmpty { "(Symbol)" } }
      .distinct().take(8).joinToString(", ").ifEmpty { "nichts" }
  }

  private fun click(node: AccessibilityNodeInfo): Boolean {
    var current: AccessibilityNodeInfo? = node
    while (current != null) {
      if (current.isClickable && current.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return true
      current = current.parent
    }
    return false
  }

  private fun waitForButton(service: AccessibilityService, words: List<String>, ms: Long): AccessibilityNodeInfo? {
    val end = System.currentTimeMillis() + ms
    while (System.currentTimeMillis() < end) {
      findButton(service.rootInActiveWindow, words)?.let { return it }
      Thread.sleep(250)
    }
    return null
  }

  /** Ist ein Termin zum Speichern oder Verwerfen offen, oder wartet ein Anruf auf die Nummer? */
  fun awaiting(): Boolean = eventOpen() || awaitingChoice()

  fun finishEvent(save: Boolean): JSObject {
    val service = PasteAccessibilityService.instance ?: return fail("Die Bedienungshilfe ist aus")
    if (!eventOpen()) return fail("Es ist kein Termin geöffnet")
    if (save) {
      var button: AccessibilityNodeInfo? = null
      val end = System.currentTimeMillis() + 3000
      while (button == null && System.currentTimeMillis() < end) {
        button = findSaveButton(service)
        if (button == null) Thread.sleep(250)
      }
      if (button == null) return fail("Knopf „Speichern“ nicht gefunden (gesehen: ${seen(service)})")
      if (!click(button)) return fail("Speichern lässt sich nicht antippen")
      eventAt = 0L
      return ok()
    }
    val startPackage = service.rootInActiveWindow?.packageName?.toString().orEmpty()
    val discard = listOf("verwerfen", "discard", "nicht speichern", "don't save", "don’t save")
    repeat(4) {
      val found = findButton(service.rootInActiveWindow, discard)
      if (found != null) {
        click(found)
        eventAt = 0L
        return ok()
      }
      service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
      Thread.sleep(900)
      val now = service.rootInActiveWindow?.packageName?.toString().orEmpty()
      if (now != startPackage) {
        eventAt = 0L
        return ok()
      }
    }
    return fail("Termin lässt sich nicht verwerfen")
  }

  // ---- Anruf ----

  private class Option(val name: String, val number: String, val label: String)

  @Volatile private var pending: List<Option> = emptyList()
  @Volatile private var pendingAt = 0L
  private const val PENDING_MS = 45_000L

  @Volatile private var listenAfter = false

  /** Soll Murmel nach der nächsten Rückmeldung selbst zuhören? Setzt den Merker zurück. */
  fun takeListen(): Boolean {
    val value = listenAfter
    listenAfter = false
    return value
  }

  /** Wartet gerade eine Rückfrage („Nummer 1 oder 2?“) auf Antwort? */
  fun awaitingChoice(): Boolean =
    pending.isNotEmpty() && System.currentTimeMillis() - pendingAt < PENDING_MS

  private fun fold(text: String): String =
    text.lowercase()
      .replace("ä", "ae").replace("ö", "oe").replace("ü", "ue").replace("ß", "ss")
      .replace(Regex("[^a-z0-9]+"), " ").trim()

  private fun similarity(a: String, b: String): Double {
    if (a.isEmpty() || b.isEmpty()) return 0.0
    val prev = IntArray(b.length + 1) { it }
    for (i in 1..a.length) {
      var diag = prev[0]
      prev[0] = i
      for (j in 1..b.length) {
        val keep = prev[j]
        prev[j] = minOf(prev[j] + 1, prev[j - 1] + 1, diag + if (a[i - 1] == b[j - 1]) 0 else 1)
        diag = keep
      }
    }
    return 1.0 - prev[b.length].toDouble() / maxOf(a.length, b.length)
  }

  private fun typeLabel(context: Context, type: Int, custom: String?): String =
    ContactsContract.CommonDataKinds.Phone.getTypeLabel(context.resources, type, custom).toString()

  private fun allNumbers(context: Context): List<Option> {
    val out = mutableListOf<Option>()
    val cols = arrayOf(
      ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME,
      ContactsContract.CommonDataKinds.Phone.NUMBER,
      ContactsContract.CommonDataKinds.Phone.TYPE,
      ContactsContract.CommonDataKinds.Phone.LABEL,
    )
    context.contentResolver.query(
      ContactsContract.CommonDataKinds.Phone.CONTENT_URI, cols, null, null, null
    )?.use { cursor ->
      while (cursor.moveToNext()) {
        val number = cursor.getString(1)?.trim().orEmpty()
        if (number.isEmpty()) continue
        out += Option(
          cursor.getString(0).orEmpty(), number, typeLabel(context, cursor.getInt(2), cursor.getString(3))
        )
      }
    }
    return out
  }

  /** Grobe Lautschrift: „Meier“, „Mayer“ und „Maier“ ergeben dasselbe. */
  private fun phonetic(text: String): String {
    var s = fold(text).replace(" ", "")
    for ((from, to) in listOf(
      "ph" to "f", "ch" to "x", "ck" to "k", "tz" to "z", "dt" to "t", "th" to "t", "ss" to "s",
      "ei" to "ai", "ey" to "ai", "ay" to "ai", "ai" to "ai", "eu" to "oi", "ae" to "e", "oe" to "o",
      "ue" to "u", "ie" to "i", "y" to "i", "v" to "f", "w" to "f", "c" to "k", "q" to "k", "h" to ""
    )) s = s.replace(from, to)
    return s.replace(Regex("(.)\\1+"), "$1")
  }

  /** Wie gut passt ein gesprochenes Wort zu einem Namensteil? 0 = gar nicht. */
  private fun wordScore(spoken: String, part: String): Int {
    if (spoken == part) return 4
    if (spoken.length >= 3 && part.startsWith(spoken)) return 3
    val a = phonetic(spoken)
    val b = phonetic(part)
    if (a.isNotEmpty() && a == b) return 2
    if (spoken.length >= 4 && (similarity(spoken, part) >= 0.8 || similarity(a, b) >= 0.85)) return 1
    return 0
  }

  /**
   * Die besten Kontakte zum gesprochenen Namen. Vor- oder Nachname allein genügt; jedes
   * gesprochene Wort muss zu einem Namensteil passen (genau, Anfang, gleich klingend, ähnlich).
   * Zurück kommen nur die Treffer mit der besten Wertung.
   */
  private fun matching(spoken: String, all: List<Option>): List<Option> {
    val words = fold(spoken).split(" ").filter { it.isNotEmpty() }
    if (words.isEmpty()) return emptyList()
    val scored = all.mapNotNull { option ->
      val parts = fold(option.name).split(" ").filter { it.isNotEmpty() }
      var total = 0
      for (w in words) {
        val best = parts.maxOfOrNull { wordScore(w, it) } ?: 0
        if (best == 0) return@mapNotNull null
        total += best
      }
      Pair(option, total)
    }
    val top = scored.maxOfOrNull { it.second } ?: return emptyList()
    return scored.filter { it.second == top }.map { it.first }
  }

  private fun granted(context: Context, permission: String) =
    ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED

  fun call(context: Context, spoken: String): JSObject {
    pending = emptyList()
    listenAfter = false
    if (!granted(context, Manifest.permission.READ_CONTACTS)) {
      return fail("Berechtigung „Kontakte“ fehlt (Murmel, Start)")
    }
    if (!granted(context, Manifest.permission.CALL_PHONE)) {
      return fail("Berechtigung „Telefon“ fehlt (Murmel, Start)")
    }
    val found = matching(spoken, allNumbers(context))
      .distinctBy { fold(it.name) + "|" + it.number.filter { c -> c.isDigit() || c == '+' } }
    if (found.isEmpty()) return fail("Kontakt „$spoken“ nicht gefunden")
    if (found.size == 1) return dial(context, found[0])
    if (found.map { fold(it.name) }.distinct().size > 6) {
      return fail("Zu viele Treffer für „$spoken“, bitte den ganzen Namen sagen")
    }
    pending = found
    pendingAt = System.currentTimeMillis()
    listenAfter = true
    val sameContact = found.all { fold(it.name) == fold(found[0].name) }
    val list = found.mapIndexed { i, o ->
      if (sameContact) "${i + 1} ${o.label}" else "${i + 1} ${o.name} ${o.label}"
    }.joinToString(", ")
    val head = if (sameContact) "${found[0].name} hat ${found.size} Nummern" else "Es gibt ${found.size} Treffer"
    return ok("$head: $list. Sage Nummer 1 bis ${found.size}.")
  }

  fun choose(context: Context, n: Int): JSObject {
    if (!awaitingChoice()) return fail("Es wartet kein Anruf auf eine Auswahl")
    val options = pending
    if (n < 1 || n > options.size) return fail("Nummer $n gibt es nicht, nur 1 bis ${options.size}")
    pending = emptyList()
    return dial(context, options[n - 1])
  }

  private fun dial(context: Context, option: Option): JSObject {
    val intent = Intent(Intent.ACTION_CALL, Uri.fromParts("tel", option.number, null))
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    return try {
      if (phonePackage.isNotEmpty()) {
        try {
          context.startActivity(Intent(intent).setPackage(phonePackage))
          return ok("Rufe ${option.name} an")
        } catch (e: ActivityNotFoundException) {
          // Die gewählte App nimmt keine Anrufe an: normal weiter.
        }
      }
      context.startActivity(intent)
      ok("Rufe ${option.name} an")
    } catch (e: SecurityException) {
      fail("Anruf nicht erlaubt (Berechtigung „Telefon“)")
    } catch (e: ActivityNotFoundException) {
      fail("Keine Telefon-App gefunden")
    }
  }
}
