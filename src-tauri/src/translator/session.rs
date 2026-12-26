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

/// Standardmodell des Bereichs, wenn nichts gewählt ist.
const DEFAULT_MODEL: &str = "canary-180m-flash";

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

fn model_id(app: &AppHandle, setting: &str) -> String {
    let s = setting.trim();
    if s.is_empty() { DEFAULT_MODEL.to_string() } else { s.to_string() }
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
    Ok(SttCapsInfo {
        model,
        languages: c.languages,
        detects_language: c.detects_language,
        pairs: c.pairs.iter().map(|(a, b)| format!("{a}-{b}")).collect(),
    })
}

#[derive(Serialize, Type, Clone)]
pub struct SttCapsInfo {
    pub model: String,
    pub languages: Vec<String>,
    pub detects_language: bool,
    pub pairs: Vec<String>,
}

/// Lädt das Erkennungsmodell des Bereichs (das Befehlsmodell wird ersetzt).
#[tauri::command]
#[specta::specta]
pub async fn translate_begin(app: AppHandle, model_id_setting: String) -> Result<(), String> {
    let model = model_id(&app, &model_id_setting);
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
        move |src: Option<String>, tgt: Option<String>| {
            let tm = tm.clone();
            let samples = samples.clone();
            tokio::task::spawn_blocking(move || tm.transcribe_translating(samples, src.as_deref(), tgt.as_deref()))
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
