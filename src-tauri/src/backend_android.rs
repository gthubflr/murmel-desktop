//! Befehlsbausteine für Android: jeder Befehl geht über die Kotlin-Brücke.

use crate::android_bridge as bridge;
use crate::murmel_settings::MurmelSettings;
use crate::voice_commands::{mode_str, CommandBackend};
use murmel_logic::{best_app_match, Command, DateSpec, ScrollAmount, SettingsPage, Switch, TextAction};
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

    fn awaiting_choice(&self, app: &AppHandle) -> bool {
        bridge::act(app, "callPending", json!({})).is_ok()
    }

    fn send_feedback(&self, app: &AppHandle, s: &MurmelSettings, kind: &str, text: &str) {
        // „speak“: Ergebnisse, die der Nutzer ausdrücklich vorgelesen haben will (auch bei „Töne“).
        let (kind, mode) = if kind == "speak" { ("info", "voice") } else { (kind, mode_str(s.feedback)) };
        bridge::feedback(
            app,
            kind,
            text,
            mode,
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
    // Textbearbeitung im Feld mit Fokus (Kopieren, Löschen, Wörter löschen, Enter …).
    if let Some(action) = murmel_logic::text_action(command) {
        text_action(app, action)?;
        return ok(command.describe(None));
    }
    match command {
        Command::Scroll { down, amount } => {
            let amount = match amount {
                ScrollAmount::Small => "small",
                ScrollAmount::Normal => "normal",
                ScrollAmount::Large => "large",
                ScrollAmount::Edge => "edge",
            };
            bridge::act(app, "scroll", json!({ "down": down, "amount": amount }))?;
            ok(command.describe(None))
        }
        Command::ScrollPages { down, pages } => {
            // Eine „Seite“ ist ein großer Wisch; zwischen den Wischen eine Pause, bis der Inhalt steht.
            for index in 0..*pages {
                bridge::act(app, "scroll", json!({ "down": down, "amount": "large" }))?;
                if index + 1 < *pages {
                    std::thread::sleep(std::time::Duration::from_millis(450));
                }
            }
            ok(command.describe(None))
        }
        Command::Search { query, browser } => {
            // Eine Suchadresse im genannten Browser (oder im Standardbrowser).
            let url = Command::OpenUrl { url: murmel_logic::search_url(query), app: browser.clone() };
            execute(app, settings, &url, apps)?;
            ok(command.describe(None))
        }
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
        Command::VolumeSet { percent } => {
            bridge::act(app, "volumeSet", json!({ "percent": percent }))?;
            ok(command.describe(None))
        }
        Command::VolumeMax => {
            bridge::act(app, "volumeBy", json!({ "percent": 100 }))?;
            ok(command.describe(None))
        }
        Command::VolumeBy { percent } => {
            bridge::act(app, "volumeBy", json!({ "percent": percent }))?;
            ok(command.describe(None))
        }
        Command::Mute | Command::Unmute => {
            let message = bridge::act_message(app, "muteAll", json!({ "on": matches!(command, Command::Mute) }))?;
            ok(if message.is_empty() { command.describe(None) } else { message })
        }
        Command::SelfDestruct { authorized: false, .. } | Command::SelfDestructCancel { authorized: false } => {
            Err("Sicherheitsphrase fehlt".to_string())
        }
        Command::SelfDestruct { seconds, .. } => {
            bridge::act(app, "selfDestruct", json!({ "seconds": seconds }))?;
            ok(command.describe(None))
        }
        Command::SelfDestructCancel { .. } => {
            bridge::act(app, "selfDestructCancel", json!({}))?;
            ok(command.describe(None))
        }
        Command::AlarmSwitch { on, time, days } => {
            let (hour, minute) = time.map(|(h, m)| (h as i32, m as i32)).unwrap_or((-1, -1));
            let label = if days.is_empty() { String::new() } else { murmel_logic::days_label(days) };
            let message = bridge::act_message(
                app,
                "alarmSwitch",
                json!({ "on": on, "hour": hour, "minute": minute, "days": days, "label": label }),
            )?;
            ok(if message.is_empty() { command.describe(None) } else { message })
        }
        Command::Light { target, on } | Command::LightAuthorized { target, on } => {
            let authorized = matches!(command, Command::LightAuthorized { .. });
            let message = crate::lights::run(settings, target, *on, authorized, &|devices, on| {
                bridge::shelly(app, devices, on)
            })?;
            ok(message)
        }
        // „speichern“ und „abbrechen“ sind Tasten (Strg+S, Esc); hier gelten sie dem offenen Termin.
        Command::Keys { label, .. } if label == "Speichern" || label == "Esc" => {
            let save = label == "Speichern";
            bridge::act(app, "calendarFinish", json!({ "save": save }))?;
            ok(if save { "Termin gespeichert".into() } else { "Termin verworfen".into() })
        }
        Command::SwitchWindow(_)
        | Command::NextWindow
        | Command::Keys { .. }
        | Command::DeleteWords(_)
        | Command::DeleteNextWords(_)
        | Command::DeleteLine
        | Command::MoveCursor(_)
        | Command::ClearText
        | Command::CustomKeys(_)
        | Command::StartMenu
        | Command::StartSearch(_)
        | Command::AlarmDeleteAll
        | Command::ScheduleClear => {
            Err("Das gibt es auf diesem Gerät nicht".to_string())
        }
        Command::CalendarOpen => {
            bridge::act(app, "calendarOpen", json!({}))?;
            ok(command.describe(None))
        }
        Command::CalendarEvent { title, date, hour, minute, duration_min, app: calendar } => {
            let (kind, value, month) = match date {
                DateSpec::None => ("none", 0, 0),
                DateSpec::Today => ("today", 0, 0),
                DateSpec::Tomorrow => ("tomorrow", 0, 0),
                DateSpec::DayAfterTomorrow => ("dayAfter", 0, 0),
                DateSpec::Weekday(day) => ("weekday", *day as u32, 0),
                DateSpec::Date { day, month } => ("date", *day as u32, *month as u32),
            };
            let mut pkg = String::new();
            if let Some(name) = calendar {
                if apps.is_none() {
                    *apps = Some(bridge::list_apps(app)?);
                }
                let entries = apps.as_deref().unwrap_or(&[]);
                let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();
                pkg = best_app_match(name, &labels)
                    .map(|i| entries[i].pkg.clone())
                    .ok_or_else(|| format!("App „{name}“ nicht gefunden"))?;
            }
            bridge::act(
                app,
                "calendarEvent",
                json!({
                    "title": title, "kind": kind, "value": value, "month": month,
                    "hour": hour, "minute": minute, "durationMin": duration_min, "pkg": pkg
                }),
            )?;
            ok(command.describe(None))
        }
        Command::CalendarSearch { query, read_aloud, app: calendar } => {
            let mut pkg = String::new();
            if let Some(name) = calendar {
                if apps.is_none() {
                    *apps = Some(bridge::list_apps(app)?);
                }
                let entries = apps.as_deref().unwrap_or(&[]);
                let labels: Vec<String> = entries.iter().map(|e| e.label.clone()).collect();
                pkg = best_app_match(name, &labels)
                    .map(|i| entries[i].pkg.clone())
                    .ok_or_else(|| format!("App „{name}“ nicht gefunden"))?;
            }
            bridge::act_message(
                app,
                "calendarSearch",
                json!({ "query": query, "readAloud": read_aloud, "pkg": pkg, "readCount": settings.calendar_read_count }),
            )
        }
        Command::CalendarDay { date } => {
            let (kind, value, month) = match date {
                DateSpec::None | DateSpec::Today => ("today", 0, 0),
                DateSpec::Tomorrow => ("tomorrow", 0, 0),
                DateSpec::DayAfterTomorrow => ("dayAfter", 0, 0),
                DateSpec::Weekday(day) => ("weekday", *day as u32, 0),
                DateSpec::Date { day, month } => ("date", *day as u32, *month as u32),
            };
            bridge::act_message(
                app,
                "calendarDay",
                json!({ "kind": kind, "value": value, "month": month, "readCount": settings.calendar_read_count }),
            )
        }
        Command::StopSpeech => {
            bridge::act(app, "stopSpeech", json!({}))?;
            crate::speech_state::clear();
            ok(String::new())
        }
        Command::CalendarSave => {
            bridge::act(app, "calendarFinish", json!({ "save": true }))?;
            ok(command.describe(None))
        }
        Command::CalendarCancel => {
            bridge::act(app, "calendarFinish", json!({ "save": false }))?;
            ok(command.describe(None))
        }
        Command::Call(name) => bridge::act_message(app, "call", json!({ "name": name })),
        Command::CallChoice(n) => bridge::act_message(app, "callChoice", json!({ "n": n })),
        Command::NextAlarm => bridge::act_message(app, "nextAlarm", json!({})),
        Command::ShowAlarms => {
            bridge::act(app, "showAlarms", json!({}))?;
            ok(command.describe(None))
        }
        Command::Alarm { .. } | Command::AlarmDay { .. } | Command::AlarmDays { .. } => ensure_alarm(app, command)?,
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
        // Direkt nach dem Vorlesen meint „Stopp“ das Vorlesen, nicht die Musik.
        Command::MusicPause if crate::speech_state::long_speech_recent() => {
            bridge::act(app, "stopSpeech", json!({}))?;
            crate::speech_state::clear();
            ok(String::new())
        }
        Command::MusicPause => media(app, command, "pause"),
        Command::MusicEdge { last } => {
            // Über die Wiedergabeliste des Players (Benachrichtigungszugriff); Tasten würden bei
            // eingeschalteter Wiederholung über den Rand hinaus weiterlaufen.
            bridge::act(app, "media", json!({ "action": if *last { "last" } else { "first" } }))?;
            Ok(command.describe(None))
        }
        Command::MusicSkip { .. } => {
            // Mehrere Lieder: Medientaste „Nächstes/Vorheriges“ mehrmals mit kurzer Pause.
            let (forward, presses) = command.music_plan().unwrap_or((true, 0));
            let gap = std::time::Duration::from_millis(300);
            for index in 0..presses {
                media(app, command, if forward { "next" } else { "previous" })?;
                if index + 1 < presses {
                    std::thread::sleep(gap);
                }
            }
            Ok(command.describe(None))
        }
        Command::MusicNext => media(app, command, "next"),
        Command::MusicPrevious => media(app, command, "previous"),
        Command::VolumeUp => volume(app, command, "up"),
        Command::VolumeDown => volume(app, command, "down"),
        Command::Timer { seconds } => {
            bridge::act(app, "timer", json!({ "seconds": seconds }))?;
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

/// Führt eine Textaktion im Eingabefeld mit Fokus aus.
fn text_action(app: &AppHandle, action: TextAction) -> Result<(), String> {
    let name = match action {
        TextAction::Copy => Some("copy"),
        TextAction::Cut => Some("cut"),
        TextAction::Paste => Some("paste"),
        TextAction::Enter => Some("enter"),
        _ => None,
    };
    if let Some(name) = name {
        return bridge::act(app, "fieldAction", json!({ "action": name }));
    }
    let state = bridge::field_state(app)?;
    let edit = murmel_logic::edit_text(action, &state.text, state.start, state.end)
        .ok_or_else(|| "Das geht in diesem Feld nicht".to_string())?;
    bridge::set_field(app, &edit.text, edit.start, edit.end)?;
    // Android übernimmt Text und Auswahl asynchron. Folgt gleich der nächste Befehl („alles
    // markieren und Backspace“), muss er die neue Auswahl schon sehen.
    std::thread::sleep(std::time::Duration::from_millis(250));
    Ok(())
}

/// Stellt einen Wecker, nachdem die Uhr-App nach einem gleichen durchsucht wurde (siehe `alarmEnsure`).
fn ensure_alarm(app: &AppHandle, command: &Command) -> Result<String, String> {
    let (hour, minute, days): (u8, u8, Vec<u8>) = match command {
        Command::Alarm { hour, minute } => (*hour, *minute, Vec::new()),
        Command::AlarmDay { hour, minute, weekday } => (*hour, *minute, vec![*weekday]),
        Command::AlarmDays { hour, minute, days } => (*hour, *minute, days.clone()),
        _ => return Err("kein Wecker".to_string()),
    };
    let label = if days.is_empty() { String::new() } else { murmel_logic::days_label(&days) };
    let message = bridge::act_message(
        app,
        "alarmEnsure",
        json!({ "hour": hour, "minute": minute, "days": days, "label": label }),
    )?;
    Ok(if message.is_empty() { command.describe(None) } else { message })
}
