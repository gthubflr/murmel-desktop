//! Befehlsausführung unter Windows 11.

use super::{fenster, feedback, keys, launch};
use crate::timers;
use crate::murmel_settings::MurmelSettings;
use crate::voice_commands::CommandBackend;
use murmel_logic::{
    browser_command, close_target, pick_launch, pick_window, settings_uri, supported_on_windows,
    CloseDecision, Command, LaunchEntry,
};
use std::time::Duration;
use tauri::AppHandle;

pub struct WindowsBackend;

/// Trockenlauf: bei `MURMEL_DRY_RUN=1` werden Sperren und Herunterfahren-Dialog nur gemeldet.
fn dry_run() -> bool {
    crate::selftest_log::test_env("MURMEL_DRY_RUN").is_some_and(|v| v == "1")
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
    // Win+D schaltet um: war der Desktop schon sichtbar, kämen die Fenster zurück und Alt+F4
    // würde eine App schließen. Deshalb nur senden, wenn danach wirklich der Desktop vorn ist.
    if !murmel_logic::ready_for_power_dialog(fenster::foreground().as_ref()) {
        keys::win_d()?;
        std::thread::sleep(Duration::from_millis(450));
    }
    if !murmel_logic::ready_for_power_dialog(fenster::foreground().as_ref()) {
        return Err("Der Desktop ist nicht vorn, Herunterfahren nicht geöffnet".into());
    }
    keys::alt_f4()
}

fn execute_command(settings: &MurmelSettings, command: &Command) -> Result<String, String> {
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
            let with_titles = crate::selftest_log::test_env("MURMEL_LOG_TITLES").is_some_and(|v| v == "1");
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
        Command::OpenApp(name) => {
            let links: Vec<LaunchEntry> = settings
                .links
                .iter()
                .map(|l| LaunchEntry { label: l.name.clone(), target: l.target.clone() })
                .collect();
            let entry = pick_launch(name, &links, &launch::installed_apps())
                .ok_or_else(|| format!("App „{name}“ nicht gefunden"))?;
            launch::open(&entry.target, None)?;
            done(command.describe(Some(&entry.label)))
        }
        Command::Timer { seconds } => {
            timers::set_timer(*seconds);
            done(command.describe(None))
        }
        Command::Alarm { hour, minute } => {
            timers::set_alarm(*hour, *minute, None);
            done(command.describe(None))
        }
        Command::AlarmDay { hour, minute, weekday } => {
            timers::set_alarm(*hour, *minute, Some(*weekday));
            done(command.describe(None))
        }
        Command::TimerStop { delete: false } => {
            if timers::stop_ringing() {
                return done("Klingeln gestoppt".to_string());
            }
            timers::pause_timer()?;
            done("Timer pausiert".to_string())
        }
        Command::TimerStop { delete: true } => {
            timers::stop_ringing();
            timers::delete_timer()?;
            done("Timer gelöscht".to_string())
        }
        Command::TimerResume => {
            timers::resume_timer()?;
            done(command.describe(None))
        }
        Command::TimerDeleteAll => {
            timers::stop_ringing();
            timers::delete_all_timers();
            done(command.describe(None))
        }
        Command::AlarmStop { delete } => {
            if timers::stop_ringing() {
                return done("Klingeln gestoppt".to_string());
            }
            timers::delete_alarm()?;
            done(if *delete { "Wecker gelöscht".to_string() } else { "Wecker aus".to_string() })
        }
        Command::NextAlarm => done(timers::next_alarm_text()),
        Command::ShowAlarms => done(timers::summary_text()),
        Command::Light { target, on } => crate::shelly::run_light(settings, target, *on),
        Command::OpenSettings(page) => {
            launch::open(settings_uri(*page), None)?;
            done(command.describe(None))
        }
        Command::OpenUrl { url, app } => {
            match app {
                None => launch::open(url, None)?,
                Some(name) => {
                    let program = browser_command(name)
                        .ok_or_else(|| format!("Browser „{name}“ nicht bekannt"))?;
                    launch::open(program, Some(url))?;
                }
            }
            done(command.describe(None))
        }
        _ => Err("Noch nicht umgesetzt".to_string()),
    }
}

impl CommandBackend for WindowsBackend {
    fn execute(
        &self,
        _app: &AppHandle,
        settings: &MurmelSettings,
        command: &Command,
    ) -> Result<String, String> {
        if !supported_on_windows(command) {
            return Err("Das gibt es auf diesem Gerät nicht".to_string());
        }
        execute_command(settings, command)
    }

    fn take_command_flag(&self, _app: &AppHandle) -> bool {
        crate::voice_commands::take_command_mode()
    }

    fn send_feedback(&self, app: &AppHandle, settings: &MurmelSettings, kind: &str, text: &str) {
        feedback::show(app, settings, kind, text);
    }
}
