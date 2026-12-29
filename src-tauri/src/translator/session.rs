//! Bereich „Übersetzung“: eigenes Erkennungsmodell, eigene Aufnahme, Wegwahl (direkt oder über den Text).
//!
//! Beim Öffnen wird das Erkennungsmodell des Bereichs geladen (das Befehlsmodell wird dabei entladen); beim
//! Verlassen kommt das Befehlsmodell zurück. So liegt auf dem Handy nie mehr als ein Erkennungsmodell im Speicher.

use super::{installed_caps, translate};
use crate::audio_toolkit::VadPolicy;
use crate::managers::audio::AudioRecordingManager;
use crate::managers::model::ModelManager;
use crate::managers::transcription::TranscriptionManager;
use murmel_logic::{translate_plan, SttCaps, TranslatePlan, TranslateReason};
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

const BINDING: &str = "translate";

/// Standardmodell des Bereichs, wenn nichts gewählt ist (Teil der Registry-ID "repo/datei.gguf").
const DEFAULT_MODEL: &str = "canary-180m-flash-gguf";

#[derive(Serialize, Type, Clone)]
pub struct TranslateOutput {
    /// Was erkannt wurde (in der gesprochenen Sprache), leer bei reiner Direktübersetzung.
    pub original: String,
    /// Die Übersetzung in der Zielsprache.
    pub translated: String,
    /// Die gesprochene Sprache, falls bekannt.
    pub source: Option<String>,
    /// "dictate", "direct" oder "text".
    pub mode: String,
}

/// Die Registry-ID des Erkennungsmodells: die Wahl der Einstellung, sonst das Standardmodell.
fn model_id(app: &AppHandle, setting: &str) -> String {
    let s = setting.trim();
    if !s.is_empty() {
        return s.to_string();
    }
    app.state::<Arc<ModelManager>>()
        .get_available_models()
        .into_iter()
        .find(|m| m.id.contains(DEFAULT_MODEL))
        .map(|m| m.id)
        .unwrap_or_else(|| DEFAULT_MODEL.to_string())
}

/// Fähigkeiten des Erkennungsmodells aus dem Katalog.
pub(crate) fn stt_caps(app: &AppHandle, model: &str) -> Result<SttCaps, String> {
    let mm = app.state::<Arc<ModelManager>>();
    let info = mm.get_model_info(model).ok_or("Erkennungsmodell unbekannt")?;
    Ok(SttCaps {
        languages: info.supported_languages.clone(),
        detects_language: info.supports_language_detection,
        pairs: if info.supports_translation { crate::catalog::translation_pairs(model) } else { Vec::new() },
    })
}

#[tauri::command]
#[specta::specta]
pub fn translate_stt_caps(app: AppHandle, model_id_setting: String) -> Result<SttCapsInfo, String> {
    let model = model_id(&app, &model_id_setting);
    let c = stt_caps(&app, &model)?;
    let info = app.state::<Arc<ModelManager>>().get_model_info(&model);
    Ok(SttCapsInfo {
        model_name: info.as_ref().map(|m| m.name.clone()).unwrap_or_default(),
        downloaded: info.as_ref().is_some_and(|m| m.is_downloaded),
        model,
        languages: c.languages,
        detects_language: c.detects_language,
        pairs: c.pairs.iter().map(|(a, b)| format!("{a}-{b}")).collect(),
    })
}

#[derive(Serialize, Type, Clone)]
pub struct SttCapsInfo {
    /// Registry-ID des gewählten (oder Standard-)Erkennungsmodells.
    pub model: String,
    pub model_name: String,
    /// Die Modelldatei ist auf dem Gerät.
    pub downloaded: bool,
    pub languages: Vec<String>,
    pub detects_language: bool,
    pub pairs: Vec<String>,
}

