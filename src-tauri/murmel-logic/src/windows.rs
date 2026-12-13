//! Fensterlogik für Windows ohne Win32-Aufrufe: Fenster per Name auswählen und entscheiden,
//! was „App schließen“ tun darf. Die echten Fenster liefert `win/windows.rs` im Hauptcrate.

use crate::commands::best_app_match;

/// Ein sichtbares Top-Level-Fenster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    /// Name der Programmdatei, z. B. `notepad.exe`.
    pub process: String,
    /// Fensterklasse, z. B. `Progman`.
    pub class: String,
    pub pid: u32,
}

/// Was „App schließen“ mit dem Vordergrundfenster macht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseDecision {
    /// Nichts tun.
    Nothing,
    /// Schließen-Anfrage (`WM_CLOSE`) senden.
    Close(isize),
    /// Nur minimieren (Taskmanager).
    Minimize(isize),
}

/// Gehört das Fenster zur Windows-Oberfläche (Desktop, Taskleiste)? Die darf nie geschlossen
/// werden. Normale Explorer-Fenster (Ordner) zählen nicht dazu.
pub fn is_shell_window(window: &WindowInfo) -> bool {
    window.process.eq_ignore_ascii_case("explorer.exe")
        && matches!(
            window.class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
}

/// Fenster, die bei „schließen“ nur minimiert werden (der Taskmanager).
pub fn is_minimize_only(window: &WindowInfo) -> bool {
    window.process.eq_ignore_ascii_case("taskmgr.exe")
}

/// Wählt aus `windows` (in Z-Reihenfolge, oberstes zuerst) das Fenster zum gesprochenen Namen.
/// Zuerst nach Programmname („firefox“), dann nach Fenstertitel. Liefert den Index.
pub fn pick_window(spoken: &str, windows: &[WindowInfo]) -> Option<usize> {
    let processes: Vec<String> = windows
        .iter()
        .map(|w| w.process.trim_end_matches(".exe").trim_end_matches(".EXE").to_string())
        .collect();
    if let Some(index) = best_app_match(spoken, &processes) {
        return Some(index);
    }
    let titles: Vec<String> = windows.iter().map(|w| w.title.clone()).collect();
    best_app_match(spoken, &titles)
}

/// Darf `Alt+F4` den Herunterfahren-Dialog öffnen? Nur wenn der Desktop (die Shell) im Vordergrund
/// ist, sonst würde Alt+F4 die gerade offene App schließen.
pub fn ready_for_power_dialog(foreground: Option<&WindowInfo>) -> bool {
    foreground.is_some_and(|w| {
        w.process.eq_ignore_ascii_case("explorer.exe") && matches!(w.class.as_str(), "Progman" | "WorkerW")
    })
}

/// Entscheidet für „App schließen“. `spoken`: gesprochener Name oder `None` (aktives Fenster).
/// Es wird nur das Vordergrundfenster angefasst, nie Desktop, Taskleiste oder Murmel selbst.
pub fn close_target(
    spoken: Option<&str>,
    foreground: Option<&WindowInfo>,
    own_pid: u32,
) -> CloseDecision {
    let Some(window) = foreground else {
        return CloseDecision::Nothing;
    };
    if window.pid == own_pid || is_shell_window(window) {
        return CloseDecision::Nothing;
    }
    if let Some(name) = spoken {
        if pick_window(name, std::slice::from_ref(window)).is_none() {
            return CloseDecision::Nothing;
        }
    }
    if is_minimize_only(window) {
        CloseDecision::Minimize(window.hwnd)
    } else {
        CloseDecision::Close(window.hwnd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: isize, title: &str, process: &str, class: &str) -> WindowInfo {
        WindowInfo {
            hwnd,
            title: title.into(),
            process: process.into(),
            class: class.into(),
            pid: 1000 + hwnd as u32,
        }
    }

    fn sample() -> Vec<WindowInfo> {
        vec![
            win(1, "Unbenannt - Editor", "notepad.exe", "Notepad"),
            win(2, "Mozilla Firefox", "firefox.exe", "MozillaWindowClass"),
            win(3, "Google Chrome", "chrome.exe", "Chrome_WidgetWin_1"),
        ]
    }

    #[test]
    fn shell_windows_are_recognized() {
        assert!(is_shell_window(&win(9, "Program Manager", "explorer.exe", "Progman")));
        assert!(is_shell_window(&win(9, "", "explorer.exe", "WorkerW")));
        assert!(is_shell_window(&win(9, "", "explorer.exe", "Shell_TrayWnd")));
        assert!(!is_shell_window(&win(9, "Dokumente", "explorer.exe", "CabinetWClass")));
        assert!(!is_shell_window(&win(9, "Editor", "notepad.exe", "Notepad")));
    }

    #[test]
    fn task_manager_is_minimize_only() {
        assert!(is_minimize_only(&win(9, "Task-Manager", "Taskmgr.exe", "TaskManagerWindow")));
        assert!(is_minimize_only(&win(9, "Task-Manager", "taskmgr.exe", "TaskManagerWindow")));
        assert!(!is_minimize_only(&win(9, "Editor", "notepad.exe", "Notepad")));
    }

    #[test]
    fn pick_window_prefers_process_names_then_titles() {
        let w = sample();
        assert_eq!(pick_window("firefox", &w), Some(1));
        assert_eq!(pick_window("chrom", &w), Some(2));
        assert_eq!(pick_window("editor", &w), Some(0));
    }

    #[test]
    fn pick_window_without_a_match_is_none() {
        let w = sample();
        assert_eq!(pick_window("blue mail", &w), None);
        assert_eq!(pick_window("", &w), None);
        assert_eq!(pick_window("firefox", &[]), None);
    }

    #[test]
    fn pick_window_takes_the_topmost_of_several() {
        let w = vec![
            win(1, "Seite eins - Mozilla Firefox", "firefox.exe", "MozillaWindowClass"),
            win(2, "Seite zwei - Mozilla Firefox", "firefox.exe", "MozillaWindowClass"),
        ];
        assert_eq!(pick_window("firefox", &w), Some(0));
    }

    #[test]
    fn power_dialog_only_opens_from_the_desktop() {
        let desktop = win(2, "Program Manager", "explorer.exe", "Progman");
        let notepad = win(1, "Unbenannt - Notepad", "notepad.exe", "Notepad");
        let folder = win(3, "Dokumente", "explorer.exe", "CabinetWClass");
        assert!(ready_for_power_dialog(Some(&desktop)));
        assert!(!ready_for_power_dialog(Some(&notepad)));
        assert!(!ready_for_power_dialog(Some(&folder)), "ein Ordnerfenster ist nicht der Desktop");
        assert!(!ready_for_power_dialog(None));
    }

    #[test]
    fn close_decision_for_the_active_window() {
        let notepad = win(1, "Unbenannt - Editor", "notepad.exe", "Notepad");
        assert_eq!(close_target(None, Some(&notepad), 42), CloseDecision::Close(1));
    }

    #[test]
    fn close_decision_never_touches_the_shell_murmel_or_nothing() {
        let desktop = win(2, "Program Manager", "explorer.exe", "Progman");
        let tray = win(3, "", "explorer.exe", "Shell_TrayWnd");
        let mut own = win(4, "Murmel", "handy.exe", "Tauri");
        own.pid = 42;
        assert_eq!(close_target(None, Some(&desktop), 42), CloseDecision::Nothing);
        assert_eq!(close_target(None, Some(&tray), 42), CloseDecision::Nothing);
        assert_eq!(close_target(None, Some(&own), 42), CloseDecision::Nothing);
        assert_eq!(close_target(None, None, 42), CloseDecision::Nothing);
    }

    #[test]
    fn close_decision_minimizes_the_task_manager() {
        let taskmgr = win(5, "Task-Manager", "Taskmgr.exe", "TaskManagerWindow");
        assert_eq!(close_target(None, Some(&taskmgr), 42), CloseDecision::Minimize(5));
    }

    #[test]
    fn close_decision_with_a_name_needs_that_app_in_front() {
        let notepad = win(1, "Unbenannt - Editor", "notepad.exe", "Notepad");
        assert_eq!(close_target(Some("firefox"), Some(&notepad), 42), CloseDecision::Nothing);
        assert_eq!(close_target(Some("editor"), Some(&notepad), 42), CloseDecision::Close(1));
    }
}
