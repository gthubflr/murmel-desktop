//! Offline OCR via PP-OCRv6 (rusto-rs with RTen).
//! Verwaltet die OCR-Modelle (det.rten, rec.rten, dict.txt) und führt die Texterkennung durch.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

use murmel_logic::{ocr_catalog, ocr_lines_from_texts, ocr_total_size, ocr_validate_model_id};
use serde::Serialize;
use sha2::{Digest, Sha256};
use specta::Type;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Type, Clone)]
pub struct OcrInfo {
    pub id: String,
    pub name: String,
    /// Größe in Megabyte.
    pub size_mb: f64,
    pub downloaded: bool,
}

pub(crate) fn root(app: &AppHandle) -> Result<PathBuf, String> {
    crate::portable::app_data_dir(app).map(|d| d.join("ocr")).map_err(|e| e.to_string())
}

pub(crate) fn model_dir(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    ocr_validate_model_id(id)?;
    Ok(root(app)?.join(id))
}

pub(crate) fn is_downloaded(app: &AppHandle, id: &str) -> bool {
    model_dir(app, id).map(|d| d.join(".complete").exists()).unwrap_or(false)
}

#[tauri::command]
#[specta::specta]
pub fn ocr_list(app: AppHandle) -> Vec<OcrInfo> {
    ocr_catalog()
        .iter()
        .map(|e| OcrInfo {
            id: e.id.clone(),
            name: e.name.clone(),
            size_mb: ocr_total_size(e) as f64 / 1_000_000.0,
            downloaded: is_downloaded(&app, &e.id),
        })
        .collect()
}

#[tauri::command]
#[specta::specta]
pub fn ocr_is_downloaded(app: AppHandle, id: String) -> bool {
    is_downloaded(&app, &id)
}

