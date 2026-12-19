//! Kalender in Thunderbird: öffnen, in Thunderbird selbst suchen, Termine für das Vorlesen aus der
//! Datenbank im Profil lesen (nur lesend) und einen Termin über den eingebauten Termin-Dialog anlegen.
//!
//! Die Termine bleiben auf dem Rechner: Murmel liest nur Kopien der Dateien aus `calendar-data`
//! und schreibt nichts in Thunderbird. Bedient wird Thunderbird über die Windows-Bedienungshilfen
//! (UI Automation) mit den Ids, die Thunderbird selbst vergibt. Gespeichert wird ein neuer Termin
//! erst mit „Termin speichern“.

use super::tb_uia::{self, Ui};
use super::{fenster, keys, launch};
use chrono::{Local, TimeZone};
use murmel_logic::calendar_db::{self, CalEvent};
use murmel_logic::{DateSpec, Key, KeyCombo, WindowInfo};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PROCESS: &str = "thunderbird.exe";
const DIALOG_CLASS: &str = "MozillaDialogClass";
const DIALOG_VALID: Duration = Duration::from_secs(15 * 60);

/// Der offene, noch nicht gespeicherte Termin-Dialog.
static OPEN_DIALOG: Mutex<Option<(isize, Instant)>> = Mutex::new(None);

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn exe() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = env_path(var) {
            candidates.push(base.join("Mozilla Thunderbird").join("thunderbird.exe"));
        }
    }
    if let Some(base) = env_path("LOCALAPPDATA") {
        candidates.push(base.join("Programs").join("Mozilla Thunderbird").join("thunderbird.exe"));
    }
    candidates.into_iter().find(|p| p.exists())
}

/// Das Standardprofil: `installs.ini` (Default der Installation), sonst `profiles.ini`.
fn profile_dir() -> Option<PathBuf> {
    // Nur für Tests: ein eigenes Profil statt des Standardprofils.
    if let Some(dir) = crate::selftest_log::test_env("MURMEL_TB_PROFILE") {
        return Some(PathBuf::from(dir));
    }
    let base = env_path("APPDATA")?.join("Thunderbird");
    let read = |name: &str| std::fs::read_to_string(base.join(name)).unwrap_or_default();
    let resolve = |path: &str, relative: bool| {
        let path = path.replace('/', "\\");
        if relative { base.join(path) } else { PathBuf::from(path) }
    };
    for line in read("installs.ini").lines() {
        if let Some(path) = line.trim().strip_prefix("Default=") {
            let dir = resolve(path, true);
            if dir.exists() {
                return Some(dir);
            }
        }
    }
    let (mut path, mut relative, mut default) = (String::new(), true, false);
    let mut sections: Vec<(String, bool, bool)> = Vec::new();
    for line in read("profiles.ini").lines().map(str::trim).chain(std::iter::once("[end]")) {
        if line.starts_with('[') {
            if !path.is_empty() {
                sections.push((path.clone(), relative, default));
            }
            (path, relative, default) = (String::new(), true, false);
        } else if let Some(v) = line.strip_prefix("Path=") {
            path = v.to_string();
        } else if let Some(v) = line.strip_prefix("IsRelative=") {
            relative = v != "0";
        } else if line == "Default=1" {
            default = true;
        }
    }
    let pick = sections.iter().find(|s| s.2).or_else(|| sections.first())?;
    Some(resolve(&pick.0, pick.1))
}

/// Startet Thunderbird mit dem Kalender (läuft es schon, wechselt es nur dorthin).
pub fn open_calendar() -> Result<(), String> {
    let exe = exe().ok_or_else(|| "Thunderbird ist nicht installiert".to_string())?;
    // Nur für Tests: zusätzliche Startparameter (eigenes Profil, kein Zugriff auf die laufende Instanz).
    let extra = crate::selftest_log::test_env("MURMEL_TB_ARGS").unwrap_or_default();
    launch::open(&exe.to_string_lossy(), Some(format!("-calendar {extra}").trim()))
}

fn offset(utc: i64) -> i64 {
    Local.timestamp_opt(utc, 0).single().map_or(0, |d| i64::from(d.offset().local_minus_utc()))
}

