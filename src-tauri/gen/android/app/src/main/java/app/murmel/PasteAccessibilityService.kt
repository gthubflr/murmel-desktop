package app.murmel

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
import app.tauri.plugin.JSObject
import android.accessibilityservice.InputMethod
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo

/**
 * Fügt diktierten Text in das Eingabefeld ein, das gerade den Fokus hat.
 * Der Dienst liest keine Inhalte aus, er sucht nur das fokussierte Eingabefeld.
 */
class PasteAccessibilityService : AccessibilityService() {

  companion object {
    @Volatile
    var instance: PasteAccessibilityService? = null

    /** Menschenlesbarer Grund des letzten Einfügeversuchs (für Anzeige und Fehlersuche). */
    @Volatile
    var lastDetail: String = ""

    /** Ergebnis von [insert]. */
    const val INSERTED = "inserted"
    const val CLIPBOARD = "clipboard"
    const val PASSWORD = "password"
    const val NO_SERVICE = "no_service"

    /** `method = "ime"` überspringt "Text setzen" und erzwingt die Eingabemethode (nur zum Testen). */
    fun insert(text: String, method: String? = null): String {
      val service = instance
      if (service == null) {
        lastDetail = "Bedienungshilfe nicht verbunden"
        return NO_SERVICE
      }
      return service.insertInto(text, method)
    }

    /**
     * Steht die Bedienungshilfe in den Android-Einstellungen auf „an“? Das sagt nichts darüber, ob
     * Android sie auch verbunden hat: nach dem Beenden des Murmel-Prozesses (Speicher, Akku-Sparen)
     * bleibt der Schalter an, der Dienst ist aber getrennt, bis man ihn aus- und einschaltet.
     */
    fun enabledInSettings(context: Context): Boolean {
      val enabled = android.provider.Settings.Secure.getString(
        context.contentResolver, android.provider.Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES
      ) ?: return false
      val me = "${context.packageName}/${PasteAccessibilityService::class.java.name}"
      return enabled.split(':').any { it.equals(me, ignoreCase = true) }
    }

    private fun fail(message: String) = JSObject().put("ok", false).put("message", message)

    private fun ok() = JSObject().put("ok", true)

    /** Text und Auswahl des Eingabefelds mit Fokus (für die Textbefehle; Passwortfelder nie). */
    fun fieldState(): JSObject {
      val service = instance ?: return fail("Die Bedienungshilfe ist aus")
      return service.readField()
    }

    /** Setzt Text und Auswahl des Eingabefelds mit Fokus. */
    fun setField(text: String, start: Int, end: Int): JSObject {
      val service = instance ?: return fail("Die Bedienungshilfe ist aus")
      return service.writeField(text, start, end)
    }

    /** Kopieren, Ausschneiden, Einfügen oder Enter im Eingabefeld mit Fokus. */
    fun fieldAction(action: String): JSObject {
      val service = instance ?: return fail("Die Bedienungshilfe ist aus")
      return service.runFieldAction(action)
    }

    /** Wischt über den Bildschirm: scrollt die App im Vordergrund. */
    fun scroll(down: Boolean, amount: String): JSObject {
      val service = instance ?: return fail("Die Bedienungshilfe ist aus")
      return service.swipe(down, amount)
    }

    /** Reine Logik: neuen Feldtext und Cursorposition berechnen. */
    fun spliced(current: String, selStart: Int, selEnd: Int, insert: String): Pair<String, Int> {
      val a = if (selStart >= 0) selStart.coerceAtMost(current.length) else current.length
      val b = if (selEnd >= 0) selEnd.coerceAtMost(current.length) else a
      val from = minOf(a, b)
      val to = maxOf(a, b)
      return Pair(current.substring(0, from) + insert + current.substring(to), from + insert.length)
    }
  }

  override fun onServiceConnected() {
    super.onServiceConnected()
    instance = this
  }

  override fun onUnbind(intent: android.content.Intent?): Boolean {
    instance = null
    return super.onUnbind(intent)
  }

  override fun onAccessibilityEvent(event: AccessibilityEvent?) {}

  override fun onInterrupt() {}

  /** Sucht in einem Fenster-Baum das Eingabefeld mit Fokus. */
  private fun inputFocusIn(root: AccessibilityNodeInfo): AccessibilityNodeInfo? {
    root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.let { return it }
    return editableFocused(root, 0)
  }

  private fun editableFocused(node: AccessibilityNodeInfo, depth: Int): AccessibilityNodeInfo? {
    if (depth > 40) return null
    if (node.isEditable && node.isFocused) return node
    for (i in 0 until node.childCount) {
      val child = node.getChild(i) ?: continue
      editableFocused(child, depth + 1)?.let { return it }
    }
    return null
  }

