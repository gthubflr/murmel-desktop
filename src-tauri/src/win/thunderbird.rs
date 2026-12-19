//! Kalender in Thunderbird: öffnen, Termine lesen (nur lesend aus der Datenbank im Profil),
//! suchen und einen Termin über den eingebauten Termin-Dialog anlegen.
//!
//! Die Termine bleiben auf dem Rechner: Murmel liest nur Kopien der Dateien aus `calendar-data`
//! und schreibt nichts in Thunderbird. Der Termin-Dialog wird wie von Hand bedient (Strg+I,
//! Titel tippen, Felder über die Windows-Bedienungshilfen setzen); gespeichert wird erst mit
//! „Termin speichern“.

use super::{fenster, keys, launch};
use chrono::{Local, TimeZone};
use murmel_logic::calendar_db::{self, CalEvent};
use murmel_logic::{Key, KeyCombo};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PROCESS: &str = "thunderbird.exe";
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

pub fn open_calendar() -> Result<(), String> {
    let exe = exe().ok_or_else(|| "Thunderbird ist nicht installiert".to_string())?;
    launch::open(&exe.to_string_lossy(), Some("-calendar"))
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
    Ok(all)
}

/// „Suche im Kalender“: öffnet Thunderbird mit dem Kalender und liefert die Treffer als Text
/// (bei `read_aloud` als gesprochener Satz, sonst als Liste, eine Zeile je Treffer).
pub fn search(query: &str, read_aloud: bool) -> Result<String, String> {
    open_calendar()?;
    let events = read_events()?;
    if events.is_empty() {
        return Err("Der Thunderbird-Kalender ist leer (Zwischenspeicher aus?)".to_string());
    }
    let now = Local::now().timestamp();
    let hits = calendar_db::search(&events, query, now, &offset);
    if read_aloud {
        return Ok(calendar_db::spoken(&hits, &offset));
    }
    if hits.is_empty() {
        return Ok("Nichts gefunden".to_string());
    }
    Ok(hits.iter().map(|h| calendar_db::describe_hit(h, &offset)).collect::<Vec<_>>().join("\n"))
}

// ---- Termin-Dialog ----

fn thunderbird_windows() -> Vec<murmel_logic::WindowInfo> {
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

/// Öffnet den Dialog „Neues Ereignis“ (Strg+I im Kalender), tippt den Titel und setzt Beginn
/// und Ende. `start_local` in Ortszeit-Sekunden.
pub fn new_event(title: &str, start_local: i64, duration_min: u32) -> Result<String, String> {
    open_calendar()?;
    let main = wait_for(Duration::from_secs(15), || {
        thunderbird_windows().into_iter().find(|w| w.title.to_lowercase().contains("thunderbird"))
    })
    .ok_or_else(|| "Thunderbird hat sich nicht geöffnet".to_string())?;
    std::thread::sleep(Duration::from_millis(1200));
    fenster::bring_to_front(main.hwnd)?;
    std::thread::sleep(Duration::from_millis(400));
    let before: Vec<isize> = thunderbird_windows().iter().map(|w| w.hwnd).collect();
    keys::send_combo(&KeyCombo::ctrl(Key::Letter('i')))?;
    let dialog = wait_for(Duration::from_secs(6), || {
        thunderbird_windows().into_iter().find(|w| !before.contains(&w.hwnd))
    })
    .ok_or_else(|| "Der Termin-Dialog von Thunderbird ließ sich nicht öffnen".to_string())?;
    std::thread::sleep(Duration::from_millis(900));
    fenster::bring_to_front(dialog.hwnd)?;
    std::thread::sleep(Duration::from_millis(300));
    keys::type_text(title)?;
    if let Ok(mut open) = OPEN_DIALOG.lock() {
        *open = Some((dialog.hwnd, Instant::now()));
    }

    let end_local = start_local + i64::from(duration_min) * 60;
    let set = uia::fill_times(dialog.hwnd, &date_text(start_local), &time_text(start_local), &date_text(end_local), &time_text(end_local));
    Ok(if set >= 4 {
        format!("Termin {title} bereit")
    } else {
        format!("Termin {title} geöffnet, Beginn und Ende bitte im Dialog prüfen")
    })
}

fn civil(local: i64) -> (i64, u32, u32, i64) {
    let days = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let dt = chrono::DateTime::from_timestamp(days * 86_400, 0).unwrap_or_default();
    use chrono::Datelike;
    (i64::from(dt.year()), dt.month(), dt.day(), secs)
}

fn date_text(local: i64) -> String {
    let (y, m, d, _) = civil(local);
    format!("{d:02}.{m:02}.{y}")
}

fn time_text(local: i64) -> String {
    let (_, _, _, secs) = civil(local);
    format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60)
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
    fenster::bring_to_front(hwnd)?;
    std::thread::sleep(Duration::from_millis(300));
    if !uia::press_button(hwnd, &["speichern und schließen", "save and close"]) {
        keys::send_combo(&KeyCombo::ctrl(Key::Enter))?;
    }
    Ok(())
}

