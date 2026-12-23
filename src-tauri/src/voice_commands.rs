//! Sprachbefehle ausführen: den erkannten Satz auswerten, die Befehle nacheinander über die
//! Bausteine des jeweiligen Systems ausführen und das Ergebnis zurückmelden. Die Entscheidung,
//! was ein Befehl ist, trifft `murmel-logic` (auf dem Host getestet). Was ein Befehl auf dem
//! System bewirkt, steht im [`CommandBackend`] (Android: Kotlin-Brücke, Windows: Win32).

use crate::murmel_settings::{self, FeedbackMode, MurmelSettings};
use murmel_logic::{route, Command, CommandMode, Route, RouteConfig};
use std::time::Duration;
use tauri::AppHandle;

/// Merker „die laufende Aufnahme ist ein Befehl“ (Tastenkürzel Befehlsmodus).
static COMMAND_MODE: CommandMode = CommandMode::new();

/// Setzt den Merker beim Start einer Aufnahme (`false` für normales Diktat).
pub fn set_command_mode(on: bool) {
    COMMAND_MODE.set(on);
}

/// Liest den Merker und setzt ihn zurück.
pub fn take_command_mode() -> bool {
    COMMAND_MODE.take()
}

/// Das Befehls-Tastenkürzel wurde gedrückt, die Befehle sind aber aus: kurze rote Meldung.
pub fn notify_commands_disabled(app: &AppHandle) {
    let settings = murmel_settings::current();
    send_feedback(app, &settings, "fail", "Sprachbefehle sind ausgeschaltet");
}

/// Wartezeit nach „App öffnen“, bevor der nächste Befehl kommt (die App muss erst da sein).
const AFTER_OPEN_APP: Duration = Duration::from_millis(2200);
const BETWEEN_COMMANDS: Duration = Duration::from_millis(350);

/// Was die Befehle auf dem jeweiligen System bewirken.
pub trait CommandBackend: Sync {
    /// Führt einen Befehl aus. `Ok(Beschriftung)` (leer = nichts getan) oder `Err(Grund)`.
    fn execute(
        &self,
        app: &AppHandle,
        settings: &MurmelSettings,
        command: &Command,
    ) -> Result<String, String>;

    /// War die Aufnahme im Befehlsmodus gestartet (langer Druck bzw. Tastenkürzel)? Setzt den
    /// Merker zurück.
    fn take_command_flag(&self, app: &AppHandle) -> bool;

    /// Wartet eine Rückfrage (z. B. „Nummer 1 oder 2?“) auf Antwort? Dann zählt „Nummer 2“
    /// auch ohne Schlüsselwort.
    fn awaiting_choice(&self, _app: &AppHandle) -> bool {
        false
    }

    /// Rückmeldung zeigen. `kind`: `ok`, `info`, `repeat`, `fail`.
    fn send_feedback(&self, app: &AppHandle, settings: &MurmelSettings, kind: &str, text: &str);
}

/// Für Systeme ohne Befehle (z. B. macOS, Linux): nichts geht, die Befehle bleiben aus.
#[cfg(not(any(target_os = "android", windows)))]
struct NoBackend;

#[cfg(not(any(target_os = "android", windows)))]
impl CommandBackend for NoBackend {
    fn execute(&self, _: &AppHandle, _: &MurmelSettings, _: &Command) -> Result<String, String> {
        Err("Sprachbefehle gibt es auf diesem System nicht".to_string())
    }
    fn take_command_flag(&self, _: &AppHandle) -> bool {
        false
    }
    fn send_feedback(&self, _: &AppHandle, _: &MurmelSettings, _: &str, _: &str) {}
}

/// Das Backend dieses Systems.
pub fn backend() -> &'static dyn CommandBackend {
    #[cfg(target_os = "android")]
    {
        static BACKEND: crate::backend_android::AndroidBackend =
            crate::backend_android::AndroidBackend;
        &BACKEND
    }
    #[cfg(windows)]
    {
        static BACKEND: crate::win::backend::WindowsBackend = crate::win::backend::WindowsBackend;
        &BACKEND
    }
    #[cfg(not(any(target_os = "android", windows)))]
    {
        static BACKEND: NoBackend = NoBackend;
        &BACKEND
    }
}

pub fn mode_str(mode: FeedbackMode) -> &'static str {
    match mode {
        FeedbackMode::Off => "off",
        FeedbackMode::Tones => "tones",
        FeedbackMode::Voice => "voice",
    }
}

/// Prüft den erkannten Satz. `true`, wenn er als Befehl (oder „bitte wiederholen“) behandelt
/// wurde und nicht eingefügt werden soll; `false` = normales Diktat.
pub fn handle_text(app: &AppHandle, text: &str) -> bool {
    let settings = murmel_settings::current();
    if !settings.commands_enabled {
        return false;
    }
    // Der Merker kommt vom langen Druck, oder vom automatischen Zuhören nach einer Rückfrage.
    let flagged = backend().take_command_flag(app);
    let forced = flagged && (settings.cmd_longpress || backend().awaiting_choice(app));
    handle_with(app, text, forced, settings)
}

/// Nur für den Selbsttest: Befehle sind an, `forced` wird vorgegeben.
pub fn handle_text_selftest(app: &AppHandle, text: &str, forced: bool) -> bool {
    let mut settings = murmel_settings::current();
    settings.commands_enabled = true;
    handle_with(app, text, forced, settings)
}

