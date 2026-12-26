//! Sicherung der heruntergeladenen Übersetzungsmodelle: alle installierten Modelle in eine ZIP-Datei (ohne
//! Kompression, die Modelle sind schon dicht gepackt) und wieder zurück. Beim Zurückspielen wird jede Datei gegen
//! den Katalog geprüft (Name, Größe, Prüfsumme); fremde Einträge in der ZIP werden ignoriert.

use super::{catalog, is_downloaded, model_dir, root};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use tauri::AppHandle;

fn export_zip(app: &AppHandle, out: &Path) -> Result<usize, String> {
    let installed: Vec<_> = catalog().iter().filter(|e| is_downloaded(app, &e.id)).collect();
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
                if n == 0 {
                    break;
                }
                zip.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            }
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(installed.len())
}

fn import_zip(app: &AppHandle, path: &Path) -> Result<Vec<String>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(|_| "not_a_backup".to_string())?;
    let mut done = Vec::new();
    let mut buffer = vec![0u8; 1 << 20];
    for entry in catalog() {
        // Nur Modelle, von denen alle Dateien in der ZIP liegen.
        let complete = entry.files.iter().all(|f| archive.by_name(&format!("{}/{}", entry.id, f.name)).is_ok());
        if !complete {
            continue;
        }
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
    if done.is_empty() {
        return Err("no_models_in_file".to_string());
    }
    Ok(done)
}

/// Sichert alle installierten Übersetzungsmodelle in eine ZIP-Datei an einem Ort nach Wahl. Gibt die Anzahl zurück.
#[tauri::command]
#[specta::specta]
pub async fn translator_backup_export(app: AppHandle) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = root(&app)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tmp = dir.join("export.tmp");
        let result = export_zip(&app, &tmp)
            .and_then(|n| crate::backup::save_file(&app, &tmp, "murmel-uebersetzer.zip").map(|_| n as u32));
        let _ = std::fs::remove_file(&tmp);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Liest eine solche ZIP-Datei ein und installiert die enthaltenen Modelle. Gibt die Modell-IDs zurück.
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
