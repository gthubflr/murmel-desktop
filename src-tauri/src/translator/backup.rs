//! Sicherung aller in Murmel heruntergeladenen Modelle in eine gemeinsame ZIP-Datei (ohne Kompression, da die
//! Modelle schon dicht gepackt sind) und wieder zurück:
//! - Sprach- und Erkennungsmodelle (Modelle-Seite sowie Erkennungsmodell der Übersetzung wie Canary 180M Flash)
//! - Textübersetzer (Opus-MT, NLLB-200)
//! - Texterkennungsmodelle (PP-OCRv6 OCR)
//!
//! Beim Zurückspielen werden Größe und SHA-256-Prüfsumme gegen die eingebauten Kataloge kontrolliert; auch ältere
//! Sicherungen (`murmel-uebersetzer.zip` / `murmel-ocr.zip`) werden weiter erkannt.

use super::{catalog, is_downloaded, model_dir, root};
use crate::managers::model::{ModelManager, ModelSource};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

fn collect_asr_files(app: &AppHandle) -> Vec<(String, PathBuf)> {
    let manager = app.state::<Arc<ModelManager>>();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for m in manager.get_available_models() {
        if !m.is_downloaded || m.is_downloading {
            continue;
        }
        if let Ok(path) = manager.get_model_path(&m.id) {
            if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                if seen.insert(fname.to_string()) {
                    out.push((fname.to_string(), path));
                }
            }
        }
    }
    if let Some(det_path) = manager.language_detector_path() {
        if let Some(fname) = det_path.file_name().and_then(|n| n.to_str()) {
            if seen.insert(fname.to_string()) {
                out.push((fname.to_string(), det_path));
            }
        }
    }
    out
}