/// Liest die Termine aus einer Kopie der Datenbank (Thunderbird hält sie offen).
fn read_database(file: &Path) -> Result<Vec<CalEvent>, String> {
    let dir = std::env::temp_dir().join(format!("murmel-kalender-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = file.file_name().ok_or("Dateiname fehlt")?.to_string_lossy().to_string();
    let copy = dir.join(&name);
    let result = (|| {
        std::fs::copy(file, &copy).map_err(|e| format!("Kopie von {name}: {e}"))?;
        for extra in ["-wal", "-shm"] {
            let source = PathBuf::from(format!("{}{extra}", file.display()));
            if source.exists() {
                let _ = std::fs::copy(&source, dir.join(format!("{name}{extra}")));
            }
        }
        let conn = rusqlite::Connection::open_with_flags(&copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| e.to_string())?;
        murmel_logic::thunderbird_db::read_events(&conn, &offset)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Alle Termine aus `cache.sqlite` (Netzkalender) und `local.sqlite` (lokale Kalender).
fn read_events() -> Result<Vec<CalEvent>, String> {
    let profile = profile_dir().ok_or_else(|| "Kein Thunderbird-Profil gefunden".to_string())?;
    let mut all = Vec::new();
    let mut found = false;
    let mut errors = Vec::new();
    for name in ["cache.sqlite", "local.sqlite"] {
        let file = profile.join("calendar-data").join(name);
        if !file.exists() {
            continue;
        }
        found = true;
        match read_database(&file) {
            Ok(mut events) => all.append(&mut events),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    if !found {
        return Err("Im Thunderbird-Profil gibt es keine Kalenderdatenbank".to_string());
    }
    if all.is_empty() && !errors.is_empty() {
        return Err(format!("Der Thunderbird-Kalender lässt sich nicht lesen ({})", errors.join("; ")));
    }
    if all.is_empty() {
        return Err("Der Thunderbird-Kalender ist leer (Zwischenspeicher aus?)".to_string());
    }
    Ok(all)
}

// ---- Fenster ----

fn thunderbird_windows() -> Vec<WindowInfo> {
    fenster::list_windows().into_iter().filter(|w| w.process.eq_ignore_ascii_case(PROCESS)).collect()
}

fn wait_for<T>(timeout: Duration, mut check: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + timeout;
    loop {
        if let Some(found) = check() {
            return Some(found);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Das Hauptfenster mit dem Kalender (Titel „Kalender – Mozilla Thunderbird“), nach vorn geholt.
fn calendar_window() -> Result<WindowInfo, String> {
    let started = Instant::now();
    let find = || {
        thunderbird_windows().into_iter().find(|w| {
            let title = w.title.to_lowercase();
            w.class != DIALOG_CLASS && (title.starts_with("kalender") || title.starts_with("calendar"))
        })
    };
    // Zeigt Thunderbird den Kalender schon, braucht es keinen neuen Start.
    let (main, was_open) = match find() {
        Some(main) => (main, true),
        None => {
            open_calendar()?;
            let main = wait_for(Duration::from_secs(20), find)
                .ok_or_else(|| "Der Kalender in Thunderbird hat sich nicht geöffnet".to_string())?;
            std::thread::sleep(Duration::from_millis(800));
            (main, false)
        }
    };
    fenster::bring_to_front(main.hwnd)?;
    std::thread::sleep(Duration::from_millis(300));
    crate::selftest_log::line(&format!("Thunderbird-Kalenderfenster bereit nach {:?} (schon offen: {was_open})", started.elapsed()));
    Ok(main)
}

// ---- Suchen ----

/// Sucht im Kalender von Thunderbird selbst: Filter „Alle Termine“ und der Suchtext in der Terminliste.
fn native_search(query: &str) -> Result<(), String> {
    let main = calendar_window()?;
    let ui = Ui::new().ok_or_else(|| "Die Windows-Bedienungshilfen sind nicht verfügbar".to_string())?;
    let field = wait_for(Duration::from_secs(5), || ui.find(main.hwnd, "unifinder-search-field"))
        .ok_or_else(|| "Das Suchfeld der Terminliste in Thunderbird wurde nicht gefunden".to_string())?;
    if let Some(all) = ui.find(main.hwnd, "event-filter-all") {
        all.activate();
        std::thread::sleep(Duration::from_millis(250));
    }
    if field.set_value(query) { Ok(()) } else { Err("Das Suchfeld in Thunderbird ließ sich nicht füllen".to_string()) }
}

/// „Suche im Kalender“: sucht in Thunderbird. Bei `read_aloud` kommt der Sprechtext zurück (höchstens
/// `limit` Treffer, 0 = alle), sonst eine kurze Bestätigung. Geht die Suche in Thunderbird nicht,
/// kommen die Treffer aus der Datenbank als Liste.
pub fn search(query: &str, read_aloud: bool, limit: usize) -> Result<String, String> {
    let shown = native_search(query);
    if !read_aloud {
        return match shown {
            Ok(()) => Ok(format!("Kalender: {query}")),
            Err(reason) => {
                let events = read_events().map_err(|e| format!("{reason}; {e}"))?;
                let hits = calendar_db::search(&events, query, Local::now().timestamp(), &offset);
                if hits.is_empty() {
                    return Ok("Nichts gefunden".to_string());
                }
                Ok(hits.iter().map(|h| calendar_db::describe_hit(h, &offset)).collect::<Vec<_>>().join("\n"))
            }
        };
    }
    let events = read_events()?;
    let hits = calendar_db::search(&events, query, Local::now().timestamp(), &offset);
    Ok(calendar_db::spoken(&hits, limit, &offset))
}

/// „Welche Termine habe ich morgen?“: die Termine dieses Tages als Sprechtext.
pub fn day(date: DateSpec, limit: usize) -> Result<String, String> {
    let now = Local::now();
    let now_local = now.timestamp() + i64::from(now.offset().local_minus_utc());
    // Mit 23:59 gerechnet, damit der heutige Tag nicht als „schon vorbei“ gilt; dann auf Mitternacht zurück.
    let spec = if date == DateSpec::None { DateSpec::Today } else { date };
    let day_start = murmel_logic::calendar_db::resolve_start(spec, 23, 59, now_local) - (23 * 3600 + 59 * 60);
    let events = read_events()?;
    let hits = calendar_db::day_hits(&events, day_start, &offset);
    Ok(calendar_db::day_text(&hits, day_start, limit, &offset))
}

// ---- Termin-Dialog ----

/// Öffnet den Dialog „Neuer Termin“ in Thunderbird, setzt Titel, Beginn und Ende (`start_local` in
/// Ortszeit-Sekunden). Gespeichert wird erst mit [`save_event`].
pub fn new_event(title: &str, start_local: i64, duration_min: u32) -> Result<String, String> {
    let started = Instant::now();
    let main = calendar_window()?;
    let ui = Ui::new().ok_or_else(|| "Die Windows-Bedienungshilfen sind nicht verfügbar".to_string())?;
    let before: Vec<isize> = thunderbird_windows().iter().map(|w| w.hwnd).collect();
    let pressed = ui.find(main.hwnd, "sidePanelNewEvent").is_some_and(|button| button.activate());
    if !pressed {
        keys::send_combo(&KeyCombo::ctrl(Key::Letter('i')))?;
    }
    let dialog = wait_for(Duration::from_secs(8), || {
        thunderbird_windows().into_iter().find(|w| w.class == DIALOG_CLASS && !before.contains(&w.hwnd))
    })
    .ok_or_else(|| "Der Termin-Dialog von Thunderbird ließ sich nicht öffnen".to_string())?;
    std::thread::sleep(Duration::from_millis(900));
    let title_ok = wait_for(Duration::from_secs(4), || ui.find(dialog.hwnd, "item-title"))
        .is_some_and(|field| field.set_value(title));
    if let Ok(mut open) = OPEN_DIALOG.lock() {
        *open = Some((dialog.hwnd, Instant::now()));
    }
    let start = chrono::DateTime::from_timestamp(start_local, 0).unwrap_or_default().naive_utc();
    let end = start + chrono::Duration::minutes(i64::from(duration_min));
    // Zuerst der Beginn (Thunderbird schiebt das Ende mit), dann das Ende.
    let set = tb_uia::fill_group(&ui, dialog.hwnd, "event-starttime", start)
        + tb_uia::fill_group(&ui, dialog.hwnd, "event-endtime", end);
    crate::selftest_log::line(&format!(
        "Thunderbird-Termin: Titel {title_ok}, Felder {set}, gesamt {:?}",
        started.elapsed()
    ));
    Ok(match (title_ok, set) {
        (true, 4) => format!("Termin {title} bereit"),
        (true, _) => format!("Termin {title} geöffnet, Beginn und Ende bitte prüfen"),
        (false, _) => "Termin geöffnet, Titel und Zeit bitte im Dialog eintragen".to_string(),
    })
}

fn open_dialog() -> Result<isize, String> {
    let open = OPEN_DIALOG.lock().map_err(|_| "Zustand nicht lesbar".to_string())?.take();
    match open {
        Some((hwnd, at)) if at.elapsed() < DIALOG_VALID && thunderbird_windows().iter().any(|w| w.hwnd == hwnd) => Ok(hwnd),
        _ => Err("Es ist kein Termin geöffnet".to_string()),
    }
}

/// „Termin speichern“: der Knopf „Speichern und schließen“ im Dialog.
pub fn save_event() -> Result<(), String> {
    let hwnd = open_dialog()?;
    let ui = Ui::new().ok_or_else(|| "Die Windows-Bedienungshilfen sind nicht verfügbar".to_string())?;
    fenster::bring_to_front(hwnd)?;
    std::thread::sleep(Duration::from_millis(300));
    match ui.find(hwnd, "button-saveandclose") {
        Some(button) if button.invoke() => Ok(()),
        _ => Err("Der Knopf „Speichern und schließen“ wurde nicht gefunden".to_string()),
    }
}

/// „Termin verwerfen“: Dialog schließen und die Rückfrage mit „Nicht speichern“ beantworten.
pub fn cancel_event() -> Result<(), String> {
    let hwnd = open_dialog()?;
    let ui = Ui::new().ok_or_else(|| "Die Windows-Bedienungshilfen sind nicht verfügbar".to_string())?;
    tb_uia::close_window(&ui, hwnd);
    std::thread::sleep(Duration::from_millis(800));
    // Ohne Änderung schließt das Fenster sofort; sonst fragt Thunderbird „Speichern / Nicht speichern / Abbrechen“.
    for name in ["Nicht speichern", "Don't Save", "Don’t Save"] {
        if ui.find_by_name(hwnd, name).iter().any(|element| element.invoke()) {
            return Ok(());
        }
    }
    Ok(())
}
