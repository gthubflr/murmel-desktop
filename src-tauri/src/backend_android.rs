//! Befehlsbausteine für Android: jeder Befehl geht über die Kotlin-Brücke.

use crate::android_bridge as bridge;
use crate::murmel_settings::MurmelSettings;
use crate::voice_commands::{mode_str, CommandBackend};
use murmel_logic::{best_app_match, match_devices, Command, SettingsPage, Switch};
use serde_json::json;
use tauri::AppHandle;

pub struct AndroidBackend;

impl CommandBackend for AndroidBackend {
    fn execute(
        &self,
        app: &AppHandle,
        settings: &MurmelSettings,
        command: &Command,
    ) -> Result<String, String> {
        let mut apps = None;
        execute(app, settings, command, &mut apps)
    }

    fn take_command_flag(&self, app: &AppHandle) -> bool {
        bridge::take_command_flag(app)
    }

    fn send_feedback(&self, app: &AppHandle, s: &MurmelSettings, kind: &str, text: &str) {
        bridge::feedback(
            app,
            kind,
            text,
            mode_str(s.feedback),
            s.vibrate,
            s.speech_rate,
            s.speech_pitch,
        );
    }
}

/// Führt einen Befehl aus. `Ok(Beschriftung)` oder `Err(Grund)`.
fn execute(
    app: &AppHandle,
    settings: &MurmelSettings,
    command: &Command,
    apps: &mut Option<Vec<bridge::AppEntry>>,
) -> Result<String, String> {
    let ok = |label: String| -> Result<String, String> { Ok(label) };
    match command {
        Command::OpenApp(name) => {
            if apps.is_none() {
                *apps = Some(bridge::list_apps(app)?);
            }
            let entries = apps.as_deref().unwrap_or(&[]);
            let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();
            let entry = best_app_match(name, &labels)
                .map(|i| &entries[i])
                .ok_or_else(|| format!("App „{name}“ nicht gefunden"))?;
            bridge::act(app, "launchApp", json!({ "pkg": entry.pkg }))?;
            ok(command.describe(Some(&entry.label)))
        }
        Command::CloseApp(name) => {
            // Nur schließen (= Startseite), wenn die gemeinte App gerade vorne ist.
            let front = bridge::foreground_app(app).unwrap_or_default();
            if front.is_empty() || front == "app.murmel" {
                return Ok(String::new());
            }
            let matches = match name {
                None => true,
                Some(name) => {
                    if apps.is_none() {
                        *apps = Some(bridge::list_apps(app)?);
                    }
                    let entries = apps.as_deref().unwrap_or(&[]);
                    let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();
                    best_app_match(name, &labels).is_some_and(|i| entries[i].pkg == front)
                }
            };
            if !matches {
                return Ok(String::new());
            }
            global(app, command, "home")
        }
        Command::TimerStop { delete } => {
            // Über die Bedienungshilfe: die Uhr-App nimmt diese Aufträge sonst nicht an.
            let action = if *delete { "delete" } else { "pause" };
            bridge::act(app, "clockTimer", json!({ "action": action }))?;
            ok(if *delete { "Timer gelöscht".into() } else { "Timer pausiert".into() })
        }
        Command::TimerResume => {
            bridge::act(app, "clockTimer", json!({ "action": "resume" }))?;
            ok(command.describe(None))
        }
        Command::TimerDeleteAll => {
            bridge::act(app, "clockTimer", json!({ "action": "deleteAll" }))?;
            ok(command.describe(None))
        }
        Command::AlarmStop { delete } => {
            bridge::act(app, "stopClock", json!({ "what": "alarm", "delete": delete }))?;
            ok(command.describe(None))
        }
        Command::Light { target, on } => {
            let names: Vec<String> = settings.shellys.iter().map(|d| d.name.clone()).collect();
            let matched = match_devices(target, &names);
            if matched.is_empty() {
                return Err(if names.is_empty() {
                    "Keine Lichter eingetragen".to_string()
                } else {
                    format!("Welches Licht? (gehört: {target})")
                });
            }
            let devices: Vec<(String, String)> = matched
                .iter()
                .map(|&i| (settings.shellys[i].id.clone(), settings.shellys[i].password.clone()))
                .collect();
            let failed = bridge::shelly(app, &devices, *on)?;
            if !failed.is_empty() {
                let unreachable: Vec<&str> = matched
                    .iter()
                    .map(|&i| &settings.shellys[i])
                    .filter(|d| failed.contains(&d.id))
                    .map(|d| d.name.as_str())
                    .collect();
                return Err(format!("{} nicht erreichbar", unreachable.join(", ")));
            }
            let state = if *on { "an" } else { "aus" };
            ok(if matched.len() == 1 {
                format!("{} {state}", names[matched[0]])
            } else {
                format!("{} Lichter {state}", matched.len())
            })
        }
        Command::SwitchWindow(_)
        | Command::NextWindow
        | Command::Keys { .. }
        | Command::CustomKeys(_)
        | Command::Scroll { .. }
        | Command::Search { .. }
        | Command::ClearText
        | Command::StartMenu
        | Command::StartSearch(_)
        | Command::AlarmDeleteAll
        | Command::ScheduleClear => {
            Err("Das gibt es auf diesem Gerät nicht".to_string())
        }
        Command::NextAlarm => bridge::act_message(app, "nextAlarm", json!({})),
        Command::ShowAlarms => {
            bridge::act(app, "showAlarms", json!({}))?;
            ok(command.describe(None))
        }
        Command::AlarmDay { hour, minute, weekday } => {
            bridge::act(
                app,
                "alarm",
                json!({ "hour": hour, "minute": minute, "weekday": weekday }),
            )?;
            ok(command.describe(None))
        }
        Command::OpenUrl { url, app: browser } => {
            let mut pkg = String::new();
            if let Some(name) = browser {
                if apps.is_none() {
                    *apps = Some(bridge::list_apps(app)?);
                }
                let entries = apps.as_deref().unwrap_or(&[]);
                let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();
                pkg = best_app_match(name, &labels)
                    .map(|i| entries[i].pkg.clone())
                    .ok_or_else(|| format!("App „{name}“ nicht gefunden"))?;
            }
            bridge::act(app, "openUrl", json!({ "url": url, "pkg": pkg }))?;
            ok(command.describe(None))
        }
        Command::Home => global(app, command, "home"),
        Command::Back => global(app, command, "back"),
        Command::LockScreen => global(app, command, "lock"),
        Command::Screenshot => global(app, command, "screenshot"),
        Command::PowerMenu => global(app, command, "power"),
        Command::Torch(switch) => {
            let mode = match switch {
                Switch::On => "on",
                Switch::Off => "off",
                Switch::Toggle => "toggle",
            };
            bridge::act(app, "torch", json!({ "mode": mode }))?;
            ok(command.describe(None))
        }
        Command::MusicPlay => media(app, command, "play"),
        Command::MusicPause => media(app, command, "pause"),
        Command::MusicNext => media(app, command, "next"),
        Command::MusicPrevious => media(app, command, "previous"),
        Command::VolumeUp => volume(app, command, "up"),
        Command::VolumeDown => volume(app, command, "down"),
        Command::Timer { seconds } => {
            bridge::act(app, "timer", json!({ "seconds": seconds }))?;
            ok(command.describe(None))
        }
        Command::Alarm { hour, minute } => {
            bridge::act(app, "alarm", json!({ "hour": hour, "minute": minute }))?;
            ok(command.describe(None))
        }
        Command::SettingsTopic { .. } => {
            // Windows-Seiten gibt es hier nicht: die allgemeinen Einstellungen öffnen.
            bridge::act(app, "openSettings", json!({ "page": "general" }))?;
            ok("Einstellungen".to_string())
        }
        Command::OpenSettings(page) => {
            let page = match page {
                SettingsPage::General => "general",
                SettingsPage::Wifi => "wifi",
                SettingsPage::Bluetooth => "bluetooth",
            };
            bridge::act(app, "openSettings", json!({ "page": page }))?;
            ok(command.describe(None))
        }
    }
}

fn global(app: &AppHandle, command: &Command, action: &str) -> Result<String, String> {
    bridge::act(app, "global", json!({ "action": action }))?;
    Ok(command.describe(None))
}

fn media(app: &AppHandle, command: &Command, action: &str) -> Result<String, String> {
    bridge::act(app, "media", json!({ "action": action }))?;
    Ok(command.describe(None))
}

fn volume(app: &AppHandle, command: &Command, direction: &str) -> Result<String, String> {
    bridge::act(app, "volume", json!({ "direction": direction }))?;
    Ok(command.describe(None))
}
