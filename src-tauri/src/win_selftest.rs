//! Selbsttest unter Windows: liegt `%TEMP%\murmel-selftest.json` beim Start vor, wird sie
//! einmal gelesen und gelöscht. Ergebnisse stehen in `%TEMP%\murmel-selftest.log`.
//! So lassen sich Befehle und die Erkennung ohne Mikrofon und ohne Oberfläche prüfen.

use crate::selftest_log;
use murmel_logic::{parse_request, SelftestRequest};
use std::path::PathBuf;
use std::time::Duration;
use tauri::AppHandle;

fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

pub fn spawn_if_requested(app: &AppHandle) {
    let request_path = temp_dir().join("murmel-selftest.json");
    let Ok(raw) = std::fs::read_to_string(&request_path) else {
        return;
    };
    let _ = std::fs::remove_file(&request_path);
    selftest_log::enable(temp_dir().join("murmel-selftest.log"));
    // Die Rohanfrage kann Passwörter enthalten und wird deshalb nie protokolliert.
    selftest_log::line(&format!("Anfrage gefunden ({} Zeichen)", raw.trim().len()));

    let request = match parse_request(&raw) {
        Ok(request) => request,
        Err(e) => {
            selftest_log::line(&format!("Fehler: {e}"));
            return;
        }
    };
    // Eigene Verknüpfungen für den Test (nur im Speicher).
    if !request.links.is_empty() {
        let mut settings = crate::murmel_settings::current();
        settings.links = request
            .links
            .iter()
            .map(|l| crate::murmel_settings::LinkEntry {
                name: l.name.clone(),
                target: l.target.clone(),
            })
            .collect();
        crate::murmel_settings::override_current(settings);
    }
    // Autorisierungswort für Steckdosen im Test (nur im Speicher).
    if let Some(phrase) = &request.kasa_auth {
        let mut settings = crate::murmel_settings::current();
        settings.kasa_auth = phrase.clone();
        crate::murmel_settings::override_current(settings);
    }
    // Kasa-Steckdosen für den Test (nur im Speicher).
    if !request.kasas.is_empty() {
        let mut settings = crate::murmel_settings::current();
        settings.kasas = request
            .kasas
            .iter()
            .map(|k| crate::murmel_settings::KasaDevice {
                name: k.name.clone(),
                mac: k.mac.clone(),
                ip: k.ip.clone(),
            })
            .collect();
        crate::murmel_settings::override_current(settings);
    }
    // Kurzes Klingeln für den Test (nur im Speicher).
    if let Some(ring) = &request.ring {
        let mut settings = crate::murmel_settings::current();
        settings.ring_repeats = ring.repeats;
        settings.ring_gap_secs = ring.gap_secs;
        crate::murmel_settings::override_current(settings);
    }
    // Eigene Tastenkürzel für den Test (nur im Speicher).
    if !request.key_links.is_empty() {
        let mut settings = crate::murmel_settings::current();
        settings.key_links = request
            .key_links
            .iter()
            .map(|l| crate::murmel_settings::LinkEntry {
                name: l.name.clone(),
                target: l.target.clone(),
            })
            .collect();
        crate::murmel_settings::override_current(settings);
    }
    // Lichter für den Test (nur im Speicher).
    if !request.shellys.is_empty() {
        let mut settings = crate::murmel_settings::current();
        settings.shellys = request
            .shellys
            .iter()
            .map(|s| crate::murmel_settings::ShellyDevice {
                id: s.id.clone(),
                name: s.name.clone(),
                password: s.password.clone(),
            })
            .collect();
        crate::murmel_settings::override_current(settings);
    }
    let app = app.clone();
    std::thread::spawn(move || run(&app, request));
}

fn run(app: &AppHandle, request: SelftestRequest) {
    std::thread::sleep(Duration::from_millis(request.delay_ms));
    if let Some(text) = &request.command {
        let handled = crate::voice_commands::handle_text_selftest(app, text, request.forced);
        selftest_log::line(&format!("Befehl behandelt: {handled}"));
        std::thread::sleep(Duration::from_millis(request.wait_ms));
    }
    if let Some(spec) = &request.backup {
        let result = crate::backup::selftest_run(app, spec);
        selftest_log::line(&format!("Sicherung {}: {result:?}", spec.op));
    }
    if let Some(spec) = &request.feedback {
        let mut settings = crate::murmel_settings::current();
        settings.feedback = match spec.mode.as_str() {
            "off" => crate::murmel_settings::FeedbackMode::Off,
            "voice" => crate::murmel_settings::FeedbackMode::Voice,
            _ => crate::murmel_settings::FeedbackMode::Tones,
        };
        crate::voice_commands::send_feedback(app, &settings, &spec.kind, &spec.text);
        // Die Stimme läuft auf einem eigenen Thread: kurz warten, damit das Protokoll sie zeigt.
        std::thread::sleep(Duration::from_millis(2500));
    }
    if let Some(job) = &request.transcribe {
        transcribe(app, job);
    }
    selftest_log::line("fertig");
}

fn transcribe(app: &AppHandle, job: &murmel_logic::TranscribeRequest) {
    use crate::settings::{get_settings, write_settings, TranscribeAcceleratorSetting};
    use tauri::Manager;

    let previous = get_settings(app);
    if job.device.as_deref() == Some("cpu") {
        let mut forced = previous.clone();
        forced.transcribe_accelerator = TranscribeAcceleratorSetting::Cpu;
        write_settings(app, forced);
    }

    let manager = app.state::<std::sync::Arc<crate::managers::model::ModelManager>>();
    let downloaded = manager
        .get_model_info(&job.model_id)
        .map(|info| info.is_downloaded);
    let result = match downloaded {
        None => Err(format!("Modell unbekannt: {}", job.model_id)),
        Some(false) => tauri::async_runtime::block_on(manager.download_model(&job.model_id))
            .map_err(|e| format!("Download fehlgeschlagen: {e}"))
            .and_then(|_| crate::android_selftest::transcribe_wav(app, &job.wav, &job.model_id)),
        Some(true) => crate::android_selftest::transcribe_wav(app, &job.wav, &job.model_id),
    };
    let mut result = result;
    let runs = job.repeat.clamp(1, 10);
    for run in 1..=runs {
        let json = match &result {
            Ok(r) => serde_json::to_string(r).unwrap_or_default(),
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        };
        selftest_log::line(&format!("Ergebnis {run}/{runs}: {json}"));
        if run < runs {
            result = crate::android_selftest::transcribe_wav(app, &job.wav, &job.model_id);
        }
    }
    write_settings(app, previous);
}
