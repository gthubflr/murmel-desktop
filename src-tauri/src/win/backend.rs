//! Befehlsausführung unter Windows 11.

use super::{fenster, feedback, keys, launch, self_destruct, thunderbird, volume};
use crate::timers;
use crate::murmel_settings::MurmelSettings;
use crate::voice_commands::CommandBackend;
use murmel_logic::{
    browser_command, close_target, pick_launch, pick_window, settings_uri, supported_on_windows,
    CloseDecision, Command, Key, KeyCombo, LaunchEntry, ScrollAmount, TextNav,
};
use std::time::Duration;
use tauri::AppHandle;

pub struct WindowsBackend;

/// Trockenlauf: bei `MURMEL_DRY_RUN=1` werden Sperren und Herunterfahren-Dialog nur gemeldet.
fn dry_run() -> bool {
    crate::selftest_log::test_env("MURMEL_DRY_RUN").is_some_and(|v| v == "1")
}

/// Womit das Vordergrundfenster zur ersten oder letzten Seite springt.
enum EdgeMode {
    /// Impress im Bearbeiten: Esc (verlässt Textbearbeitung), dann Pos1/Ende springt zur ersten/letzten Folie.
    /// Strg+Pos1/Ende wechselt dort nie die Folie, es markiert nur Objekte.
    ImpressEditor,
    /// Laufende Bildschirmpräsentation: Pos1/Ende, kein Esc (das würde die Präsentation beenden).
    SlideShow,
    /// PowerPoint: „Bild hoch/runter“ bis zum Rand.
    PowerPoint,
    /// Alles andere: Strg+Pos1/Strg+Ende und zur Sicherheit ein langes Mausrad-Drehen.
    Generic,
}

fn edge_mode() -> EdgeMode {
    let Some(w) = fenster::foreground() else { return EdgeMode::Generic };
    let title = w.title.to_lowercase();
    let process = w.process.to_lowercase();
    if process == "powerpnt.exe" {
        return if title.contains("bildschirmpräsentation") || title.contains("slide show") {
            EdgeMode::SlideShow
        } else {
            EdgeMode::PowerPoint
        };
    }
    if w.class == "SALTMPSUBFRAME" || title.starts_with("präsentieren") || title.starts_with("presenting") {
        return EdgeMode::SlideShow;
    }
    if title.contains("impress") {
        return EdgeMode::ImpressEditor;
    }
    EdgeMode::Generic
}

