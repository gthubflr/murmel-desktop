//! Meldungsblase unten mittig auf dem Bildschirm: ein kleines, durchsichtiges, nicht
//! anklickbares Fenster, das für ein paar Sekunden den Text zeigt.

use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "murmel_bubble";
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 64.0;
const VISIBLE_FOR: Duration = Duration::from_millis(2800);

/// Zählt die Anzeigen, damit nur die jüngste das Fenster wieder versteckt.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Legt das (versteckte) Blasenfenster an. Muss beim Start auf dem Hauptthread laufen.
pub fn create(app: &AppHandle) {
    let mut builder = WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::App("src/bubble/index.html".into()),
    )
    .title("Murmel Meldung")
    .inner_size(WIDTH, HEIGHT)
    .resizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focusable(false)
    .focused(false)
    .visible(false);
    if let Some(data_dir) = crate::portable::data_dir() {
        builder = builder.data_directory(data_dir.join("webview"));
    }
    match builder.build() {
        Ok(window) => {
            let _ = window.set_ignore_cursor_events(true);
        }
        Err(e) => log::warn!("Blasenfenster nicht angelegt: {e}"),
    }
}

/// Läuft gerade eine Blase ohne Ende (Countdown)?
static STICKY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn is_sticky() -> bool {
    STICKY.load(Ordering::SeqCst)
}

/// Zeigt `text` ohne Ablauf (Countdown); jede neue Anzeige ersetzt die alte.
pub fn show_sticky(app: &AppHandle, kind: &str, text: &str) {
    STICKY.store(true, Ordering::SeqCst);
    place_and_show(app, kind, text);
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// Versteckt die Blase sofort und beendet eine Blase ohne Ende.
pub fn hide(app: &AppHandle) {
    STICKY.store(false, Ordering::SeqCst);
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}

/// Zeigt `text` in der Farbe zu `kind` (`ok`, `repeat`, `fail`) und versteckt die Blase nach
/// ein paar Sekunden wieder.
pub fn show(app: &AppHandle, kind: &str, text: &str) {
    // Während eines Countdowns bleibt die rote Blase stehen.
    if is_sticky() {
        return;
    }
    place_and_show(app, kind, text);
    schedule_hide(app);
}

fn place_and_show(app: &AppHandle, kind: &str, text: &str) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let scale = monitor.scale_factor();
        let size = monitor.size();
        let origin = monitor.position();
        let width = (WIDTH * scale) as i32;
        let height = (HEIGHT * scale) as i32;
        let x = origin.x + (size.width as i32 - width) / 2;
        let y = origin.y + size.height as i32 - height - (110.0 * scale) as i32;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    let _ = app.emit_to(LABEL, "murmel-bubble", json!({ "kind": kind, "text": text }));
    let _ = window.show();
}

fn schedule_hide(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(VISIBLE_FOR);
        if GENERATION.load(Ordering::SeqCst) == generation {
            if let Some(window) = app.get_webview_window(LABEL) {
                let _ = window.hide();
            }
        }
    });
}
