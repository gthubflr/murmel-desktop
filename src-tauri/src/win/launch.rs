//! Programme, Verknüpfungen, Einstellungsseiten und Adressen unter Windows starten.

use murmel_logic::{parse_start_apps, LaunchEntry};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CACHE_MAX_AGE: Duration = Duration::from_secs(600);

static APPS: Mutex<Option<(Instant, Vec<LaunchEntry>)>> = Mutex::new(None);

fn query_start_apps() -> Result<Vec<LaunchEntry>, String> {
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-StartApps | ConvertTo-Json -Compress";
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Programmliste nicht lesbar: {e}"))?;
    Ok(parse_start_apps(&String::from_utf8_lossy(&output.stdout)))
}

/// Alle Programme aus dem Startmenü (Name und Startziel). Das Ergebnis wird zehn Minuten
/// zwischengespeichert, weil die Abfrage ein, zwei Sekunden dauert.
pub fn installed_apps() -> Vec<LaunchEntry> {
    if let Ok(cache) = APPS.lock() {
        if let Some((time, apps)) = cache.as_ref() {
            if time.elapsed() < CACHE_MAX_AGE {
                return apps.clone();
            }
        }
    }
    let apps = query_start_apps().unwrap_or_default();
    if let Ok(mut cache) = APPS.lock() {
        *cache = Some((Instant::now(), apps.clone()));
    }
    apps
}

/// Füllt den Zwischenspeicher im Hintergrund, damit der erste Befehl nicht wartet.
pub fn warm_up() {
    std::thread::spawn(|| {
        let _ = installed_apps();
    });
}

fn dry_run() -> bool {
    std::env::var("MURMEL_DRY_RUN").is_ok_and(|v| v == "1")
}

/// Startet ein Ziel wie ein Doppelklick: `.lnk`, `.exe`, Ordner, `shell:AppsFolder\…`,
/// `ms-settings:…` und Webadressen. `parameters` wird dem Programm übergeben.
pub fn open(target: &str, parameters: Option<&str>) -> Result<(), String> {
    if dry_run() && (target.starts_with("http") || parameters.is_some_and(|p| p.starts_with("http")))
    {
        crate::selftest_log::line(&format!(
            "Trockenlauf: öffne {target} {}",
            parameters.unwrap_or("")
        ));
        return Ok(());
    }
    let file = HSTRING::from(target);
    let params = parameters.map(HSTRING::from);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &file,
            params.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Werte über 32 bedeuten Erfolg.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("„{target}“ lässt sich nicht öffnen"))
    }
}
