//! Eigene Timer und Wecker für Windows (die Windows-Uhr hat keine Schnittstelle dafür). Die Logik
//! (Zeitrechnung, Liste, Ablauf) steckt in `murmel_logic::Schedule`; hier liegen Speichern,
//! Zeitgeber und das Klingeln. Timer und Wecker laufen nur, solange Murmel läuft.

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

/// Es klingelt: Blase und Ton (Piepton, Stimme oder eigene Datei, je nach Einstellung). Der Ton
/// wird so oft gespielt, wie eingestellt ist, dann endet das Klingeln von selbst. Früher
/// beenden es „Timer stoppen“, „Wecker aus“, „stopp“ oder der Knopf in der Timer-Seite.
fn ring(app: &AppHandle, fired: &Fired) {
    let text = match fired {
        Fired::Timer => "Timer abgelaufen".to_string(),
        Fired::Alarm { hour, minute } => format!("Wecker {hour:02}:{minute:02} Uhr"),
    };
    let settings = crate::murmel_settings::current();
    let id = RING.fetch_add(1, Ordering::SeqCst) + 1;
    RINGING.store(id, Ordering::SeqCst);
    crate::selftest_log::line(&format!("Klingeln: {text}"));
    let app = app.clone();
    std::thread::spawn(move || {
        let repeats = settings.ring_repeats.max(1);
        for round in 1..=repeats {
            if RINGING.load(Ordering::SeqCst) != id {
                return;
            }
            crate::selftest_log::line(&format!("Klingeln {round}/{repeats}"));
            crate::win::bubble::show(&app, "info", &text);
            crate::win::feedback::play_ring(&app, &settings, &text);
            if round == repeats {
                break;
            }
            // Die Pause in kurzen Schritten, damit Stoppen sofort wirkt.
            for _ in 0..settings.ring_gap_secs.max(1) * 10 {
                std::thread::sleep(Duration::from_millis(100));
                if RINGING.load(Ordering::SeqCst) != id {
                    return;
                }
            }
        }
        let _ = RINGING.compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst);
    });
}

/// Spielt den eingestellten Klingelton einmal zur Probe.
pub fn test_ring(app: &AppHandle) {
    let settings = crate::murmel_settings::current();
    crate::win::bubble::show(app, "info", "Test: Timer abgelaufen");
    crate::win::feedback::play_ring(app, &settings, "Timer abgelaufen");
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

/// Stellt Wecker für die Tage (leer = einmalig), aber nur die, die es noch nicht gibt. Liefert (neu, schon da).
pub fn ensure_alarms(hour: u8, minute: u8, days: &[u8]) -> (usize, usize) {
    let targets: Vec<Option<u8>> = if days.is_empty() { vec![None] } else { days.iter().map(|d| Some(*d)).collect() };
    let mut created = 0;
    let mut existing = 0;
    for weekday in targets {
        if with(|s| s.has_alarm(hour, minute, weekday)) {
            existing += 1;
        } else {
            set_alarm(hour, minute, weekday);
            created += 1;
        }
    }
    (created, existing)
}

/// Anzahl der Wecker, die zu Uhrzeit und Tagen passen.
pub fn count_alarms(time: Option<(u8, u8)>, days: &[u8]) -> usize {
    with(|s| s.count_alarms(time, days))
}

/// Löscht die passenden Wecker (Windows kennt keinen ausgeschalteten Wecker). Liefert die Zahl.
pub fn delete_alarms(time: Option<(u8, u8)>, days: &[u8]) -> usize {
    with(|s| s.delete_alarms(time, days))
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

/// Ein Eintrag der Liste für die Oberfläche.
pub struct EntryInfo {
    pub id: u32,
    pub is_timer: bool,
    pub label: String,
    pub remaining_secs: u32,
    pub paused: bool,
}

/// Alle Timer und Wecker, der nächste zuerst.
pub fn entries() -> Vec<EntryInfo> {
    let now = now_unix();
    let local = local_time();
    let mut list: Vec<EntryInfo> = with(|s| {
        s.items()
            .iter()
            .map(|item| match item {
                murmel_logic::Item::Timer { id, end, paused } => EntryInfo {
                    id: *id,
                    is_timer: true,
                    label: "Timer".to_string(),
                    remaining_secs: paused.unwrap_or_else(|| (*end - now).max(0) as u32),
                    paused: paused.is_some(),
                },
                murmel_logic::Item::Alarm { id, hour, minute, weekday, next } => EntryInfo {
                    id: *id,
                    is_timer: false,
                    label: format!(
                        "Wecker {}{}",
                        describe_alarm(local, *hour, *minute, *weekday),
                        if weekday.is_some() { ", jede Woche" } else { "" }
                    ),
                    remaining_secs: (*next - now).max(0) as u32,
                    paused: false,
                },
            })
            .collect()
    });
    list.sort_by_key(|e| e.remaining_secs);
    list
}

pub fn delete_item(id: u32) -> bool {
    with(|s| s.delete_id(id))
}

pub fn clear_all() -> usize {
    stop_ringing();
    with(|s| s.clear())
}

pub fn delete_all_alarms() -> usize {
    with(|s| s.delete_all_alarms())
}