/// Antworten, die ohne Schlüsselwort gelten, solange eine Rückfrage oder ein offener Termin wartet:
/// „Nummer 2“, „speichern“, „abbrechen“, „Termin verwerfen“.
fn is_followup(commands: &[Command]) -> bool {
    match commands {
        [Command::CallChoice(_) | Command::CalendarSave | Command::CalendarCancel] => true,
        [Command::Keys { label, .. }] => label == "Speichern" || label == "Esc",
        _ => false,
    }
}

fn handle_with(app: &AppHandle, text: &str, forced: bool, settings: MurmelSettings) -> bool {
    // Antwort auf eine Rückfrage („Nummer 2“) gilt ohne Schlüsselwort.
    let forced = forced
        || (is_followup(&murmel_logic::parse_commands(text).commands) && backend().awaiting_choice(app));
    let cfg = RouteConfig {
        commands_enabled: true,
        keyword_enabled: settings.cmd_keyword,
        keywords: settings.keywords(),
        devices: settings
            .shellys
            .iter()
            .map(|d| d.name.clone())
            .chain(settings.kasas.iter().map(|d| d.name.clone()))
            .collect(),
        auth_phrase: (!settings.kasa_auth.trim().is_empty()).then(|| settings.kasa_auth.clone()),
    };
    match route(text, forced, &cfg) {
        Route::Dictation => false,
        Route::NotUnderstood(_) => {
            send_feedback(app, &settings, "repeat", "Bitte wiederholen");
            true
        }
        Route::Commands(commands) => {
            run(app, &settings, &commands);
            true
        }
    }
}

pub fn send_feedback(app: &AppHandle, s: &MurmelSettings, kind: &str, text: &str) {
    crate::selftest_log::line(&format!("Rückmeldung {kind}: {text}"));
    backend().send_feedback(app, s, kind, text);
}

fn run(app: &AppHandle, settings: &MurmelSettings, commands: &[Command]) {
    let mut done: Vec<String> = Vec::new();
    for (index, command) in commands.iter().enumerate() {
        let started = std::time::Instant::now();
        let result = backend().execute(app, settings, command);
        // Dauer im Log, damit sich langsame Befehle von langsamer Spracherkennung unterscheiden lassen.
        let text = format!("{command:?}");
        let name = text.split([' ', '(', '{']).next().unwrap_or("?");
        log::info!("Befehl {name} dauerte {:?}", started.elapsed());
        match result {
            Ok(label) => done.push(label),
            Err(reason) => {
                log::warn!("Befehl {command:?} fehlgeschlagen: {reason}");
                send_feedback(app, settings, "fail", &reason);
                return;
            }
        }
        if index + 1 < commands.len() {
            std::thread::sleep(if matches!(command, Command::OpenApp(_)) {
                AFTER_OPEN_APP
            } else {
                BETWEEN_COMMANDS
            });
        }
    }
    // Leere Beschriftungen = nichts getan (z. B. „schließen“, App nicht vorne): still bleiben.
    done.retain(|label| !label.is_empty());
    if !done.is_empty() {
        // Antworten wie „Nächster Wecker: …“ werden bei Sprachausgabe auch vorgelesen.
        // Auch die Rückfrage bei mehreren Nummern und „Rufe … an“ werden vorgelesen (mit Namen).
        let kind = if commands.iter().any(|c| matches!(c, Command::CalendarSearch { read_aloud: true, .. } | Command::CalendarDay { .. })) {
            "speak"
        } else if commands.iter().any(|c| matches!(c, Command::SelfDestruct { .. } | Command::SelfDestructCancel { .. })) {
            // Wie bei Star Trek: Quittungswort, dann was geschieht, vorgelesen auch bei „Töne“.
            "speak"
        } else if commands.iter().any(|c| {
            matches!(c, Command::NextAlarm | Command::ShowAlarms | Command::Call(_) | Command::CallChoice(_))
        }) {
            "info"
        } else {
            "ok"
        };
        let mut text = done.join(", ");
        if commands.iter().any(|c| matches!(c, Command::SelfDestruct { .. } | Command::SelfDestructCancel { .. })) {
            text = format!("{}. {text}", acknowledgement());
        } else if kind == "speak" {
            crate::speech_state::mark_long_speech();
        }
        send_feedback(app, settings, kind, &text);
    }
}

/// Quittungswort vor der Meldung zur Selbstzerstörung.
fn acknowledgement() -> &'static str {
    const WORDS: [&str; 4] = ["Bestätigt", "Autorisierung bestätigt", "Befehl bestätigt", "Verstanden"];
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    WORDS[nanos % WORDS.len()]
}

/// Test-Knopf in den Einstellungen: spielt die Rückmeldung `kind` (`ok`, `repeat`, `fail`) mit den
/// aktuellen Einstellungen ab.
#[tauri::command]
#[specta::specta]
pub async fn feedback_test(app: AppHandle, kind: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = murmel_settings::current();
        let text = match kind.as_str() {
            "ok" => "Verstanden",
            "repeat" => "Bitte wiederholen",
            _ => "Das geht nicht",
        };
        send_feedback(&app, &settings, &kind, text);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
