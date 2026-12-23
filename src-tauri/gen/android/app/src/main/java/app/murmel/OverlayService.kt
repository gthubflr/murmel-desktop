package app.murmel

import android.animation.ValueAnimator
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.widget.TextView
import android.graphics.PixelFormat
import android.graphics.RectF
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Process
import android.provider.Settings
import android.system.OsConstants
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.animation.LinearInterpolator

/**
 * Vordergrunddienst (Typ Mikrofon) mit dem schwebenden Knopf. Tippen schaltet die
 * Aufnahme um (SIGUSR2 an den eigenen Prozess, das nimmt Handys Rust-Kern an),
 * ziehen verschiebt den Knopf. Die Farbe zeigt den Zustand.
 */
class OverlayService : Service() {

  companion object {
    private const val CHANNEL = "murmel_listening"
    private const val NOTIFICATION_ID = 1

    @Volatile
    var instance: OverlayService? = null

    fun setState(state: String) {
      instance?.let { svc -> svc.main.post { svc.button?.state = state } }
    }

    fun isRunning(): Boolean = instance != null

    /**
     * Läuft Murmels Rust-Kern in diesem Prozess? Nach einem beendeten Prozess startet Android nur
     * diesen Dienst neu (START_STICKY), ohne die App. Ein Signal an den Prozess würde dann nicht
     * abgefangen und beendet ihn (Knopf verschwindet, nichts wird aufgenommen). Wird in
     * [MurmelPlugin.load] gesetzt.
     */
    @Volatile
    var coreReady: Boolean = false

    /** Gilt ein langer Druck als Befehl? (Einstellung, von Rust gesetzt.) */
    @Volatile
    var commandsLongPress: Boolean = false

    /** Die laufende Aufnahme wurde per langem Druck gestartet: das Ergebnis ist ein Befehl. */
    @Volatile
    private var commandPending: Boolean = false

    /** Liest den Befehls-Merker und setzt ihn zurück. */
    fun takeCommandFlag(): Boolean {
      val value = commandPending
      commandPending = false
      return value
    }

    /**
     * Startet nach kurzer Pause selbst eine Aufnahme im Befehlsmodus (nach einer Rückfrage wie
     * „Nummer 1 oder 2?“), als hätte man lange auf den Knopf gedrückt.
     */
    fun listenSoon(delayMs: Long) {
      instance?.let { svc ->
        svc.main.postDelayed({
          val view = svc.button
          if (view != null && view.state == "idle") {
            commandPending = true
            view.commandMode = true
            Process.sendSignal(Process.myPid(), OsConstants.SIGUSR2)
          }
        }, delayMs)
      }
    }

    /** Nimmt die Blase weg (Abbruch eines Countdowns). */
    fun hideBubble() {
      instance?.clearBubble()
    }

    /** Zeigt eine kurze Blase neben dem Knopf. `kind`: ok, repeat, fail, danger (rot, bleibt stehen). */
    fun showBubble(text: String, kind: String) {
      instance?.let { svc -> svc.main.post { svc.addBubble(text, kind) } }
    }
  }

  private var bubble: TextView? = null
  private val removeBubbleTask = Runnable { removeBubbleNow() }

  private fun addBubble(text: String, kind: String) {
    val wm = windowManager ?: return
    val anchor = params ?: return
    removeBubbleNow()
    val density = resources.displayMetrics.density
    val view = TextView(this).apply {
      this.text = text
      setTextColor(Color.WHITE)
      textSize = 15f
      maxWidth = (230 * density).toInt()
      setPadding((14 * density).toInt(), (9 * density).toInt(), (14 * density).toInt(), (9 * density).toInt())
      background = GradientDrawable().apply {
        cornerRadius = 20 * density
        setColor(
          when (kind) {
            "ok" -> 0xFF1F8A5B.toInt()
            "repeat" -> 0xFFC98A1B.toInt()
            "danger" -> 0xFFD10F1F.toInt()
            else -> 0xFFC0394B.toInt()
          }
        )
      }
    }
    view.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
    val screenWidth = resources.displayMetrics.widthPixels
    val gap = (8 * density).toInt()
    // Rechts vom Knopf, wenn er links steht, sonst links davon.
    val x = if (anchor.x + anchor.width / 2 < screenWidth / 2) {
      anchor.x + anchor.width + gap
    } else {
      anchor.x - view.measuredWidth - gap
    }
    val lp = WindowManager.LayoutParams(
      WindowManager.LayoutParams.WRAP_CONTENT,
      WindowManager.LayoutParams.WRAP_CONTENT,
      WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
      WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
        WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
        WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
      PixelFormat.TRANSLUCENT
    ).apply {
      gravity = Gravity.TOP or Gravity.START
      this.x = x.coerceIn(0, maxOf(0, screenWidth - view.measuredWidth))
      y = anchor.y + (anchor.height - view.measuredHeight) / 2
    }
    wm.addView(view, lp)
    bubble = view
    main.removeCallbacks(removeBubbleTask)
    // Die rote Countdown-Blase bleibt stehen; der Countdown erneuert sie jede Sekunde.
    if (kind != "danger") main.postDelayed(removeBubbleTask, 2800)
  }