  /** Aktives Fenster zuerst, danach alle App-Fenster (z. B. Browser mit eigenem Fenster). */
  private fun findField(): AccessibilityNodeInfo? {
    rootInActiveWindow?.let { inputFocusIn(it)?.let { f -> return f } }
    for (window in windows) {
      if (window.type != AccessibilityWindowInfo.TYPE_APPLICATION) continue
      val root = window.root ?: continue
      inputFocusIn(root)?.let { return it }
    }
    return null
  }

  private fun insertInto(text: String, method: String?): String {
    val field = findField()
    if (field == null) {
      lastDetail = "Kein Eingabefeld mit Fokus gefunden"
      return toClipboard(text)
    }
    if (field.isPassword) {
      lastDetail = "Passwortfeld: nichts eingefügt"
      return PASSWORD
    }

    // Den Knoten frisch holen: Cursor und Auswahl kommen sonst aus dem Zwischenspeicher von Android
    // und können veraltet sein (z. B. 0..0). Dann stünde der Text vorn und der Cursor direkt dahinter.
    field.refresh()
    // Platzhaltertext ("Suchen …") zählt nicht als Inhalt.
    val current = if (field.isShowingHintText) "" else field.text?.toString() ?: ""
    android.util.Log.i("MurmelField", "Einfügen: ${current.length} Zeichen, Auswahl ${field.textSelectionStart}..${field.textSelectionEnd}")
    val (newText, cursor) = spliced(current, field.textSelectionStart, field.textSelectionEnd, text)

    val set = Bundle().apply {
      putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, newText)
    }
    if (method != "ime" && field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, set)) {
      val placed = placeCursor(field, cursor)
      lastDetail = if (placed) "Eingefügt" else "Eingefügt (Cursor ließ sich nicht setzen)"
      return INSERTED
    }

    // Zweiter Versuch: als Eingabemethode "tippen" (ab Android 13). Funktioniert auch,
    // wenn das Feld weder Text setzen noch Einfügen von außen erlaubt.
    if (typeViaInputMethod(field, text)) {
      lastDetail = "Eingefügt (über Eingabemethode)"
      return INSERTED
    }

    // Dritter Versuch: Zwischenablage und Einfügen auslösen.
    copy(text)
    if (field.performAction(AccessibilityNodeInfo.ACTION_PASTE)) {
      lastDetail = "Eingefügt (über Einfügen)"
      return INSERTED
    }
    lastDetail = "Die App erlaubt kein Einfügen von außen (${describe(field)})"
    return CLIPBOARD
  }

  /** Setzt den Cursor (Anfang = Ende) und prüft nach. */
  private fun placeCursor(field: AccessibilityNodeInfo, cursor: Int): Boolean =
    placeSelection(field, cursor, cursor)

  /**
   * Setzt die Auswahl und prüft nach. Manche Apps (Browser-Felder, Chat-Apps) übernehmen eine
   * Änderung erst etwas später und springen dabei an den Anfang oder Ende. Darum wird die Auswahl
   * nach kurzer Pause geprüft und bei Bedarf noch einmal gesetzt.
   */
  private fun placeSelection(field: AccessibilityNodeInfo, start: Int, end: Int): Boolean {
    val sel = Bundle().apply {
      putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, start)
      putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, end)
    }
    for (attempt in 0 until 4) {
      val done = field.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, sel)
      Thread.sleep(if (attempt == 0) 60L else 130L)
      field.refresh()
      android.util.Log.i("MurmelField", "Auswahl setzen $start..$end: Aktion=$done, jetzt ${field.textSelectionStart}..${field.textSelectionEnd} (Versuch $attempt)")
      if (field.textSelectionStart == start && field.textSelectionEnd == end) return true
    }
    // Letzter Versuch über die Eingabemethode (Android 13).
    val connection = inputMethod?.currentInputConnection
    if (connection != null) {
      connection.setSelection(start, end)
      Thread.sleep(80L)
      field.refresh()
      return field.textSelectionStart == start && field.textSelectionEnd == end
    }
    return false
  }

  /** `true`, wenn der Text per AccessibilityInputConnection eingegeben wurde. */
  private fun typeViaInputMethod(field: AccessibilityNodeInfo, text: String): Boolean {
    val connection = inputMethod?.currentInputConnection ?: return false
    val before = field.text?.toString()
    connection.commitText(text, 1, null)
    // Kurz warten und prüfen, ob der Text angekommen ist. Lässt sich der Feldtext nicht
    // lesen, gilt der Versuch als gelungen (sonst würde der Text doppelt eingefügt).
    Thread.sleep(200)
    field.refresh()
    val after = field.text?.toString() ?: return true
    return after != before || after.contains(text.trim())
  }

  /** Kurzbeschreibung des Felds für die Fehlersuche. */
  private fun describe(field: AccessibilityNodeInfo): String {
    val ids = field.actionList.map { it.id }
    fun has(id: Int) = if (ids.contains(id)) "ja" else "nein"
    return "${field.packageName}, ${field.className}, " +
      "Text setzen: ${has(AccessibilityNodeInfo.ACTION_SET_TEXT)}, " +
      "Einfügen: ${has(AccessibilityNodeInfo.ACTION_PASTE)}, " +
      "Eingabemethode: ${if (inputMethod?.currentInputConnection != null) "ja" else "nein"}"
  }

  private fun readField(): JSObject {
    val field = findField() ?: return fail("Kein Eingabefeld mit Fokus gefunden")
    if (field.isPassword) return fail("Passwortfeld: nichts geändert")
    // Den Knoten frisch holen: Cursor und Auswahl melden sich sonst aus dem Zwischenspeicher von Android
    // (veraltet, wenn gerade ein Befehl den Cursor bewegt hat).
    field.refresh()
    val text = if (field.isShowingHintText) "" else field.text?.toString() ?: ""
    android.util.Log.i("MurmelField", "Feld lesen: ${text.length} Zeichen, Auswahl ${field.textSelectionStart}..${field.textSelectionEnd}")
    return ok()
      .put("text", text)
      .put("start", field.textSelectionStart)
      .put("end", field.textSelectionEnd)
  }

  private fun writeField(text: String, start: Int, end: Int): JSObject {
    val field = findField() ?: return fail("Kein Eingabefeld mit Fokus gefunden")
    if (field.isPassword) return fail("Passwortfeld: nichts geändert")
    // Den Text nur schreiben, wenn er sich ändert: manche Felder setzen den Cursor zurück, sobald
    // ihnen derselbe Text noch einmal gegeben wird (reine Cursor-Bewegung, "alles markieren").
    val current = if (field.isShowingHintText) "" else field.text?.toString() ?: ""
    if (current != text) {
      val set = Bundle().apply {
        putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
      }
      if (!field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, set)) {
        return fail("Die App erlaubt keine Textänderung von außen")
      }
    }
    val placed = placeSelection(field, start, end)
    lastDetail = if (placed) "Geändert" else "Geändert (Cursor ließ sich nicht setzen)"
    return ok()
  }

  private fun runFieldAction(action: String): JSObject {
    val field = findField() ?: return fail("Kein Eingabefeld mit Fokus gefunden")
    if (field.isPassword) return fail("Passwortfeld: nichts geändert")
    val done = when (action) {
      "copy" -> field.performAction(AccessibilityNodeInfo.ACTION_COPY)
      "cut" -> field.performAction(AccessibilityNodeInfo.ACTION_CUT)
      "paste" -> field.performAction(AccessibilityNodeInfo.ACTION_PASTE)
      "enter" -> pressEnter(field)
      else -> return fail("Unbekannte Aktion")
    }
    return if (done) ok() else fail("Die App erlaubt das nicht")
  }

  /** Enter im Feld: als Eingabemethode (Android 13), sonst die Enter-Aktion des Felds (Android 11). */
  private fun pressEnter(field: AccessibilityNodeInfo): Boolean {
    val connection = inputMethod?.currentInputConnection
    if (connection != null) {
      val down = android.view.KeyEvent(android.view.KeyEvent.ACTION_DOWN, android.view.KeyEvent.KEYCODE_ENTER)
      val up = android.view.KeyEvent(android.view.KeyEvent.ACTION_UP, android.view.KeyEvent.KEYCODE_ENTER)
      connection.sendKeyEvent(down)
      connection.sendKeyEvent(up)
      return true
    }
    if (android.os.Build.VERSION.SDK_INT >= 30) {
      return field.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
    }
    return false
  }

  private fun swipe(down: Boolean, amount: String): JSObject {
    val metrics = resources.displayMetrics
    val width = metrics.widthPixels.toFloat()
    val height = metrics.heightPixels.toFloat()
    // Nach unten scrollen heißt: der Finger wischt nach oben.
    val (from, to, strokes) = when (amount) {
      "small" -> Triple(0.60f, 0.40f, 1)
      "large" -> Triple(0.85f, 0.15f, 1)
      "edge" -> Triple(0.85f, 0.15f, 8)
      else -> Triple(0.70f, 0.30f, 1)
    }
    val gesture = GestureDescription.Builder()
    for (i in 0 until strokes) {
      val path = Path().apply {
        moveTo(width / 2, height * (if (down) from else to))
        lineTo(width / 2, height * (if (down) to else from))
      }
      gesture.addStroke(GestureDescription.StrokeDescription(path, i * 220L, 180L))
    }
    val sent = dispatchGesture(gesture.build(), null, null)
    return if (sent) ok() else fail("Android hat die Wischgeste nicht angenommen")
  }

  /** Meldet die Bedienungshilfe als Eingabemethode für das fokussierte Feld an. */
  override fun onCreateInputMethod(): InputMethod {
    return object : InputMethod(this) {}
  }

  private fun copy(text: String) {
    val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    cm.setPrimaryClip(ClipData.newPlainText("Murmel", text))
  }

  private fun toClipboard(text: String): String {
    copy(text)
    return CLIPBOARD
  }
}
