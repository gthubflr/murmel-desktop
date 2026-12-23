//! „Selbstzerstörungssequenz“: ein Countdown mit roter Restzeit-Blase, danach Herunterfahren.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// Zählt die Starts und Abbrüche: nur der Lauf mit der aktuellen Nummer läuft weiter.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn dry_run() -> bool {
    crate::selftest_log::test_env("MURMEL_DRY_RUN").is_some_and(|v| v == "1")
}

/// Startet den Countdown; ein laufender wird ersetzt.
pub fn start(app: &AppHandle, seconds: u32) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    let end = Instant::now() + Duration::from_secs(seconds as u64);
    std::thread::spawn(move || loop {
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let left = end.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u32;
        if left == 0 {
            crate::win::bubble::show_sticky(&app, "danger", "Herunterfahren …");
            shut_down();
            return;
        }
        let text = format!("Selbstzerstörung in {}", murmel_logic::countdown_text(left));
        crate::win::bubble::show_sticky(&app, "danger", &text);
        std::thread::sleep(Duration::from_millis(250));
    });
}

/// Bricht den Countdown ab. Liefert `false`, wenn keiner lief.
pub fn cancel(app: &AppHandle) -> bool {
    let running = crate::win::bubble::is_sticky();
    GENERATION.fetch_add(1, Ordering::SeqCst);
    crate::win::bubble::hide(app);
    running
}

fn shut_down() {
    if dry_run() {
        crate::selftest_log::line("Trockenlauf: Herunterfahren");
        return;
    }
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("shutdown")
        // /f: offene Programme werden ohne Rückfrage beendet, auch wenn noch zu speichern wäre.
        .args(["/s", "/f", "/t", "0"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
