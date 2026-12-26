//! Textübersetzer (offline, CTranslate2): Opus-MT je Sprachpaar und NLLB-200 als ein Modell für alle Paare.
//!
//! Der Katalog (`catalog.json`) nennt Modelle, Dateien, Größen und Prüfsummen. Heruntergeladene Modelle liegen
//! in `<Datenordner>/translators/<id>/`; erst die Datei `.complete` macht sie nutzbar. Geladene Modelle bleiben
//! im Speicher, bis sie freigegeben werden (`translator_unload`).

use murmel_logic::{translate_plan_text, TextCaps, TranslatePlan};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

#[cfg(feature = "translate-text")]
mod engine;
mod session;
pub use session::{
    translate_begin, translate_end, translate_record_cancel, translate_record_start, translate_record_stop,
    translate_stt_caps,
};

#[derive(Deserialize)]
struct CatalogFile {
    models: Vec<Entry>,
}

#[derive(Deserialize, Clone)]
struct FileEntry {
    name: String,
    size: u64,
    #[serde(default)]
    sha256: Option<String>,
}

#[derive(Deserialize, Clone)]
pub(crate) struct Entry {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub repository: String,
    pub revision: String,
    pub license: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub languages: Vec<String>,
    files: Vec<FileEntry>,
}

static CATALOG: Lazy<Vec<Entry>> = Lazy::new(|| {
    serde_json::from_str::<CatalogFile>(include_str!("catalog.json")).map(|c| c.models).unwrap_or_default()
});

pub(crate) fn catalog() -> &'static [Entry] {
    &CATALOG
}

impl Entry {
    fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

fn root(app: &AppHandle) -> Result<PathBuf, String> {
    crate::portable::app_data_dir(app).map(|d| d.join("translators")).map_err(|e| e.to_string())
}

pub(crate) fn model_dir(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    // Die ID kommt aus dem Katalog; trotzdem keine Pfadtrenner zulassen.
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err("ungültige Modell-ID".into());
    }
    Ok(root(app)?.join(id))
}

fn is_downloaded(app: &AppHandle, id: &str) -> bool {
    model_dir(app, id).map(|d| d.join(".complete").exists()).unwrap_or(false)
}

#[derive(Serialize, Type, Clone)]
pub struct TranslatorInfo {
    pub id: String,
    pub name: String,
    /// "opus" (ein Paar) oder "nllb" (alle Sprachen).
    pub kind: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub languages: Vec<String>,
    pub license: String,
    /// Größe in Megabyte.
    pub size_mb: f64,
    pub downloaded: bool,
}

#[derive(Serialize, Type, Clone)]
pub struct TextCapsInfo {
    /// Sprachen, zwischen denen ein installiertes Modell beliebig übersetzt (NLLB).
    pub all: Vec<String>,
    /// Einzelne installierte Richtungen als "quelle-ziel".
    pub pairs: Vec<String>,
}

/// Fähigkeiten aus den installierten Modellen.
pub(crate) fn installed_caps(app: &AppHandle) -> TextCaps {
    let mut caps = TextCaps::default();
    for e in catalog().iter().filter(|e| is_downloaded(app, &e.id)) {
        match e.kind.as_str() {
            "nllb" => caps.all.extend(e.languages.iter().cloned()),
            _ => {
                if let (Some(s), Some(t)) = (&e.source, &e.target) {
                    caps.pairs.push((s.clone(), t.clone()));
                }
            }
        }
    }
    caps
}

#[tauri::command]
#[specta::specta]
pub fn translator_list(app: AppHandle) -> Vec<TranslatorInfo> {
    catalog()
        .iter()
        .map(|e| TranslatorInfo {
            id: e.id.clone(),
            name: e.name.clone(),
            kind: e.kind.clone(),
            source: e.source.clone(),
            target: e.target.clone(),
            languages: e.languages.clone(),
            license: e.license.clone(),
            size_mb: e.total_size() as f64 / 1_000_000.0,
            downloaded: is_downloaded(&app, &e.id),
        })
        .collect()
}

#[tauri::command]
#[specta::specta]
pub fn translator_caps(app: AppHandle) -> TextCapsInfo {
    let c = installed_caps(&app);
    TextCapsInfo { all: c.all, pairs: c.pairs.iter().map(|(a, b)| format!("{a}-{b}")).collect() }
}

#[derive(Serialize, Clone)]
struct Progress {
    id: String,
    done: f64,
    total: f64,
}