/// „Termin verwerfen“: Dialog schließen und die Rückfrage mit „nicht speichern“ beantworten.
pub fn cancel_event() -> Result<(), String> {
    let hwnd = open_dialog()?;
    fenster::close_window(hwnd)?;
    std::thread::sleep(Duration::from_millis(700));
    for window in thunderbird_windows() {
        if window.hwnd != hwnd && uia::press_button(window.hwnd, &["nicht speichern", "don't save", "verwerfen", "discard"]) {
            break;
        }
    }
    Ok(())
}

/// Bedienung des Dialogs über die Windows-Bedienungshilfen (UI Automation).
mod uia {
    use super::Duration;
    use windows::core::{Interface, BSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationValuePattern,
        TreeScope_Descendants, UIA_InvokePatternId, UIA_ValuePatternId,
    };

    fn automation() -> Option<IUIAutomation> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        }
    }

    fn elements(uia: &IUIAutomation, hwnd: isize) -> Vec<IUIAutomationElement> {
        unsafe {
            let Ok(root) = uia.ElementFromHandle(HWND(hwnd as *mut _)) else { return Vec::new() };
            let Ok(all) = uia.CreateTrueCondition().and_then(|c| root.FindAll(TreeScope_Descendants, &c)) else {
                return Vec::new();
            };
            let count = all.Length().unwrap_or(0);
            (0..count).filter_map(|i| all.GetElement(i).ok()).collect()
        }
    }

    fn name(element: &IUIAutomationElement) -> String {
        unsafe { element.CurrentName().map(|n| n.to_string().to_lowercase()).unwrap_or_default() }
    }

    /// Drückt den Knopf, dessen Name eines der Wörter enthält.
    pub fn press_button(hwnd: isize, words: &[&str]) -> bool {
        let Some(uia) = automation() else { return false };
        for element in elements(&uia, hwnd) {
            let label = name(&element);
            if !label.is_empty() && words.iter().any(|w| label.contains(w)) {
                let pattern = unsafe { element.GetCurrentPattern(UIA_InvokePatternId) };
                if let Ok(pattern) = pattern.and_then(|p| p.cast::<IUIAutomationInvokePattern>()) {
                    if unsafe { pattern.Invoke() }.is_ok() {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Setzt Beginn und Ende (Datum und Uhrzeit) in den Feldern, deren Namen darauf passen.
    /// Gibt die Zahl der gesetzten Felder zurück (4 = alles). Die Namen der Felder stehen im
    /// Selbsttest-Protokoll, damit sich die Zuordnung bei einer anderen Thunderbird-Version anpassen lässt.
    pub fn fill_times(hwnd: isize, start_date: &str, start_time: &str, end_date: &str, end_time: &str) -> usize {
        let Some(uia) = automation() else { return 0 };
        let mut set = 0;
        let mut done = [false; 4];
        for element in elements(&uia, hwnd) {
            let label = name(&element);
            let Ok(pattern) = (unsafe { element.GetCurrentPattern(UIA_ValuePatternId) })
                .and_then(|p| p.cast::<IUIAutomationValuePattern>())
            else {
                continue;
            };
            crate::selftest_log::line(&format!("Thunderbird-Feld: {label}"));
            let start = label.contains("beginn") || label.contains("start");
            let end = label.contains("ende") || label.contains("end");
            let date = label.contains("datum") || label.contains("date");
            let time = label.contains("zeit") || label.contains("time") || label.contains("uhr");
            let slot = match (start, end, date, time) {
                (true, false, true, false) => 0,
                (true, false, false, true) => 1,
                (false, true, true, false) => 2,
                (false, true, false, true) => 3,
                _ => continue,
            };
            if done[slot] {
                continue;
            }
            let text = [start_date, start_time, end_date, end_time][slot];
            if unsafe { pattern.SetValue(&BSTR::from(text)) }.is_ok() {
                done[slot] = true;
                set += 1;
                std::thread::sleep(Duration::from_millis(120));
            }
        }
        set
    }
}
