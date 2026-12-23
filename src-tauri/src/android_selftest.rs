//! Selbsttest der Engine auf dem Handy: eine WAV-Datei (16 kHz, mono, 16 Bit)
//! mit dem angegebenen Modell transkribieren und Zeiten messen. Ohne Mikrofon.

use crate::managers::transcription::TranscriptionManager;
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Type)]
pub struct SelftestResult {
    pub text: String,
    pub audio_secs: f64,
    pub load_ms: u64,
    pub transcribe_ms: u64,
    /// Sekunden Audio pro Sekunde Rechenzeit; über 1.0 ist schneller als Echtzeit.
    pub realtime_factor: f64,
    pub backend: Option<String>,
}

#[tauri::command]
#[specta::specta]
pub fn selftest_transcribe(
    app: AppHandle,
    wav_path: String,
    model_id: String,
) -> Result<SelftestResult, String> {
    transcribe_wav(&app, &wav_path, &model_id)
}

/// Kurzes englisches Testaudio (16 kHz, mono, 11 s) für den Geschwindigkeitstest.
static SPEEDTEST_WAV: &[u8] = include_bytes!("assets/speedtest.wav");

/// Misst, wie schnell das Modell `model_id` das eingebaute Testaudio transkribiert.
/// Läuft im Hintergrund-Thread, damit die Oberfläche nicht blockiert.
#[tauri::command]
#[specta::specta]
pub async fn speed_test(app: AppHandle, model_id: String) -> Result<SelftestResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app
            .path()
            .app_cache_dir()
            .map_err(|e| format!("Cache-Ordner nicht gefunden: {e}"))?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Cache-Ordner anlegen: {e}"))?;
        let wav = dir.join("speedtest.wav");
        std::fs::write(&wav, SPEEDTEST_WAV).map_err(|e| format!("Testaudio schreiben: {e}"))?;
        transcribe_wav(&app, &wav.to_string_lossy(), &model_id)
    })
    .await
    .map_err(|e| format!("Test abgebrochen: {e}"))?
}

