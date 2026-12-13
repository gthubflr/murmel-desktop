//! Programme, Verknüpfungen, Einstellungsseiten und Adressen unter Windows starten.

use murmel_logic::LaunchEntry;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
    ShellExecuteW, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CACHE_MAX_AGE: Duration = Duration::from_secs(600);

static APPS: Mutex<Option<(Instant, Vec<LaunchEntry>)>> = Mutex::new(None);

/// Text eines Shell-Elements (und gibt den Speicher von Windows wieder frei).
unsafe fn shell_text(item: &IShellItem, kind: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    let raw: PWSTR = item.GetDisplayName(kind).ok()?;
    let text = raw.to_string().ok();
    CoTaskMemFree(Some(raw.0 as *const c_void));
    text
}

/// Liest den Shell-Ordner „AppsFolder“ (das, was das Startmenü zeigt) direkt über Windows, ohne
/// PowerShell. Der Eintrag „parsing name“ ist die Programmkennung (AppUserModelID oder Pfad).
unsafe fn native_start_apps() -> Result<Vec<LaunchEntry>, String> {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
        .map_err(|e| format!("Programmliste nicht lesbar: {e}"))?;
    let enumerator: IEnumShellItems = folder
        .BindToHandler(None, &BHID_EnumItems)
        .map_err(|e| format!("Programmliste nicht lesbar: {e}"))?;
    let mut apps = Vec::new();
    loop {
        let mut items: [Option<IShellItem>; 1] = [None];
        let mut fetched = 0u32;
        let _ = enumerator.Next(&mut items, Some(&mut fetched));
        let Some(item) = items[0].take().filter(|_| fetched > 0) else {
            break;
        };
        let name = shell_text(&item, SIGDN_NORMALDISPLAY).unwrap_or_default();
        let id = shell_text(&item, SIGDN_PARENTRELATIVEPARSING).unwrap_or_default();
        if !name.trim().is_empty() && !id.trim().is_empty() {
            apps.push(LaunchEntry { label: name, target: format!("shell:AppsFolder\\{id}") });
        }
    }
    Ok(apps)
}

fn query_start_apps() -> Result<Vec<LaunchEntry>, String> {
    // Eigener Thread, weil die Shell-Abfrage COM braucht und etwas dauern kann.
    std::thread::spawn(|| unsafe { native_start_apps() })
        .join()
        .map_err(|_| "Programmliste abgebrochen".to_string())?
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
    crate::selftest_log::test_env("MURMEL_DRY_RUN").is_some_and(|v| v == "1")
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