/// Lädt ein Modell herunter (Datei für Datei, mit Größen- und Prüfsummenkontrolle) und markiert es als fertig.
#[tauri::command]
#[specta::specta]
pub async fn translator_download(app: AppHandle, id: String) -> Result<(), String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    let entry = catalog().iter().find(|e| e.id == id).cloned().ok_or("unbekanntes Modell")?;
    let dir = model_dir(&app, &id)?;
    if dir.join(".complete").exists() {
        return Ok(());
    }
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let total = entry.total_size() as f64;
    let mut done = 0f64;
    let client = reqwest::Client::new();
    for f in &entry.files {
        let path = dir.join(&f.name);
        let partial = dir.join(format!("{}.partial", f.name));
        let url = format!("https://huggingface.co/{}/resolve/{}/{}", entry.repository, entry.revision, f.name);
        let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Download fehlgeschlagen ({})", resp.status()));
        }
        let mut out = tokio::fs::File::create(&partial).await.map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut got: u64 = 0;
        let mut stream = resp.bytes_stream();
        let mut last = std::time::Instant::now();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            hasher.update(&chunk);
            out.write_all(&chunk).await.map_err(|e| e.to_string())?;
            got += chunk.len() as u64;
            if last.elapsed().as_millis() > 250 {
                last = std::time::Instant::now();
                let _ = app.emit("translator-progress", Progress { id: id.clone(), done: done + got as f64, total });
            }
        }
        out.flush().await.map_err(|e| e.to_string())?;
        drop(out);
        let ok_size = got == f.size;
        let ok_hash = f.sha256.as_ref().map(|h| h.eq_ignore_ascii_case(&hex(&hasher.finalize()))).unwrap_or(true);
        if !ok_size || !ok_hash {
            let _ = tokio::fs::remove_file(&partial).await;
            return Err(format!("Datei {} ist unvollständig oder beschädigt", f.name));
        }
        tokio::fs::rename(&partial, &path).await.map_err(|e| e.to_string())?;
        done += f.size as f64;
    }
    tokio::fs::write(dir.join(".complete"), b"ok").await.map_err(|e| e.to_string())?;
    let _ = app.emit("translator-progress", Progress { id: id.clone(), done: total, total });
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[tauri::command]
#[specta::specta]
pub fn translator_delete(app: AppHandle, id: String) -> Result<(), String> {
    #[cfg(feature = "translate-text")]
    engine::unload(&id);
    let dir = model_dir(&app, &id)?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Gibt alle geladenen Textübersetzer frei (Arbeitsspeicher).
#[tauri::command]
#[specta::specta]
pub fn translator_unload() {
    #[cfg(feature = "translate-text")]
    engine::unload_all();
}

/// Übersetzt Text. `source` None = unbekannt (nur mit NLLB-Wahl über erkannte Sprache; hier nötig).
#[tauri::command]
#[specta::specta]
pub async fn translate_text(app: AppHandle, text: String, source: Option<String>, target: String) -> Result<String, String> {
    translate(&app, &text, source.as_deref(), &target).await
}

pub(crate) async fn translate(app: &AppHandle, text: &str, source: Option<&str>, target: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(String::new());
    }
    let caps = installed_caps(app);
    let Some(src) = source else {
        return Err("Die Quellsprache muss bekannt sein.".into());
    };
    match translate_plan_text(Some(src), target, Some(&caps)) {
        TranslatePlan::Dictate { .. } => Ok(text.to_string()),
        TranslatePlan::TextOnly { .. } => {
            let steps = caps.route(src, target).ok_or("Dieses Sprachpaar ist nicht installiert.")?;
            let mut current = text.to_string();
            for (a, b) in steps {
                current = run_step(app, &current, &a, &b).await?;
            }
            Ok(current)
        }
        _ => Err("Dieses Sprachpaar ist nicht installiert.".into()),
    }
}

/// Ein Schritt: bevorzugt das schnelle Paarmodell (Opus-MT), sonst NLLB.
async fn run_step(app: &AppHandle, text: &str, src: &str, tgt: &str) -> Result<String, String> {
    let entry = catalog()
        .iter()
        .find(|e| e.kind == "opus" && e.source.as_deref() == Some(src) && e.target.as_deref() == Some(tgt) && is_downloaded(app, &e.id))
        .or_else(|| {
            catalog().iter().find(|e| {
                e.kind == "nllb" && is_downloaded(app, &e.id) && e.languages.iter().any(|l| l == src) && e.languages.iter().any(|l| l == tgt)
            })
        })
        .cloned()
        .ok_or("Kein passendes Modell installiert.")?;
    let dir = model_dir(app, &entry.id)?;
    #[cfg(feature = "translate-text")]
    {
        let (text, src, tgt) = (text.to_string(), src.to_string(), tgt.to_string());
        return tokio::task::spawn_blocking(move || engine::translate(&entry, &dir, &text, &src, &tgt))
            .await
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(feature = "translate-text"))]
    {
        let _ = (entry, dir, text, src, tgt);
        Err("Der Textübersetzer ist in dieser Version nicht enthalten.".into())
    }
}