/// „Ganz nach oben/unten“, je nach Programm.
fn scroll_to_edge(down: bool) -> Result<(), String> {
    let edge_key = if down { Key::End } else { Key::Home };
    match edge_mode() {
        EdgeMode::ImpressEditor => {
            keys::send_combo(&KeyCombo::key(Key::Escape))?;
            std::thread::sleep(Duration::from_millis(120));
            keys::send_combo(&KeyCombo::key(edge_key))
        }
        EdgeMode::SlideShow => keys::send_combo(&KeyCombo::key(edge_key)),
        EdgeMode::PowerPoint => keys::page(down, 400, 6),
        EdgeMode::Generic => {
            keys::send_combo(&KeyCombo::ctrl(edge_key))?;
            std::thread::sleep(Duration::from_millis(150));
            keys::scroll_foreground(down, 60)
        }
    }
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

/// Das eigene Tastenkürzel zu einem gesprochenen Namen (Einstellungen → Sprachbefehle).
fn custom_keys(settings: &MurmelSettings, spoken: &str) -> Option<KeyCombo> {
    let names: Vec<String> = settings.key_links.iter().map(|l| l.name.clone()).collect();
    let index = murmel_logic::best_app_match(spoken, &names)?;
    murmel_logic::parse_combo(&settings.key_links[index].target)
}

/// Sucht im Browser: Fenster nach vorn, Adressleiste (Strg+L), Suchbegriff tippen, Enter.
/// Läuft der Browser nicht, öffnet Murmel eine Suchadresse.
fn search(query: &str, browser: Option<&str>) -> Result<(), String> {
    const BROWSER_PROCESSES: &[&str] = &["firefox.exe", "chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe"];
    let list = fenster::list_windows();
    let target = match browser {
        Some(name) => pick_window(name, &list).map(|i| list[i].hwnd),
        None => fenster::foreground()
            .filter(|w| BROWSER_PROCESSES.contains(&w.process.to_lowercase().as_str()))
            .map(|w| w.hwnd),
    };
    let Some(hwnd) = target else {
        let url = murmel_logic::search_url(query);
        return match browser {
            None => launch::open(&url, None),
            Some(name) => {
                let program = browser_command(name).ok_or_else(|| format!("Browser „{name}“ nicht bekannt"))?;
                launch::open(program, Some(&url))
            }
        };
    };
    fenster::bring_to_front(hwnd)?;
    std::thread::sleep(Duration::from_millis(350));
    if fenster::foreground().map(|w| w.hwnd) != Some(hwnd) {
        return Err("Das Browserfenster ließ sich nicht nach vorn holen".to_string());
    }
    keys::send_combo(&KeyCombo::ctrl(Key::Letter('l')))?;
    std::thread::sleep(Duration::from_millis(200));
    keys::type_text(query)?;
    std::thread::sleep(Duration::from_millis(250));
    // Browser hängen beim Tippen eine Autovervollständigung an (etwa eine Webadresse, die mit dem
    // Suchbegriff beginnt). Entf entfernt sie, damit Enter wirklich nach dem Begriff sucht.
    keys::send_combo(&KeyCombo::key(Key::Delete))?;
    std::thread::sleep(Duration::from_millis(100));
    keys::send_combo(&KeyCombo::key(Key::Enter))
}

fn execute_command(app: &AppHandle, settings: &MurmelSettings, command: &Command) -> Result<String, String> {
    let done = |label: String| -> Result<String, String> { Ok(label) };
    match command {
        Command::Home => {
            if dry_run() {
                crate::selftest_log::line("Trockenlauf: Desktop zeigen");
            } else {
                keys::win_d()?;
            }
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
        // „stopp“ beendet zuerst ein klingelndes Timer-/Weckersignal, sonst pausiert es die Musik.
        Command::MusicPause if timers::stop_ringing() => done("Klingeln gestoppt".to_string()),
        // Direkt nach dem Vorlesen meint „Stopp“ das Vorlesen, nicht die Musik.
        Command::MusicPause if crate::speech_state::long_speech_recent() => {
            crate::audio_feedback::stop_speech();
            crate::speech_state::clear();
            done(String::new())
        }
        Command::MusicPlay | Command::MusicPause => {
            // Windows kennt nur eine Wiedergabe-/Pause-Taste.
            keys::media_play_pause()?;
            done(command.describe(None))
        }
        Command::MusicEdge { .. } => Err(
            "Zum ersten oder letzten Lied geht unter Windows nicht: der Player stellt dafür keine Schnittstelle bereit."
                .to_string(),
        ),
        Command::MusicSkip { .. } => {
            // Mehrere Lieder: Taste „Nächstes/Vorheriges“ mehrmals mit kurzer Pause (Player brauchen sie).
            let (forward, presses) = command.music_plan().unwrap_or((true, 0));
            let gap = Duration::from_millis(300);
            for index in 0..presses {
                if forward {
                    keys::media_next()?;
                } else {
                    keys::media_previous()?;
                }
                if index + 1 < presses {
                    std::thread::sleep(gap);
                }
            }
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
        Command::Keys { combo, label } => {
            keys::send_combo(combo)?;
            done(label.clone())
        }
        Command::StartMenu => {
            if dry_run() {
                crate::selftest_log::line("Trockenlauf: Startmenü");
            } else {
                keys::win_tap()?;
            }
            done(command.describe(None))
        }
        Command::StartSearch(query) => {
            if dry_run() {
                crate::selftest_log::line(&format!("Trockenlauf: Startmenü-Suche {query}"));
            } else {
                keys::win_tap()?;
                // Das Startmenü braucht einen Moment, bis es Eingaben annimmt.
                std::thread::sleep(Duration::from_millis(800));
                keys::type_text(query)?;
            }
            done(command.describe(None))
        }
        Command::AlarmSwitch { on, time, days } => {
            let what = match (time, days.is_empty()) {
                (Some((h, m)), true) => format!("um {h:02}:{m:02}"),
                (Some((h, m)), false) => format!("um {h:02}:{m:02} {}", murmel_logic::days_label(days)),
                (None, false) => murmel_logic::days_label(days),
                (None, true) => String::new(),
            };
            let found = timers::count_alarms(*time, days);
            if found == 0 {
                return Err(format!("Kein Wecker {what} vorhanden").replace("  ", " "));
            }
            if *on {
                // Wecker dieses Programms sind immer scharf: es gibt nichts einzuschalten.
                done(format!("Wecker {what} ist schon an").replace("  ", " "))
            } else {
                let n = timers::delete_alarms(*time, days);
                done(format!("{n} Wecker {what} ausgeschaltet (gelöscht)").replace("  ", " "))
            }
        }
        Command::VolumeSet { percent } => {
            if dry_run() {
                crate::selftest_log::line(&format!("Trockenlauf: Lautstärke auf {percent} %"));
            } else {
                volume::set_percent(*percent)?;
            }
            done(command.describe(None))
        }
        Command::VolumeMax => {
            if dry_run() {
                crate::selftest_log::line("Trockenlauf: Lautstärke maximal");
            } else {
                volume::maximum()?;
            }
            done(command.describe(None))
        }
        Command::VolumeBy { percent } => {
            if dry_run() {
                crate::selftest_log::line(&format!("Trockenlauf: Lautstärke {percent:+} %"));
            } else {
                volume::change(*percent)?;
            }
            done(command.describe(None))
        }
        Command::Mute => {
            if dry_run() {
                crate::selftest_log::line("Trockenlauf: Ton stumm");
            } else {
                volume::mute()?;
            }
            done(command.describe(None))
        }
        Command::Unmute => {
            if dry_run() {
                crate::selftest_log::line("Trockenlauf: Ton wieder an");
            } else {
                volume::unmute()?;
            }
            done(command.describe(None))
        }
        Command::SelfDestruct { authorized: false, .. } | Command::SelfDestructCancel { authorized: false } => {
            Err("Sicherheitsphrase fehlt".to_string())
        }
        Command::SelfDestruct { seconds, .. } => {
            self_destruct::start(app, *seconds);
            done(command.describe(None))
        }
        Command::SelfDestructCancel { .. } => {
            if self_destruct::cancel(app) {
                done(command.describe(None))
            } else {
                Err("Es läuft keine Selbstzerstörung".to_string())
            }
        }
        Command::AlarmDeleteAll => {
            timers::stop_ringing();
            let count = timers::delete_all_alarms();
            done(if count == 0 { "Kein Wecker gestellt".to_string() } else { command.describe(None) })
        }
        Command::ScheduleClear => {
            let count = timers::clear_all();
            done(if count == 0 { "Keine Timer oder Wecker".to_string() } else { command.describe(None) })
        }
        Command::MoveCursor(nav) => {
            match nav {
                TextNav::TextStart => keys::send_combo(&KeyCombo::ctrl(Key::Home))?,
                TextNav::TextEnd => keys::send_combo(&KeyCombo::ctrl(Key::End))?,
                TextNav::LineStart => keys::send_combo(&KeyCombo::key(Key::Home))?,
                TextNav::LineEnd => keys::send_combo(&KeyCombo::key(Key::End))?,
                TextNav::Chars(n) => {
                    let key = if *n < 0 { Key::Left } else { Key::Right };
                    for _ in 0..n.unsigned_abs() {
                        keys::send_combo(&KeyCombo::key(key))?;
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            }
            done(command.describe(None))
        }
        Command::DeleteLine => {
            // Zeilenanfang, bis zum Anfang der nächsten Zeile markieren, löschen: samt Umbruch.
            keys::send_combo(&KeyCombo::key(Key::Home))?;
            std::thread::sleep(Duration::from_millis(40));
            keys::send_combo(&KeyCombo::new(false, true, false, Key::Down))?;
            std::thread::sleep(Duration::from_millis(40));
            keys::send_combo(&KeyCombo::key(Key::Delete))?;
            done(command.describe(None))
        }
        Command::DeleteNextWords(count) => {
            for _ in 0..*count {
                keys::send_combo(&KeyCombo::new(true, false, false, Key::Delete))?;
                std::thread::sleep(Duration::from_millis(30));
            }
            done(command.describe(None))
        }
        Command::DeleteWords(count) => {
            for _ in 0..*count {
                keys::send_combo(&KeyCombo::ctrl(Key::Backspace))?;
                std::thread::sleep(Duration::from_millis(30));
            }
            done(command.describe(None))
        }
        Command::ClearText => {
            keys::send_combo(&KeyCombo::ctrl(Key::Letter('a')))?;
            std::thread::sleep(Duration::from_millis(80));
            keys::send_combo(&KeyCombo::key(Key::Delete))?;
            done(command.describe(None))
        }
        Command::SettingsTopic { uri, .. } => {
            launch::open(uri, None)?;
            done(command.describe(None))
        }
        Command::CustomKeys(name) => {
            let combo = custom_keys(settings, name)
                .ok_or_else(|| format!("Kein Tastenkürzel „{name}“"))?;
            keys::send_combo(&combo)?;
            done(name.clone())
        }
        Command::Scroll { down, amount } => {
            match amount {
                ScrollAmount::Edge => scroll_to_edge(*down)?,
                ScrollAmount::Small => keys::scroll_foreground(*down, 2)?,
                ScrollAmount::Normal => keys::scroll_foreground(*down, 5)?,
                ScrollAmount::Large => keys::scroll_foreground(*down, 12)?,
            }
            done(command.describe(None))
        }
        Command::ScrollPages { down, pages } => {
            keys::page(*down, *pages, 120)?;
            done(command.describe(None))
        }
        Command::Search { query, browser } => {
            search(query, browser.as_deref())?;
            done(command.describe(None))
        }
        Command::OpenApp(name) if custom_keys(settings, name).is_some() => {
            let combo = custom_keys(settings, name).unwrap_or(KeyCombo::key(Key::Enter));
            keys::send_combo(&combo)?;
            done(name.clone())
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
        Command::Alarm { hour, minute } => alarm_created(command, *hour, *minute, &[]),
        Command::AlarmDay { hour, minute, weekday } => alarm_created(command, *hour, *minute, &[*weekday]),
        Command::AlarmDays { hour, minute, days } => alarm_created(command, *hour, *minute, days),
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
        Command::Light { target, on } => crate::shelly::run_light(settings, target, *on, false),
        Command::LightAuthorized { target, on } => crate::shelly::run_light(settings, target, *on, true),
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
        Command::CalendarOpen => {
            thunderbird::open_calendar()?;
            done(command.describe(None))
        }
        Command::CalendarSearch { query, read_aloud, .. } => {
            thunderbird::search(query, *read_aloud, settings.calendar_read_count as usize)
        }
        Command::CalendarDay { date } => thunderbird::day(*date, settings.calendar_read_count as usize),
        Command::StopSpeech => {
            crate::audio_feedback::stop_speech();
            crate::speech_state::clear();
            done(String::new())
        }
        Command::CalendarEvent { title, date, hour, minute, duration_min, .. } => {
            let now = chrono::Local::now();
            let now_local = now.timestamp() + i64::from(now.offset().local_minus_utc());
            let start = murmel_logic::calendar_db::resolve_start(*date, *hour, *minute, now_local);
            thunderbird::new_event(title, start, *duration_min)
        }
        Command::CalendarSave => {
            thunderbird::save_event()?;
            done(command.describe(None))
        }
        Command::CalendarCancel => {
            thunderbird::cancel_event()?;
            done(command.describe(None))
        }
        _ => Err("Noch nicht umgesetzt".to_string()),
    }
}

impl CommandBackend for WindowsBackend {
    fn execute(
        &self,
        app: &AppHandle,
        settings: &MurmelSettings,
        command: &Command,
    ) -> Result<String, String> {
        if !supported_on_windows(command) {
            return Err("Das gibt es auf diesem Gerät nicht".to_string());
        }
        execute_command(app, settings, command)
    }

    fn take_command_flag(&self, _app: &AppHandle) -> bool {
        crate::voice_commands::take_command_mode()
    }

    fn send_feedback(&self, app: &AppHandle, settings: &MurmelSettings, kind: &str, text: &str) {
        feedback::show(app, settings, kind, text);
    }
}

/// Stellt den Wecker (je Tag einer), wenn es ihn nicht schon gibt, und meldet, was passiert ist.
fn alarm_created(command: &Command, hour: u8, minute: u8, days: &[u8]) -> Result<String, String> {
    let (created, existing) = timers::ensure_alarms(hour, minute, days);
    if created == 0 {
        let label = if days.is_empty() { String::new() } else { format!(" {}", murmel_logic::days_label(days)) };
        return Ok(format!("Wecker {hour:02}:{minute:02}{label} gibt es schon und ist an"));
    }
    if existing == 0 {
        return Ok(command.describe(None));
    }
    Ok(format!("{} ({existing} Tage gab es schon)", command.describe(None)))
}
