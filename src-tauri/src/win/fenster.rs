//! Offene Fenster auflisten, nach vorn holen, schließen und minimieren. Die Entscheidungen
//! (welches Fenster, was darf geschlossen werden) trifft `murmel_logic`.

use murmel_logic::WindowInfo;
use std::ffi::c_void;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, ShowWindow,
    SetForegroundWindow, GWL_EXSTYLE, GW_OWNER, SW_MINIMIZE, SW_RESTORE, SC_CLOSE, WM_SYSCOMMAND,
    WS_EX_TOOLWINDOW,
};

fn to_hwnd(value: isize) -> HWND {
    HWND(value as *mut c_void)
}

fn text_of(read: impl Fn(&mut [u16]) -> i32) -> String {
    let mut buffer = [0u16; 512];
    let length = read(&mut buffer).clamp(0, buffer.len() as i32) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn process_name(pid: u32) -> String {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buffer = [0u16; 520];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buffer[..size as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

/// Beschreibt ein Fenster; `None`, wenn es kein Handle hat oder nicht lesbar ist.
fn describe(hwnd: HWND) -> Option<WindowInfo> {
    if hwnd.0.is_null() {
        return None;
    }
    let title = text_of(|buffer| unsafe { GetWindowTextW(hwnd, buffer) });
    let class = text_of(|buffer| unsafe { GetClassNameW(hwnd, buffer) });
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    Some(WindowInfo {
        hwnd: hwnd.0 as isize,
        title,
        process: process_name(pid),
        class,
        pid,
    })
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    result.is_ok() && cloaked != 0
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<WindowInfo>);
    if !IsWindowVisible(hwnd).as_bool() || is_cloaked(hwnd) {
        return BOOL(1);
    }
    // Werkzeugfenster und Fenster mit Besitzer (Dialoge, Menüs) zählen nicht.
    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if ex_style & WS_EX_TOOLWINDOW.0 != 0 || GetWindow(hwnd, GW_OWNER).is_ok_and(|h| !h.0.is_null())
    {
        return BOOL(1);
    }
    if let Some(info) = describe(hwnd) {
        if !info.title.trim().is_empty() && info.pid != std::process::id() {
            list.push(info);
        }
    }
    BOOL(1)
}

/// Sichtbare Fenster mit Titel in Z-Reihenfolge (oberstes zuerst), ohne Murmel selbst.
pub fn list_windows() -> Vec<WindowInfo> {
    let mut list: Vec<WindowInfo> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut list as *mut Vec<WindowInfo> as isize));
    }
    list
}

/// Das Fenster im Vordergrund.
pub fn foreground() -> Option<WindowInfo> {
    describe(unsafe { GetForegroundWindow() })
}

/// Holt das Fenster nach vorn (stellt es wieder her, wenn es minimiert ist).
pub fn bring_to_front(hwnd: isize) -> Result<(), String> {
    let target = to_hwnd(hwnd);
    unsafe {
        if IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_RESTORE);
        } else if GetForegroundWindow() == target {
            // Schon vorn: kein Alt-Tipp, er würde dieses Fenster in den Menümodus setzen und die
            // nächste Taste verschlucken (Firefox blendet die Menüleiste ein).
            return Ok(());
        }
        // Windows lässt nur das Fenster nach vorn, dessen Prozess zuletzt Eingaben bekam.
        // Ein Alt-Tipp bringt uns in diese Lage.
        let _ = crate::win::keys::tap_alt();
        let _ = SetForegroundWindow(target);
        std::thread::sleep(std::time::Duration::from_millis(150));
        if GetForegroundWindow() == target {
            Ok(())
        } else {
            Err("Windows erlaubt das Wechseln nicht".to_string())
        }
    }
}

/// Schickt dem Fenster eine Schließen-Anfrage, als hätte man auf das X geklickt (die App fragt
/// selbst nach ungespeicherten Daten). `WM_SYSCOMMAND`/`SC_CLOSE` statt nacktem `WM_CLOSE`,
/// weil z. B. das Windows-11-Notepad ein reines `WM_CLOSE` ignoriert.
pub fn close_window(hwnd: isize) -> Result<(), String> {
    let result = unsafe {
        PostMessageW(Some(to_hwnd(hwnd)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0))
    };
    crate::selftest_log::line(&format!("PostMessage SC_CLOSE an {hwnd}: {result:?}"));
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let alive = unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(to_hwnd(hwnd))) };
    crate::selftest_log::line(&format!("Fenster nach 1,5 s noch da: {}", alive.as_bool()));
    result.map_err(|e| format!("Schließen nicht möglich: {e}"))
}

pub fn minimize_window(hwnd: isize) -> Result<(), String> {
    unsafe {
        let _ = ShowWindow(to_hwnd(hwnd), SW_MINIMIZE);
    }
    Ok(())
}