/// Android-Testhaken: liegt `/data/local/tmp/murmel-selftest.json`
/// (`{"model_id": "...", "wav": "..."}`), wird das Modell (falls nötig) geladen,
/// die WAV transkribiert und das Ergebnis als eine Zeile ins logcat geschrieben
/// (`selftest: Ergebnis: {...}`). Lässt sich per `adb push` auslösen, ohne die
/// Oberfläche zu bedienen. Dateien der Shell im App-Ordner darf die App nicht lesen,
/// daher /data/local/tmp.
#[cfg(target_os = "android")]
pub fn spawn_if_requested(app: &AppHandle) {
    #[derive(serde::Deserialize)]
    struct Request {
        model_id: String,
        wav: String,
    }

    let app = app.clone();
    std::thread::spawn(move || {
        let request_path = std::path::PathBuf::from("/data/local/tmp/murmel-selftest.json");
        // eprintln! landet unter Android im logcat (Tag RustStdoutStderr)
        eprintln!("selftest: Haken gestartet, suche {}", request_path.display());
        let raw = match std::fs::read_to_string(&request_path) {
            Ok(raw) => raw,
            Err(e) => {
                eprintln!("selftest: keine Anfrage lesbar: {e}");
                return;
            }
        };
        let _ = std::fs::remove_file(&request_path);
        eprintln!("selftest: Anfrage gefunden: {raw}");

        // Einfüge-Test: `{"insert": "Text", "delay_ms": 20000}` fügt nach der Wartezeit
        // den Text ins gerade fokussierte Feld ein (Zeit zum Anwählen eines Felds).
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(text) = value.get("command").and_then(|v| v.as_str()) {
                let delay = value.get("delay_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let forced = value.get("forced").and_then(|v| v.as_bool()).unwrap_or(false);
                // Autorisierungswort für den Test (nur im Speicher), wie im Windows-Selbsttest.
                if let Some(phrase) = value.get("kasa_auth").and_then(|v| v.as_str()) {
                    let mut settings = crate::murmel_settings::current();
                    settings.kasa_auth = phrase.to_string();
                    crate::murmel_settings::override_current(settings);
                }
                let handled = crate::voice_commands::handle_text_selftest(&app, text, forced);
                eprintln!("selftest: Befehl behandelt: {handled}");
                // Folgebefehl (z. B. „Nummer 2“ nach einer Rückfrage), ohne erzwungenen Modus.
                if let Some(next) = value.get("then").and_then(|v| v.as_str()) {
                    let wait = value.get("then_delay_ms").and_then(|v| v.as_u64()).unwrap_or(4000);
                    std::thread::sleep(std::time::Duration::from_millis(wait));
                    let handled = crate::voice_commands::handle_text_selftest(&app, next, false);
                    eprintln!("selftest: Folgebefehl behandelt: {handled}");
                }
                return;
            }
            // Prüfbericht: `{"check_devices": true}` schreibt den Bericht ins logcat.
            if value.get("check_devices").is_some() {
                for line in crate::device_check::report(&app) {
                    eprintln!("selftest: Geraete: {line}");
                }
                return;
            }
            // Medienton-Test: `{"mute": true}` bzw. `{"mute": false}` schaltet den Medienton.
            if let Some(muted) = value.get("mute").and_then(|v| v.as_bool()) {
                let delay = value.get("delay_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                std::thread::sleep(std::time::Duration::from_millis(delay));
                crate::android_bridge::set_media_mute(&app, muted);
                eprintln!("selftest: Medienton stumm: {muted}");
                return;
            }
            if let Some(text) = value.get("insert").and_then(|v| v.as_str()) {
                let delay = value.get("delay_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let method = value.get("method").and_then(|v| v.as_str());
                let result = crate::android_bridge::insert_text_with(&app, text, method);
                eprintln!("selftest: Einfuegen: {result:?}");
                return;
            }
        }

        let outcome: Result<SelftestResult, String> = (|| {
            let req: Request =
                serde_json::from_str(&raw).map_err(|e| format!("selftest.json ungültig: {e}"))?;
            let mm = app.state::<Arc<crate::managers::model::ModelManager>>();
            let downloaded = mm
                .get_model_info(&req.model_id)
                .ok_or_else(|| format!("Modell unbekannt: {}", req.model_id))?
                .is_downloaded;
            if !downloaded {
                log::info!("selftest: lade Modell {} herunter", req.model_id);
                let started = Instant::now();
                tauri::async_runtime::block_on(mm.download_model(&req.model_id))
                    .map_err(|e| format!("Download fehlgeschlagen: {e}"))?;
                log::info!("selftest: Download dauerte {:?}", started.elapsed());
            }
            transcribe_wav(&app, &req.wav, &req.model_id)
        })();

        let json = match &outcome {
            Ok(r) => serde_json::to_string(r).unwrap_or_default(),
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        };
        eprintln!("selftest: Ergebnis: {json}");
    });
}

pub(crate) fn transcribe_wav(
    app: &AppHandle,
    wav_path: &str,
    model_id: &str,
) -> Result<SelftestResult, String> {
    let samples = crate::audio_toolkit::read_wav_samples(&wav_path)
        .map_err(|e| format!("WAV lesen fehlgeschlagen ({wav_path}): {e}"))?;
    let audio_secs = samples.len() as f64 / 16_000.0;

    let tm = app.state::<Arc<TranscriptionManager>>();

    let load_start = Instant::now();
    tm.load_model_with_device(&model_id, None)
        .map_err(|e| format!("Modell laden fehlgeschlagen ({model_id}): {e}"))?;
    let load_ms = load_start.elapsed().as_millis() as u64;

    let run_start = Instant::now();
    let text = tm
        .transcribe(samples)
        .map_err(|e| format!("Transkription fehlgeschlagen: {e}"))?;
    let transcribe_ms = run_start.elapsed().as_millis() as u64;

    let realtime_factor = if transcribe_ms > 0 {
        audio_secs / (transcribe_ms as f64 / 1000.0)
    } else {
        0.0
    };

    Ok(SelftestResult {
        text,
        audio_secs,
        load_ms,
        transcribe_ms,
        realtime_factor,
        backend: tm.current_backend(),
    })
}