  /** Nimmt die Countdown-Blase weg (Abbruch). */
  fun clearBubble() = main.post { removeBubbleNow() }

  private fun removeBubbleNow() {
    bubble?.let { runCatching { windowManager?.removeView(it) } }
    bubble = null
  }

  private val main = Handler(Looper.getMainLooper())
  private var windowManager: WindowManager? = null
  private var button: MicButton? = null
  private var params: WindowManager.LayoutParams? = null

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    instance = this
    MediaMute.restoreLeftover(this)
    startAsForeground()
    main.post { addButton() }
    // Android bindet die Bedienungshilfe nach einem beendeten Prozess manchmal nicht neu: der Schalter
    // steht dann auf „an“, der Dienst ist aber getrennt. Das dem Nutzer sagen, statt still zu scheitern.
    main.postDelayed({ warnIfAccessibilityDisconnected() }, 4000)
  }

  /** Schickt das Umschalt-Signal, sofern der Kern läuft; sonst die App starten, statt den Prozess zu beenden. */
  private fun toggleOrStartCore() {
    if (coreReady) {
      Process.sendSignal(Process.myPid(), OsConstants.SIGUSR2)
      return
    }
    button?.let { it.commandMode = false }
    commandPending = false
    addBubble("Murmel startet. Gleich nochmal tippen.", "repeat")
    startActivity(
      Intent(this, MainActivity::class.java)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        .putExtra(MainActivity.EXTRA_BACKGROUND, true)
    )
  }

  private fun warnIfAccessibilityDisconnected() {
    if (PasteAccessibilityService.instance == null && PasteAccessibilityService.enabledInSettings(this)) {
      addBubble("Bedienungshilfe getrennt: in Android aus- und wieder einschalten", "fail")
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_STICKY

  override fun onDestroy() {
    removeBubbleNow()
    removeButton()
    instance = null
    super.onDestroy()
  }

  private fun startAsForeground() {
    val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    nm.createNotificationChannel(
      NotificationChannel(CHANNEL, "Murmel hört zu", NotificationManager.IMPORTANCE_LOW)
    )
    val open = PendingIntent.getActivity(
      this, 0, Intent(this, MainActivity::class.java),
      PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
    val notification = Notification.Builder(this, CHANNEL)
      .setSmallIcon(android.R.drawable.ic_btn_speak_now)
      .setContentTitle("Murmel ist bereit")
      .setContentText("Knopf antippen, sprechen, nochmal antippen.")
      .setContentIntent(open)
      .setOngoing(true)
      .build()
    startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
  }

  private fun addButton() {
    if (!Settings.canDrawOverlays(this)) {
      stopSelf()
      return
    }
    val wm = getSystemService(Context.WINDOW_SERVICE) as WindowManager
    val density = resources.displayMetrics.density
    val size = (60 * density).toInt()
    val prefs = getSharedPreferences("murmel", Context.MODE_PRIVATE)
    val lp = WindowManager.LayoutParams(
      size, size,
      WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
      WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
        WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
      PixelFormat.TRANSLUCENT
    ).apply {
      gravity = Gravity.TOP or Gravity.START
      x = prefs.getInt("x", (16 * density).toInt())
      y = prefs.getInt("y", (320 * density).toInt())
    }
    val view = MicButton(this)
    view.onTap = {
      // Ein normaler Tipp, der eine Aufnahme startet, ist nie ein Befehl.
      if (view.state == "idle") {
        commandPending = false
        view.commandMode = false
      }
      toggleOrStartCore()
    }
    view.onLongPress = {
      if (commandsLongPress && view.state == "idle") {
        // Langer Druck: die nächste Aufnahme ist ein Befehl, der Knopf wird blau.
        commandPending = true
        view.commandMode = true
        toggleOrStartCore()
      } else {
        // Befehle aus (oder es läuft schon etwas): wie ein Tipp behandeln.
        view.onTap()
      }
    }
    view.onDrag = { dx, dy ->
      lp.x += dx
      lp.y += dy
      wm.updateViewLayout(view, lp)
    }
    view.onDragEnd = { prefs.edit().putInt("x", lp.x).putInt("y", lp.y).apply() }
    wm.addView(view, lp)
    windowManager = wm
    params = lp
    button = view
  }

  private fun removeButton() {
    button?.let { windowManager?.removeView(it) }
    button = null
  }
}

/** Runder Knopf: lila bereit, rot pulsierend beim Aufnehmen, bernstein beim Erkennen. */
class MicButton(context: Context) : View(context) {
  var onTap: () -> Unit = {}
  var onLongPress: () -> Unit = {}
  var onDrag: (Int, Int) -> Unit = { _, _ -> }
  var onDragEnd: () -> Unit = {}

  /** Befehlsmodus (langer Druck): der Knopf ist blau statt lila/rot. */
  var commandMode: Boolean = false
    set(value) {
      field = value
      invalidate()
    }

  var state: String = "idle"
    set(value) {
      val finished = value == "idle" && (field == "recording" || field == "transcribing")
      field = value
      // Ein abgeschlossener Durchlauf beendet den Befehlsmodus.
      if (finished) commandMode = false
      if (value == "recording" || value == "transcribing") animator.start() else animator.cancel()
      invalidate()
    }

  private val uiHandler = Handler(Looper.getMainLooper())
  private var longPressFired = false
  private val longPressTask = Runnable {
    longPressFired = true
    onLongPress()
  }

  private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
  private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = 0xFFEDE7F6.toInt()
    style = Paint.Style.STROKE
    strokeCap = Paint.Cap.ROUND
  }
  private val solid = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFEDE7F6.toInt() }
  private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    style = Paint.Style.STROKE
    color = 0xFFEDE7F6.toInt()
    strokeCap = Paint.Cap.ROUND
  }
  private var phase = 0f
  private val animator = ValueAnimator.ofFloat(0f, 1f).apply {
    duration = 1000
    repeatCount = ValueAnimator.INFINITE
    interpolator = LinearInterpolator()
    addUpdateListener {
      phase = it.animatedValue as Float
      invalidate()
    }
  }

  private companion object {
    const val LONG_PRESS_MS = 600L
  }

  private val slop = ViewConfiguration.get(context).scaledTouchSlop
  private var downX = 0f
  private var downY = 0f
  private var lastX = 0f
  private var lastY = 0f
  private var dragging = false

  override fun onTouchEvent(e: MotionEvent): Boolean {
    when (e.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        // Sobald der Knopf gedrückt wird, schweigt Murmel (sonst hörte es sich selbst zu).
        Feedback.stop()
        downX = e.rawX; downY = e.rawY; lastX = e.rawX; lastY = e.rawY; dragging = false
        longPressFired = false
        uiHandler.postDelayed(longPressTask, LONG_PRESS_MS)
      }
      MotionEvent.ACTION_MOVE -> {
        if (!dragging && (Math.abs(e.rawX - downX) > slop || Math.abs(e.rawY - downY) > slop)) {
          dragging = true
          uiHandler.removeCallbacks(longPressTask)
        }
        if (dragging) {
          onDrag((e.rawX - lastX).toInt(), (e.rawY - lastY).toInt())
          lastX = e.rawX; lastY = e.rawY
        }
      }
      MotionEvent.ACTION_CANCEL -> uiHandler.removeCallbacks(longPressTask)
      MotionEvent.ACTION_UP -> {
        uiHandler.removeCallbacks(longPressTask)
        if (dragging) onDragEnd() else if (!longPressFired) onTap()
      }
    }
    return true
  }

  override fun onDraw(canvas: Canvas) {
    val w = width.toFloat()
    val h = height.toFloat()
    val cx = w / 2
    val cy = h / 2
    val r = w / 2 - 3
    fill.color = when {
      state == "transcribing" -> 0xFFD99A2B.toInt()
      commandMode -> 0xFF2D7DD2.toInt() // blau: Befehlsmodus
      state == "recording" -> 0xFFE5484D.toInt()
      else -> 0xFF7C3AED.toInt()
    }
    canvas.drawCircle(cx, cy, r, fill)

    if (state == "recording") {
      ring.strokeWidth = w * 0.05f
      ring.alpha = ((1f - phase) * 200).toInt()
      canvas.drawCircle(cx, cy, r * (0.75f + 0.25f * phase), ring)
    }
    if (state == "transcribing") {
      ring.strokeWidth = w * 0.07f
      ring.alpha = 255
      canvas.drawArc(RectF(cx - r * 0.82f, cy - r * 0.82f, cx + r * 0.82f, cy + r * 0.82f),
        phase * 360f, 90f, false, ring)
    }

    // Mikrofon
    val mw = w * 0.17f
    canvas.drawRoundRect(RectF(cx - mw, cy - h * 0.24f, cx + mw, cy + h * 0.06f), mw, mw, solid)
    line.strokeWidth = w * 0.045f
    canvas.drawArc(RectF(cx - w * 0.25f, cy - h * 0.2f, cx + w * 0.25f, cy + h * 0.2f),
      0f, 180f, false, line)
    canvas.drawLine(cx, cy + h * 0.2f, cx, cy + h * 0.29f, line)
    canvas.drawLine(cx - w * 0.1f, cy + h * 0.29f, cx + w * 0.1f, cy + h * 0.29f, line)
  }
}