#[derive(Serialize, Clone)]
struct Progress {
    id: String,
    done: f64,
    total: f64,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lädt ein OCR-Modell herunter (Datei für Datei, mit Größen- und Prüfsummenkontrolle) und markiert es als fertig.
#[tauri::command]
#[specta::specta]
pub async fn ocr_download(app: AppHandle, id: String) -> Result<(), String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    let entry = ocr_catalog().iter().find(|e| e.id == id).cloned().ok_or("unbekanntes Modell")?;
    let dir = model_dir(&app, &id)?;
    if dir.join(".complete").exists() {
        return Ok(());
    }
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let total = ocr_total_size(&entry) as f64;
    let mut done = 0f64;
    let client = reqwest::Client::new();
    for f in &entry.files {
        let path = dir.join(&f.name);
        let partial = dir.join(format!("{}.partial", f.name));
        let url = format!("https://huggingface.co/{}/resolve/{}/{}/{}", entry.repository, entry.revision, id, f.name);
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
                let _ = app.emit("ocr-progress", Progress { id: id.clone(), done: done + got as f64, total });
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
    let _ = app.emit("ocr-progress", Progress { id: id.clone(), done: total, total });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn ocr_delete(app: AppHandle, id: String) -> Result<(), String> {
    let dir = model_dir(&app, &id)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Session des OCR-Engines: ein Modell bleibt im Speicher, bis ein anderes geladen wird.
pub struct OcrSession {
    ocr: Option<rusto::RustO>,
    model_id: String,
}

static OCR_SESSION: Mutex<Option<OcrSession>> = Mutex::new(None);

#[tauri::command]
#[specta::specta]
pub async fn ocr_recognize(app: AppHandle, image_bytes: Vec<u8>, model_id: Option<String>) -> Result<Vec<String>, String> {
    let model_id = model_id.unwrap_or_else(|| "ppocrv6-tiny".to_string());
    tokio::task::spawn_blocking(move || {
        let dir = model_dir(&app, &model_id)?;
        if !is_downloaded(&app, &model_id) {
            return Err(format!("OCR-Modell {model_id} ist nicht heruntergeladen"));
        }
        let mut guard = OCR_SESSION.lock().map_err(|e| e.to_string())?;
        let needs_reload = guard.as_ref().is_none_or(|s| s.model_id != model_id || s.ocr.is_none());
        if needs_reload {
            rusto::init();
            let config = rusto::InitializeConfig::ppv6(
                dir.join("det.rten"),
                dir.join("rec.rten"),
                dir.join("dict.txt"),
            );
            let ocr = rusto::RustO::initialize(config).map_err(|e| format!("OCR-Init fehlgeschlagen: {e}"))?;
            *guard = Some(OcrSession { ocr: Some(ocr), model_id: model_id.clone() });
        }
        let session = guard.as_mut().ok_or("OCR nicht bereit")?;
        let ocr = session.ocr.as_mut().ok_or("OCR nicht bereit")?;
        let result = ocr
            .detect_text(&rusto::ImageSource::Bytes(image_bytes), &rusto::OcrRunOptions::default())
            .map_err(|e| format!("OCR-Fehler: {e}"))?;
        let mut texts = Vec::new();
        if let rusto::DetectTextResult::Structured(items) = result {
            for item in items {
                texts.push(item.text);
            }
        }
        Ok(ocr_lines_from_texts(texts))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_model_id_rejects_path_separators() {
        assert!(ocr_validate_model_id("a/b").is_err());
        assert!(ocr_validate_model_id("ppocrv6-tiny").is_ok());
    }
}

// ---------------------------------------------------------------- Backup / Restore

fn export_ocr_zip(app: &AppHandle, out: &PathBuf) -> Result<usize, String> {
    let installed: Vec<_> = ocr_catalog().iter().filter(|e| is_downloaded(app, &e.id)).collect();
    if installed.is_empty() {
        return Err("none_installed".to_string());
    }
    let file = File::create(out).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(BufWriter::new(file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .large_file(true);
    let mut buffer = vec![0u8; 1 << 20];
    for entry in &installed {
        let dir = model_dir(app, &entry.id)?;
        for f in &entry.files {
            zip.start_file(format!("{}/{}", entry.id, f.name), options).map_err(|e| e.to_string())?;
            let mut input = File::open(dir.join(&f.name)).map_err(|e| format!("{}: {e}", f.name))?;
            loop {
                let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                zip.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            }
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(installed.len())
}

fn import_ocr_zip(app: &AppHandle, path: &PathBuf) -> Result<Vec<String>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| "not_a_backup".to_string())?;
    let mut done = Vec::new();
    let mut buffer = vec![0u8; 1 << 20];
    for entry in ocr_catalog() {
        let complete = entry.files.iter().all(|f| archive.by_name(&format!("{}/{}", entry.id, f.name)).is_ok());
        if !complete { continue; }
        let dir = model_dir(app, &entry.id)?;
        let _ = std::fs::remove_file(dir.join(".complete"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for f in &entry.files {
            let mut input = archive.by_name(&format!("{}/{}", entry.id, f.name)).map_err(|e| e.to_string())?;
            if input.size() != f.size {
                return Err(format!("Datei {} hat die falsche Größe", f.name));
            }
            let partial = dir.join(format!("{}.partial", f.name));
            let mut out = File::create(&partial).map_err(|e| e.to_string())?;
            let mut hasher = Sha256::new();
            loop {
                let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                hasher.update(&buffer[..n]);
                out.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            }
            drop(out);
            let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if f.sha256.as_ref().is_some_and(|expected| !expected.eq_ignore_ascii_case(&hash)) {
                let _ = std::fs::remove_file(&partial);
                return Err(format!("Datei {} ist beschädigt (Prüfsumme)", f.name));
            }
            std::fs::rename(&partial, dir.join(&f.name)).map_err(|e| e.to_string())?;
        }
        std::fs::write(dir.join(".complete"), b"ok").map_err(|e| e.to_string())?;
        done.push(entry.id.clone());
    }
    if done.is_empty() {
        return Err("no_models_in_file".to_string());
    }
    Ok(done)
}

#[tauri::command]
#[specta::specta]
pub async fn ocr_backup_export(app: AppHandle) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = root(&app)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = dir.join("export.tmp");
        let result = export_ocr_zip(&app, &tmp)
            .and_then(|n| crate::backup::save_file(&app, &tmp, "murmel-ocr.zip").map(|_| n as u32));
        let _ = std::fs::remove_file(&tmp);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn ocr_backup_import(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = root(&app)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = crate::backup::pick_file_into(&app, &dir)?;
        let result = import_ocr_zip(&app, &tmp);
        let _ = std::fs::remove_file(&tmp);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