/// Lädt das Erkennungsmodell des Bereichs (das Befehlsmodell wird ersetzt).
#[tauri::command]
#[specta::specta]
pub async fn translate_begin(app: AppHandle, model_id_setting: String) -> Result<(), String> {
    let model = model_id(&app, &model_id_setting);
    let downloaded = app.state::<Arc<ModelManager>>().get_model_info(&model).is_some_and(|m| m.is_downloaded);
    if !downloaded {
        return Err("model_not_downloaded".to_string());
    }
    let tm = app.state::<Arc<TranscriptionManager>>().inner().clone();
    tokio::task::spawn_blocking(move || {
        if tm.get_current_model().as_deref() == Some(model.as_str()) && tm.is_model_loaded() {
            return Ok(());
        }
        tm.load_model(&model).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Verlässt den Bereich: Textübersetzer freigeben (außer „geladen lassen“) und das Befehlsmodell zurückladen.
#[tauri::command]
#[specta::specta]
pub async fn translate_end(app: AppHandle, keep_loaded: bool) -> Result<(), String> {
    if !keep_loaded {
        super::translator_unload();
    }
    let tm = app.state::<Arc<TranscriptionManager>>().inner().clone();
    let wanted = crate::settings::get_settings(&app).selected_model;
    tokio::task::spawn_blocking(move || {
        if tm.get_current_model().as_deref() == Some(wanted.as_str()) && tm.is_model_loaded() {
            return Ok(());
        }
        tm.load_model(&wanted).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub fn translate_record_start(app: AppHandle) -> Result<(), String> {
    let rm = app.state::<Arc<AudioRecordingManager>>();
    rm.try_start_recording(BINDING, VadPolicy::Offline).map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn translate_record_cancel(app: AppHandle) {
    app.state::<Arc<AudioRecordingManager>>().cancel_recording();
}

fn reason_text(r: TranslateReason) -> &'static str {
    match r {
        TranslateReason::NeedSourceLanguage => "need_source_language",
        TranslateReason::SourceNotSupported => "source_not_supported",
        TranslateReason::NeedTextTranslator => "need_text_translator",
        TranslateReason::LanguageNotSupported => "language_not_supported",
    }
}

/// Beendet die Aufnahme und liefert die Übersetzung. `source` None = automatisch.
#[tauri::command]
#[specta::specta]
pub async fn translate_record_stop(
    app: AppHandle,
    model_id_setting: String,
    source: Option<String>,
    target: String,
    force_text: bool,
) -> Result<TranslateOutput, String> {
    let model = model_id(&app, &model_id_setting);
    let rm = app.state::<Arc<AudioRecordingManager>>().inner().clone();
    let tm = app.state::<Arc<TranscriptionManager>>().inner().clone();
    let generation = rm.cancel_generation();
    let samples = rm.stop_recording(BINDING, generation).ok_or("Keine Aufnahme")?;

    let stt = stt_caps(&app, &model)?;
    let text_caps = installed_caps(&app);
    let text = if text_caps.all.is_empty() && text_caps.pairs.is_empty() { None } else { Some(&text_caps) };
    let plan = translate_plan(source.as_deref(), &target, &stt, text, force_text);

    let run = {
        let tm = tm.clone();
        let model = model.clone();
        move |src: Option<String>, tgt: Option<String>| {
            let tm = tm.clone();
            let model = model.clone();
            let samples = samples.clone();
            tokio::task::spawn_blocking(move || {
                if tm.get_current_model().as_deref() != Some(model.as_str()) || !tm.is_model_loaded() {
                    tm.load_model(&model)?;
                }
                tm.transcribe_translating(samples, src.as_deref(), tgt.as_deref())
            })
        }
    };
    let join = |r: Result<anyhow::Result<crate::managers::transcription::Transcription>, tokio::task::JoinError>| {
        r.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
    };

    match plan {
        TranslatePlan::Dictate { language } => {
            let t = join(run(Some(language.clone()), None).await)?;
            Ok(TranslateOutput { original: t.text.clone(), translated: t.text, source: Some(language), mode: "dictate".into() })
        }
        TranslatePlan::Direct { source, target } => {
            let t = join(run(Some(source.clone()), Some(target)).await)?;
            Ok(TranslateOutput { original: String::new(), translated: t.text, source: Some(source), mode: "direct".into() })
        }
        TranslatePlan::TwoStep { source: known, target } => {
            let t = join(run(known.clone(), None).await)?;
            let spoken = known.or_else(|| t.language.as_ref().and_then(|l| l.language.clone()));
            let Some(spoken) = spoken else { return Err(reason_text(TranslateReason::NeedSourceLanguage).into()) };
            let translated = translate(&app, &t.text, Some(&spoken), &target).await?;
            Ok(TranslateOutput { original: t.text, translated, source: Some(spoken), mode: "text".into() })
        }
        TranslatePlan::TextOnly { .. } => Err("unerwarteter Weg".into()),
        TranslatePlan::Impossible(r) => Err(reason_text(r).into()),
    }
}

#[derive(Serialize, Type, Clone)]
pub struct PlanInfo {
    /// "dictate", "direct", "two_step" oder "impossible".
    pub plan: String,
    /// Bei "impossible": need_source_language, source_not_supported, need_text_translator, language_not_supported.
    pub reason: Option<String>,
    /// Modelle, die zum Übersetzen noch fehlen (Katalog-IDs), leer wenn alles da ist.
    pub missing: Vec<String>,
    /// Gesamtgröße der fehlenden Modelle in Megabyte.
    pub missing_mb: f64,
    /// Namen der fehlenden Modelle.
    pub missing_names: Vec<String>,
}

#[derive(Serialize, Type, Clone)]
pub struct OptionsInfo {
    /// Wählbare Eingabesprachen (ohne "auto").
    pub sources: Vec<String>,
    /// "Automatisch" ist wählbar.
    pub auto_ok: bool,
    /// Zielsprachen, die möglich sind (teils erst nach dem Herunterladen eines Textübersetzers).
    pub targets: Vec<String>,
}

fn nllb_languages() -> Vec<String> {
    super::catalog().iter().find(|e| e.kind == "nllb").map(|e| e.languages.clone()).unwrap_or_default()
}

/// Welche Textübersetzer fehlen, damit `src` → `tgt` geht: das Paarmodell, sonst zwei über Englisch, sonst NLLB.
fn suggest(app: &AppHandle, src: &str, tgt: &str) -> Vec<&'static super::Entry> {
    let cat = super::catalog();
    let opus = |a: &str, b: &str| cat.iter().find(|e| e.kind == "opus" && e.source.as_deref() == Some(a) && e.target.as_deref() == Some(b));
    let need = |e: &'static super::Entry| !super::is_downloaded(app, &e.id);
    if let Some(e) = opus(src, tgt) {
        return if need(e) { vec![e] } else { vec![] };
    }
    if src != "en" && tgt != "en" {
        if let (Some(a), Some(b)) = (opus(src, "en"), opus("en", tgt)) {
            return [a, b].into_iter().filter(|e| need(e)).collect();
        }
    }
    match cat.iter().find(|e| e.kind == "nllb" && e.languages.iter().any(|l| l == src) && e.languages.iter().any(|l| l == tgt)) {
        Some(e) if need(e) => vec![e],
        _ => vec![],
    }
}

#[tauri::command]
#[specta::specta]
pub fn translate_check(
    app: AppHandle,
    model_id_setting: String,
    source: Option<String>,
    target: String,
    force_text: bool,
) -> Result<PlanInfo, String> {
    let model = model_id(&app, &model_id_setting);
    let stt = stt_caps(&app, &model)?;
    let caps = installed_caps(&app);
    let text = if caps.all.is_empty() && caps.pairs.is_empty() { None } else { Some(&caps) };
    let plan = translate_plan(source.as_deref(), &target, &stt, text, force_text);
    let (name, reason) = match &plan {
        TranslatePlan::Dictate { .. } => ("dictate", None),
        TranslatePlan::Direct { .. } => ("direct", None),
        TranslatePlan::TwoStep { .. } | TranslatePlan::TextOnly { .. } => ("two_step", None),
        TranslatePlan::Impossible(r) => ("impossible", Some(reason_text(*r).to_string())),
    };
    // Was fehlt? Nur sinnvoll, wenn die Quelle bekannt ist und die Sprachen das Erkennungsmodell erlauben.
    let missing_entries = match (&plan, source.as_deref()) {
        (TranslatePlan::Impossible(TranslateReason::NeedTextTranslator | TranslateReason::LanguageNotSupported), Some(src)) => {
            suggest(&app, src, &target)
        }
        _ => vec![],
    };
    Ok(PlanInfo {
        plan: name.to_string(),
        reason,
        missing: missing_entries.iter().map(|e| e.id.clone()).collect(),
        missing_mb: missing_entries.iter().map(|e| e.total_size() as f64 / 1_000_000.0).sum(),
        missing_names: missing_entries.iter().map(|e| e.name.clone()).collect(),
    })
}

#[tauri::command]
#[specta::specta]
pub fn translate_options(app: AppHandle, model_id_setting: String, source: Option<String>) -> Result<OptionsInfo, String> {
    let model = model_id(&app, &model_id_setting);
    let stt = stt_caps(&app, &model)?;
    let mut targets = nllb_languages();
    if let Some(s) = source.as_deref() {
        targets.push(s.to_string());
        targets.extend(stt.pairs.iter().filter(|(a, _)| a == s).map(|(_, b)| b.clone()));
    } else {
        // Automatisch: erkannte Sprache unbekannt, Ziele nur über Textübersetzer.
    }
    targets.sort();
    targets.dedup();
    let mut sources = stt.languages.clone();
    sources.sort();
    sources.dedup();
    Ok(OptionsInfo { sources, auto_ok: stt.detects_language, targets })
}

/// Liest einen Text mit der Systemstimme der Sprache `lang` vor (Windows: WinRT-Stimmen, Android: TextToSpeech).
/// Welche Stimme, bestimmen die Einstellungen (`translate_voices`), sonst die erste passende des Systems.
#[tauri::command]
#[specta::specta]
pub async fn translate_speak(app: AppHandle, text: String, lang: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Ok(());
    }
    let s = crate::murmel_settings::current();
    let voice = s.translate_voices.iter().find(|v| v.lang == lang).map(|v| v.voice.clone()).unwrap_or_default();
    speak_native(app, text, lang, voice, s.speech_rate, s.speech_pitch).await
}

/// Namen der installierten Stimmen für eine Sprache.
#[tauri::command]
#[specta::specta]
pub async fn translate_voices(app: AppHandle, lang: String) -> Result<Vec<String>, String> {
    list_native(app, lang).await
}

/// Öffnet die Systemeinstellungen, in denen sich Stimmen für weitere Sprachen installieren lassen.
#[tauri::command]
#[specta::specta]
pub fn translate_open_voice_settings(app: AppHandle) -> Result<(), String> {
    open_settings_native(&app)
}

#[cfg(windows)]
async fn speak_native(app: AppHandle, text: String, lang: String, voice: String, rate: f32, pitch: f32) -> Result<(), String> {
    let generation = crate::audio_feedback::speech_generation();
    let (wav, _name) = tokio::task::spawn_blocking(move || {
        crate::win::speech::synthesize_for_language(&text, rate, pitch, &lang, &voice)
    })
    .await
    .map_err(|e| e.to_string())??;
    std::thread::spawn(move || {
        if let Err(e) = crate::audio_feedback::play_speech_bytes(&app, wav, generation) {
            log::warn!("Vorlesen nicht abspielbar: {e}");
        }
    });
    Ok(())
}

#[cfg(target_os = "android")]
async fn speak_native(app: AppHandle, text: String, lang: String, voice: String, rate: f32, pitch: f32) -> Result<(), String> {
    tokio::task::spawn_blocking(move || crate::android_bridge::speak_text(&app, &text, &lang, &voice, rate, pitch))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(not(any(windows, target_os = "android")))]
async fn speak_native(_app: AppHandle, _text: String, _lang: String, _voice: String, _rate: f32, _pitch: f32) -> Result<(), String> {
    Err("Vorlesen gibt es nur unter Windows und Android".to_string())
}

#[cfg(windows)]
async fn list_native(_app: AppHandle, lang: String) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || crate::win::speech::voices_for_language(&lang))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
async fn list_native(app: AppHandle, lang: String) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || crate::android_bridge::list_voices(&app, &lang))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(not(any(windows, target_os = "android")))]
async fn list_native(_app: AppHandle, _lang: String) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

#[cfg(windows)]
fn open_settings_native(_app: &AppHandle) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:speech"])
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
fn open_settings_native(app: &AppHandle) -> Result<(), String> {
    crate::android_bridge::open_voice_settings(app)
}

#[cfg(not(any(windows, target_os = "android")))]
fn open_settings_native(_app: &AppHandle) -> Result<(), String> {
    Err("Nur unter Windows und Android".to_string())
}
