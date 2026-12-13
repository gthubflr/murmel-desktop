//! Eigene Timer und Wecker für Windows (die Windows-Uhr hat keine Schnittstelle dafür). Die Logik
//! (Zeitrechnung, Liste, Ablauf) steckt in `murmel_logic::Schedule`; hier liegen Speichern,
//! Zeitgeber und das Klingeln. Timer und Wecker laufen nur, solange Murmel läuft.

use crate::murmel_settings::FeedbackMode;
use murmel_logic::{describe_alarm, Fired, LocalTime, Schedule};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;
use windows::Win32::System::SystemInformation::GetLocalTime;

static SCHEDULE: Mutex<Option<Schedule>> = Mutex::new(None);
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Zähler des Klingelns: jedes neue Klingeln erhöht ihn, Stoppen setzt ihn weiter hoch.
static RING: AtomicU64 = AtomicU64::new(0);
/// Nummer des gerade laufenden Klingelns (0 = es klingelt nichts).
static RINGING: AtomicU64 = AtomicU64::new(0);

const RING_REPEATS: u32 = 8;
const RING_GAP: Duration = Duration::from_secs(3);

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn local_time() -> LocalTime {
    let t = unsafe { GetLocalTime() };
    LocalTime {
        weekday: (t.wDayOfWeek as u8) + 1, // Windows: 0 = Sonntag; Murmel: 1 = Sonntag
        hour: t.wHour as u8,
        minute: t.wMinute as u8,
        second: t.wSecond as u8,
    }
}

/// Lädt die gespeicherte Liste und startet den Zeitgeber (einmal beim Programmstart).
pub fn start(app: &AppHandle) {
    let path = crate::portable::app_data_dir(app)
        .ok()
        .map(|dir| dir.join("timers.json"));
    let schedule = path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|json| Schedule::load(&json))
        .unwrap_or_default();
    // Was während der Pause von Murmel hätte klingeln müssen, klingelt nicht nachträglich.
    let mut schedule = schedule;
    schedule.drop_missed(now_unix());
    if let Ok(mut file) = FILE.lock() {
        *file = path;
    }
    if let Ok(mut s) = SCHEDULE.lock() {
        *s = Some(schedule);
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let fired = with(|s| s.due(now_unix()));
        for item in fired {
            ring(&app, &item);
        }
    });
}

/// Führt `f` auf der Liste aus und speichert sie danach.
fn with<R>(f: impl FnOnce(&mut Schedule) -> R) -> R {
    let mut guard = SCHEDULE.lock().unwrap_or_else(|e| e.into_inner());
    let schedule = guard.get_or_insert_with(Schedule::default);
    let before = schedule.to_json();
    let result = f(schedule);
    let json = schedule.to_json();
    drop(guard);
    // Nur schreiben, wenn sich etwas geändert hat (der Sekundentakt ändert meist nichts).
    if json != before {
        if let Some(path) = FILE.lock().ok().and_then(|f| f.clone()) {
            if let Err(e) = std::fs::write(&path, json) {
                log::warn!("Timer-Datei nicht gespeichert: {e}");
            }
        }
    }
    result
}

/// Es klingelt: Blase, Ton/Stimme, dann wiederholt der Ton, bis man stoppt.
fn ring(app: &AppHandle, fired: &Fired) {
    let text = match fired {
        Fired::Timer => "Timer abgelaufen".to_string(),
        Fired::Alarm { hour, minute } => format!("Wecker {hour:02}:{minute:02} Uhr"),
    };
    let mut settings = crate::murmel_settings::current();
    // Ein Wecker muss hörbar sein, auch wenn die Rückmeldung sonst aus ist.
    if settings.feedback == FeedbackMode::Off {
        settings.feedback = FeedbackMode::Tones;
    }
    let id = RING.fetch_add(1, Ordering::SeqCst) + 1;
    RINGING.store(id, Ordering::SeqCst);
    crate::voice_commands::send_feedback(app, &settings, "info", &text);
    let app = app.clone();
    std::thread::spawn(move || {
        for _ in 0..RING_REPEATS {
            std::thread::sleep(RING_GAP);
            if RINGING.load(Ordering::SeqCst) != id {
                return;
            }
            crate::voice_commands::send_feedback(&app, &settings, "ok", &text);
        }
        let _ = RINGING.compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst);
    });
}

/// Beendet das Klingeln. `true`, wenn etwas geklingelt hat.
pub fn stop_ringing() -> bool {
    RINGING.swap(0, Ordering::SeqCst) != 0
}

pub fn set_timer(seconds: u32) {
    with(|s| s.add_timer(now_unix(), seconds));
}

pub fn set_alarm(hour: u8, minute: u8, weekday: Option<u8>) {
    with(|s| s.add_alarm(now_unix(), local_time(), hour, minute, weekday));
}

pub fn pause_timer() -> Result<(), String> {
    with(|s| s.pause_next_timer(now_unix())).then_some(()).ok_or("Kein laufender Timer".to_string())
}

pub fn resume_timer() -> Result<(), String> {
    with(|s| s.resume_timer(now_unix())).then_some(()).ok_or("Kein pausierter Timer".to_string())
}

pub fn delete_timer() -> Result<(), String> {
    with(|s| s.delete_next_timer(now_unix())).then_some(()).ok_or("Kein Timer vorhanden".to_string())
}

pub fn delete_all_timers() -> usize {
    with(|s| s.delete_all_timers())
}

pub fn delete_alarm() -> Result<(), String> {
    with(|s| s.delete_next_alarm()).then_some(()).ok_or("Kein Wecker gestellt".to_string())
}

/// Text für „Wann klingelt der nächste Wecker?“.
pub fn next_alarm_text() -> String {
    let local = local_time();
    let next = with(|s| s.next_alarm());
    match next {
        Some((hour, minute, weekday, _)) => {
            format!("Nächster Wecker: {}", describe_alarm(local, hour, minute, weekday))
        }
        None => "Kein Wecker gestellt".to_string(),
    }
}

/// Text für „Weckerliste“.
pub fn summary_text() -> String {
    let local = local_time();
    with(|s| s.summary(now_unix(), local))
}