fn copy_into_zip<W: Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    zip_path: String,
    src_path: &Path,
    options: zip::write::SimpleFileOptions,
    buffer: &mut [u8],
) -> Result<(), String> {
    zip.start_file(&zip_path, options).map_err(|e| e.to_string())?;
    let mut input = File::open(src_path).map_err(|e| format!("{zip_path}: {e}"))?;
    loop {
        let n = input.read(buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        zip.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn export_zip(app: &AppHandle, out: &Path) -> Result<usize, String> {
    let asr_files = collect_asr_files(app);
    let installed_tr: Vec<_> = catalog().iter().filter(|e| is_downloaded(app, &e.id)).collect();
    let installed_ocr: Vec<_> = murmel_logic::ocr_catalog()
        .iter()
        .filter(|e| crate::ocr::is_downloaded(app, &e.id))
        .collect();

    let total = asr_files.len() + installed_tr.len() + installed_ocr.len();
    if total == 0 {
        return Err("none_installed".to_string());
    }

    let file = File::create(out).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(BufWriter::new(file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .large_file(true);
    let mut buffer = vec![0u8; 1 << 20];

    for (fname, path) in &asr_files {
        copy_into_zip(&mut zip, format!("asr/{fname}"), path, options, &mut buffer)?;
    }

    for entry in &installed_tr {
        let dir = model_dir(app, &entry.id)?;
        for f in &entry.files {
            copy_into_zip(
                &mut zip,
                format!("translators/{}/{}", entry.id, f.name),
                &dir.join(&f.name),
                options,
                &mut buffer,
            )?;
        }
    }

    for entry in &installed_ocr {
        let dir = crate::ocr::model_dir(app, &entry.id)?;
        for f in &entry.files {
            copy_into_zip(
                &mut zip,
                format!("ocr/{}/{}", entry.id, f.name),
                &dir.join(&f.name),
                options,
                &mut buffer,
            )?;
        }
    }

    zip.finish().map_err(|e| e.to_string())?;
    Ok(total)
}

fn expected_asr_sha256(name: &str) -> Option<String> {
    if let Some(det) = crate::catalog::LANGUAGE_DETECTOR.as_ref() {
        if det.filename == name {
            return crate::catalog::mirror_fallbacks(&format!("{}/{}", det.repo_id, det.filename))
                .into_iter()
                .next()
                .map(|m| m.sha256);
        }
    }
    crate::catalog::file_in_catalog(name, None).and_then(|(descriptor, _)| match &descriptor.source {
        ModelSource::HuggingFace { repo_id, .. } => {
            crate::catalog::mirror_fallbacks(&format!("{repo_id}/{name}"))
                .into_iter()
                .next()
                .map(|m| m.sha256)
        }
        _ => None,
    })
}

fn import_zip(app: &AppHandle, path: &Path) -> Result<Vec<String>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| "not_a_backup".to_string())?;
    let mut done = Vec::new();
    let mut buffer = vec![0u8; 1 << 20];

    // 1. Textübersetzer (sowohl "translators/<id>/..." als auch ältere "<id>/...").
    for entry in catalog() {
        let prefix = ["translators/", ""].into_iter().find(|p| {
            entry
                .files
                .iter()
                .all(|f| archive.by_name(&format!("{p}{}/{}", entry.id, f.name)).is_ok())
        });
        let Some(prefix) = prefix else {
            continue;
        };
        let dir = model_dir(app, &entry.id)?;
        let _ = std::fs::remove_file(dir.join(".complete"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for f in &entry.files {
            let mut input = archive
                .by_name(&format!("{prefix}{}/{}", entry.id, f.name))
                .map_err(|e| e.to_string())?;
            if input.size() != f.size {
                return Err(format!("Datei {} hat die falsche Größe", f.name));
            }
            let partial = dir.join(format!("{}.partial", f.name));
            let mut out = File::create(&partial).map_err(|e| e.to_string())?;
            let mut hasher = Sha256::new();
            loop {
                let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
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

    // 2. OCR-Modelle (sowohl "ocr/<id>/..." als auch ältere "<id>/...").
    for entry in murmel_logic::ocr_catalog() {
        let prefix = ["ocr/", ""].into_iter().find(|p| {
            entry
                .files
                .iter()
                .all(|f| archive.by_name(&format!("{p}{}/{}", entry.id, f.name)).is_ok())
        });
        let Some(prefix) = prefix else {
            continue;
        };
        let dir = crate::ocr::model_dir(app, &entry.id)?;
        let _ = std::fs::remove_file(dir.join(".complete"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for f in &entry.files {
            let mut input = archive
                .by_name(&format!("{prefix}{}/{}", entry.id, f.name))
                .map_err(|e| e.to_string())?;
            if input.size() != f.size {
                return Err(format!("Datei {} hat die falsche Größe", f.name));
            }
            let partial = dir.join(format!("{}.partial", f.name));
            let mut out = File::create(&partial).map_err(|e| e.to_string())?;
            let mut hasher = Sha256::new();
            loop {
                let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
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

    // 3. Sprach- und Erkennungsmodelle ("asr/<datei>.gguf" / ".bin").
    let mut asr_entries: Vec<(String, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(zf) = archive.by_index(i) {
            let raw_name = zf.name().to_string();
            if let Some(fname) = raw_name.strip_prefix("asr/") {
                let valid = !fname.is_empty()
                    && !fname.contains('/')
                    && !fname.contains('\\')
                    && !fname.contains("..")
                    && (fname.ends_with(".gguf") || fname.ends_with(".bin"));
                if valid {
                    let fname = fname.to_string();
                    asr_entries.push((raw_name, fname));
                }
            }
        }
    }
    if !asr_entries.is_empty() {
        let manager = app.state::<Arc<ModelManager>>();
        let models_dir = manager.models_dir().to_path_buf();
        std::fs::create_dir_all(&models_dir).map_err(|e| e.to_string())?;
        let mut imported_any_asr = false;
        for (zip_name, fname) in asr_entries {
            let mut input = archive.by_name(&zip_name).map_err(|e| e.to_string())?;
            let partial = models_dir.join(format!("{fname}.partial"));
            let mut out = File::create(&partial).map_err(|e| e.to_string())?;
            let mut hasher = Sha256::new();
            loop {
                let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                hasher.update(&buffer[..n]);
                out.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            }
            drop(out);
            let hash: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if let Some(expected) = expected_asr_sha256(&fname) {
                if !expected.eq_ignore_ascii_case(&hash) {
                    let _ = std::fs::remove_file(&partial);
                    return Err(format!("Datei {fname} ist beschädigt (Prüfsumme)"));
                }
            }
            std::fs::rename(&partial, models_dir.join(&fname)).map_err(|e| e.to_string())?;
            done.push(fname);
            imported_any_asr = true;
        }
        if imported_any_asr {
            manager.rescan_local_models().map_err(|e| e.to_string())?;
        }
    }

    if done.is_empty() {
        return Err("no_models_in_file".to_string());
    }
    Ok(done)
}

/// Sichert alle installierten Modelle (Erkennungsmodelle, Textübersetzer, OCR) in eine ZIP-Datei. Gibt die Anzahl zurück.
#[tauri::command]
#[specta::specta]
pub async fn translator_backup_export(app: AppHandle) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = root(&app)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = dir.join("export.tmp");
        let result = export_zip(&app, &tmp)
            .and_then(|n| crate::backup::save_file(&app, &tmp, "murmel-modelle.zip").map(|_| n as u32));
        let _ = std::fs::remove_file(&tmp);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Liest eine Modell-Sicherungs-ZIP ein und installiert alle enthaltenen Modelle. Gibt die Modell-IDs/Dateinamen zurück.
#[tauri::command]
#[specta::specta]
pub async fn translator_backup_import(app: AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = root(&app)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = crate::backup::pick_file_into(&app, &dir)?;
        let result = import_zip(&app, &tmp);
        let _ = std::fs::remove_file(&tmp);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
