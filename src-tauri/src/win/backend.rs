//! Befehlsausführung unter Windows 11.

use super::{fenster, keys};
use crate::murmel_settings::MurmelSettings;
use crate::voice_commands::CommandBackend;
use murmel_logic::{
    close_target, pick_window, supported_on_windows, CloseDecision, Command,
};
use std::time::Duration;
use tauri::AppHandle;

pub struct WindowsBackend;

/// Trockenlauf: bei `MURMEL_DRY_RUN=1` werden Sperren und Herunterfahren-Dialog nur gemeldet.
fn dry_run() -> bool {
    std::env::var("MURMEL_DRY_RUN").is_ok_and(|v| v == "1")
}

fn lock_screen() -> Result<(), String> {
    if dry_run() {
        crate::selftest_log::line("Trockenlauf: Bildschirm sperren");
        return Ok(());
    }
    unsafe { windows_sys_lock() }
}

unsafe fn windows_sys_lock() -> Result<(), String> {
    ::windows::Win32::System::Shutdown::LockWorkStation()
        .map_err(|e| format!("Sperren nicht möglich: {e}"))
}

fn power_dialog() -> Result<(), String> {
    if dry_run() {
        crate::selftest_log::line("Trockenlauf: Herunterfahren-Dialog");
        return Ok(());
    }
    keys::win_d()?;
    std::thread::sleep(Duration::from_millis(450));
    keys::alt_f4()
}

fn execute_command(command: &Command) -> Result<String, String> {
    let done = |label: String| -> Result<String, String> { Ok(label) };
    match command {
        Command::Home => {
            keys::win_d()?;
            done(command.describe(None))
        }
        Command::Back => {
            keys::alt_left()?;
            done(command.describe(None))
        }
        Command::Screenshot => {
            keys::win_shift_s()?;
            done(command.describe(None))
        }
        Command::LockScreen => {
            lock_screen()?;
            done(command.describe(None))
        }
        Command::PowerMenu => {
            power_dialog()?;
            done(command.describe(None))
        }
        Command::MusicPlay | Command::MusicPause => {
            // Windows kennt nur eine Wiedergabe-/Pause-Taste.
            keys::media_play_pause()?;
            done(command.describe(None))
        }
        Command::MusicNext => {
            keys::media_next()?;
            done(command.describe(None))
        }
        Command::MusicPrevious => {
            keys::media_previous()?;
            done(command.describe(None))
        }
        Command::VolumeUp => {
            keys::volume_up()?;
            done(command.describe(None))
        }
        Command::VolumeDown => {
            keys::volume_down()?;
            done(command.describe(None))
        }
        Command::NextWindow => {
            keys::alt_tab()?;
            done(command.describe(None))
        }
        Command::SwitchWindow(name) => {
            let list = fenster::list_windows();
            // Titel können Privates enthalten (Postfach, Dokumentname): nur auf Wunsch loggen.
            let with_titles = std::env::var("MURMEL_LOG_TITLES").is_ok_and(|v| v == "1");
            let entries: Vec<String> = list
                .iter()
                .map(|w| {
                    if with_titles {
                        format!("{}|{}|{}", w.process, w.class, w.title)
                    } else {
                        format!("{}|{}", w.process, w.class)
                    }
                })
                .collect();
            crate::selftest_log::line(&format!("Fenster: {entries:?}"));
            let index = pick_window(name, &list)
                .ok_or_else(|| format!("Kein Fenster „{name}“ gefunden"))?;
            fenster::bring_to_front(list[index].hwnd)?;
            done(command.describe(None))
        }
        Command::CloseApp(name) => {
            let foreground = fenster::foreground();
            let decision = close_target(name.as_deref(), foreground.as_ref(), std::process::id());
            crate::selftest_log::line(&format!("Vordergrund: {foreground:?} -> {decision:?}"));
            match decision {
                CloseDecision::Nothing => done(String::new()),
                CloseDecision::Close(hwnd) => {
                    fenster::close_window(hwnd)?;
                    done(command.describe(None))
                }
                CloseDecision::Minimize(hwnd) => {
                    fenster::minimize_window(hwnd)?;
                    done("Fenster minimiert".to_string())
                }
            }
        }
        _ => Err("Noch nicht umgesetzt".to_string()),
    }
}

impl CommandBackend for WindowsBackend {
    fn execute(
        &self,
        _app: &AppHandle,
        _settings: &MurmelSettings,
        command: &Command,
    ) -> Result<String, String> {
        if !supported_on_windows(command) {
            return Err("Das gibt es auf diesem Gerät nicht".to_string());
        }
        execute_command(command)
    }

    fn take_command_flag(&self, _app: &AppHandle) -> bool {
        false
    }

    fn send_feedback(&self, _app: &AppHandle, _settings: &MurmelSettings, _kind: &str, _text: &str) {
        // Blase, Töne und Stimme folgen in Aufgabe 8.
    }
}
