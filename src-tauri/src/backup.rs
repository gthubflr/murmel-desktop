//! Export und Import der Einstellungen als verschlüsselte Datei und Sichern/Einlesen von
//! Modelldateien. Inhalt, Übernahme und Prüfung sind für Android und Desktop gleich. Nur das Holen
//! und Ablegen der Datei unterscheidet sich: Android verschlüsselt in Kotlin und nutzt den
//! Android-Dateidialog, Desktop verschlüsselt mit `murmel_logic::backup_encrypt` und nutzt den
//! Dateidialog des Plugins.

use crate::managers::model::ModelManager;
use crate::murmel_settings::{self, MurmelSettings};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Backup {
    format: u32,
    murmel: MurmelSettings,
    /// Gewähltes Sprachmodell (die Modelldatei selbst ist nicht enthalten).
    model: String,
}

/// Ergebnis des Imports: die übernommenen Einstellungen und ggf. ein Hinweis.
#[derive(Serialize, Type)]
pub struct ImportResult {
    pub settings: MurmelSettings,
    pub note: Option<String>,
}

fn check_password(password: &str) -> Result<(), String> {
    let min = murmel_logic::MIN_PASSWORD_CHARS;
    if password.chars().count() < min {
        return Err(format!("Das Passwort braucht mindestens {min} Zeichen"));
    }
    Ok(())
}

/// Der Inhalt der Sicherung als JSON (Klartext, vor dem Verschlüsseln).
fn build_json(app: &AppHandle) -> Result<String, String> {
    let backup = Backup {
        format: FORMAT,
        murmel: murmel_settings::current(),
        model: crate::settings::get_settings(app).selected_model,
    };
    serde_json::to_string(&backup).map_err(|e| e.to_string())
}

/// Übernimmt eine entschlüsselte Sicherung: Einstellungen speichern, Modell wählen.
fn apply(app: &AppHandle, json: &str) -> Result<ImportResult, String> {
    let backup: Backup =
        serde_json::from_str(json).map_err(|_| "Die Sicherung ist beschädigt".to_string())?;
    if backup.format == 0 || backup.format > FORMAT {
        return Err("Die Sicherung stammt von einer neueren Version".into());
    }
    // Fehlt ein Feld in der Sicherung (z. B. Verknüpfungen aus einer Android-Sicherung), bleibt der
    // bisherige Wert erhalten, statt vom Standard überschrieben zu werden.
    let missing = murmel_logic::missing_keys(json, "murmel", &["links", "key_links", "kasas", "kasa_auth", "tapo_email", "tapo_password"]);
    let mut incoming = backup.murmel;
    if missing.iter().any(|k| k == "links") {
        incoming.links = murmel_settings::current().links;
    }
    if missing.iter().any(|k| k == "kasa_auth") {
        incoming.kasa_auth = murmel_settings::current().kasa_auth;
    }
    if missing.iter().any(|k| k == "tapo_email") {
        incoming.tapo_email = murmel_settings::current().tapo_email;
    }
    if missing.iter().any(|k| k == "tapo_password") {
        incoming.tapo_password = murmel_settings::current().tapo_password;
    }
    if missing.iter().any(|k| k == "kasas") {
        incoming.kasas = murmel_settings::current().kasas;
    }
    if missing.iter().any(|k| k == "key_links") {
        incoming.key_links = murmel_settings::current().key_links;
    }
    let settings = murmel_settings::set_murmel_settings(app.clone(), incoming)?;
    let note = if backup.model.is_empty() {
        None
    } else {
        crate::commands::models::switch_active_model(app, &backup.model)
            .err()
            .map(|_| {
                format!(
                    "Das Modell „{}“ ist hier noch nicht geladen. Bitte unter „Modelle“ laden.",
                    backup.model
                )
            })
    };
    Ok(ImportResult { settings, note })
}

/// Eine eingelesene Modelldatei, noch im Zwischenspeicher: Name, Prüfsumme (SHA-256, klein
/// geschrieben) und Pfad der Zwischendatei.
struct Imported {
    name: String,
    sha256: String,
    tmp: std::path::PathBuf,
}

/// Prüft eine eingelesene Modelldatei und legt sie im Modellordner ab. Gehört sie zum Katalog,
/// muss die Prüfsumme stimmen. Gibt einen Hinweistext zurück.
fn finish_model_import(manager: &ModelManager, imported: Imported) -> Result<String, String> {
    let dir = manager.models_dir().to_path_buf();
    let tmp = imported.tmp;
    let discard = |reason: &str| {
        let _ = std::fs::remove_file(&tmp);
        Err(reason.to_string())
    };
    let name = imported.name;
    let valid_name = !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && (name.ends_with(".gguf") || name.ends_with(".bin"));
    if !valid_name {
        return discard("Das ist keine Modelldatei (.gguf oder .bin)");
    }
    let expected = crate::catalog::file_in_catalog(&name, None).and_then(|(descriptor, _)| {
        match &descriptor.source {
            crate::managers::model::ModelSource::HuggingFace { repo_id, .. } => {
                crate::catalog::mirror_fallbacks(&format!("{repo_id}/{name}"))
                    .into_iter()
                    .next()
                    .map(|m| m.sha256)
            }
            _ => None,
        }
    });
    let note = match expected {
        Some(sha) if !sha.eq_ignore_ascii_case(&imported.sha256) => {
            return discard("Prüfsumme stimmt nicht: Datei beschädigt oder falsche Datei");
        }
        Some(_) => "Prüfsumme bestätigt",
        None => "Unbekanntes Modell, Prüfsumme nicht prüfbar",
    };
    let target = dir.join(&name);
    if target.exists() {
        return discard("Ein Modell mit diesem Dateinamen gibt es schon");
    }
    std::fs::rename(&tmp, &target).map_err(|e| format!("Datei ablegen: {e}"))?;
    manager.rescan_local_models().map_err(|e| e.to_string())?;
    Ok(format!("„{name}“ eingelesen. {note}."))
}

// ---------------------------------------------------------------- Android

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use crate::android_bridge as bridge;

    #[derive(Deserialize)]
    struct KotlinImported {
        name: String,
        sha256: String,
        tmp: String,
    }

    pub fn export_backup(app: &AppHandle, password: &str) -> Result<(), String> {
        let json = build_json(app)?;
        let result = bridge::act_raw(
            app,
            "backupExport",
            serde_json::json!({ "json": json, "password": password }),
        )?;
        if result.ok {
            Ok(())
        } else {
            Err(result.message.unwrap_or_else(|| "Export fehlgeschlagen".into()))
        }
    }

    pub fn import_backup(app: &AppHandle, password: &str) -> Result<ImportResult, String> {
        let result =
            bridge::act_raw(app, "backupImport", serde_json::json!({ "password": password }))?;
        if !result.ok {
            return Err(result.message.unwrap_or_else(|| "Import fehlgeschlagen".into()));
        }
        apply(app, &result.json.ok_or("Die Datei ist leer")?)
    }

    pub fn export_model(app: &AppHandle, path: &Path, name: &str) -> Result<(), String> {
        let result = bridge::act_raw(
            app,
            "modelExport",
            serde_json::json!({ "path": path.to_string_lossy(), "name": name }),
        )?;
        if result.ok {
            Ok(())
        } else {
            Err(result.message.unwrap_or_else(|| "Sichern fehlgeschlagen".into()))
        }
    }

    /// Lässt eine Datei wählen und kopiert sie nach `dir`; gibt den Pfad der Kopie zurück.
    pub fn pick_into(app: &AppHandle, dir: &Path) -> Result<std::path::PathBuf, String> {
        let result = bridge::act_raw(
            app,
            "modelImport",
            serde_json::json!({ "dir": dir.to_string_lossy() }),
        )?;
        if !result.ok {
            return Err(result.message.unwrap_or_else(|| "Einlesen fehlgeschlagen".into()));
        }
        let k: KotlinImported = serde_json::from_str(&result.json.ok_or("Keine Antwort")?)
            .map_err(|_| "Antwort nicht lesbar".to_string())?;
        Ok(k.tmp.into())
    }

    pub fn import_model(app: &AppHandle, manager: &ModelManager) -> Result<String, String> {
        let result = bridge::act_raw(
            app,
            "modelImport",
            serde_json::json!({ "dir": manager.models_dir().to_string_lossy() }),
        )?;
        if !result.ok {
            return Err(result.message.unwrap_or_else(|| "Einlesen fehlgeschlagen".into()));
        }
        let k: KotlinImported = serde_json::from_str(&result.json.ok_or("Keine Antwort")?)
            .map_err(|_| "Antwort nicht lesbar".to_string())?;
        finish_model_import(
            manager,
            Imported { name: k.name, sha256: k.sha256, tmp: k.tmp.into() },
        )
    }
}

// ---------------------------------------------------------------- Desktop

#[cfg(not(target_os = "android"))]
mod desktop {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use tauri_plugin_dialog::DialogExt;

    /// Nur für Tests: `MURMEL_TEST_FILE` ersetzt den Dateidialog.
    fn test_file() -> Option<std::path::PathBuf> {
        crate::selftest_log::test_env("MURMEL_TEST_FILE").filter(|p| !p.is_empty()).map(Into::into)
    }

    pub fn export_backup(app: &AppHandle, password: &str) -> Result<(), String> {
        let json = build_json(app)?;
        let encrypted = murmel_logic::backup_encrypt(json.as_bytes(), password);
        let path = match test_file() {
            Some(path) => path,
            None => app
                .dialog()
                .file()
                .set_file_name("murmel-einstellungen.murmelbackup")
                .add_filter("Murmel-Sicherung", &["murmelbackup"])
                .blocking_save_file()
                .ok_or("Abgebrochen")?
                .into_path()
                .map_err(|e| e.to_string())?,
        };
        std::fs::write(path, encrypted).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))
    }

    pub fn import_backup(app: &AppHandle, password: &str) -> Result<ImportResult, String> {
        let path = match test_file() {
            Some(path) => path,
            None => app
                .dialog()
                .file()
                .add_filter("Murmel-Sicherung", &["murmelbackup"])
                .blocking_pick_file()
                .ok_or("Abgebrochen")?
                .into_path()
                .map_err(|e| e.to_string())?,
        };
        let data = std::fs::read(path).map_err(|_| "Datei lässt sich nicht lesen".to_string())?;
        let plain = murmel_logic::backup_decrypt(&data, password)
            .ok_or("Falsches Passwort oder keine Murmel-Sicherung")?;
        apply(app, &String::from_utf8(plain).map_err(|_| "Die Sicherung ist beschädigt")?)
    }

    pub fn export_model(app: &AppHandle, path: &Path, name: &str) -> Result<(), String> {
        let target = match test_file() {
            Some(path) => path,
            None => app
                .dialog()
                .file()
                .set_file_name(name)
                .blocking_save_file()
                .ok_or("Abgebrochen")?
                .into_path()
                .map_err(|e| e.to_string())?,
        };
        std::fs::copy(path, target).map(|_| ()).map_err(|e| format!("Sichern fehlgeschlagen: {e}"))
    }

    /// Lässt eine Datei wählen und kopiert sie nach `dir`; gibt den Pfad der Kopie zurück.
    pub fn pick_into(app: &AppHandle, dir: &Path) -> Result<std::path::PathBuf, String> {
        let source = match test_file() {
            Some(path) => path,
            None => app
                .dialog()
                .file()
                .add_filter("ZIP-Datei", &["zip"])
                .blocking_pick_file()
                .ok_or("Abgebrochen")?
                .into_path()
                .map_err(|e| e.to_string())?,
        };
        let tmp = dir.join("murmel-import.tmp");
        std::fs::copy(&source, &tmp).map_err(|e| format!("Datei lässt sich nicht lesen: {e}"))?;
        Ok(tmp)
    }

    pub fn import_model(app: &AppHandle, manager: &ModelManager) -> Result<String, String> {
        let source = match test_file() {
            Some(path) => path,
            None => app
                .dialog()
                .file()
                .add_filter("Modelldatei", &["gguf", "bin"])
                .blocking_pick_file()
                .ok_or("Abgebrochen")?
                .into_path()
                .map_err(|e| e.to_string())?,
        };
        let name = source
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Dateiname unbekannt")?
            .to_string();
        let tmp = manager.models_dir().join("murmel-import.tmp");
        let sha256 = copy_with_hash(&source, &tmp)
            .map_err(|e| format!("Datei lässt sich nicht lesen: {e}"))?;
        finish_model_import(manager, Imported { name, sha256, tmp })
    }

    /// Kopiert in 1-MB-Stücken und liefert dabei die SHA-256-Prüfsumme (kein ganzes Modell im Speicher).
    fn copy_with_hash(source: &Path, target: &Path) -> std::io::Result<String> {
        let mut input = std::fs::File::open(source)?;
        let mut output = std::fs::File::create(target)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
            output.write_all(&buffer[..n])?;
        }
        Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

#[cfg(target_os = "android")]
use android as platform;
#[cfg(not(target_os = "android"))]
use desktop as platform;

// ---------------------------------------------------------------- Dateien für andere Teile der App

/// Speichert die Datei `path` unter `name` an einem Ort nach Wahl (Dateidialog bzw. Android-Dokumentenauswahl).
pub fn save_file(app: &AppHandle, path: &Path, name: &str) -> Result<(), String> {
    platform::export_model(app, path, name)
}

/// Lässt eine Datei wählen und kopiert sie als temporäre Datei nach `dir`. Gibt deren Pfad zurück.
pub fn pick_file_into(app: &AppHandle, dir: &Path) -> Result<std::path::PathBuf, String> {
    platform::pick_into(app, dir)
}

// ---------------------------------------------------------------- Befehle (alle Systeme)

/// Fragt den Speicherort und schreibt die verschlüsselte Sicherung.
#[tauri::command]
#[specta::specta]
pub async fn export_backup(app: AppHandle, password: String) -> Result<(), String> {
    check_password(&password)?;
    tauri::async_runtime::spawn_blocking(move || platform::export_backup(&app, &password))
        .await
        .map_err(|e| e.to_string())?
}

/// Fragt die Datei, entschlüsselt sie und übernimmt die Einstellungen.
#[tauri::command]
#[specta::specta]
pub async fn import_backup(app: AppHandle, password: String) -> Result<ImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || platform::import_backup(&app, &password))
        .await
        .map_err(|e| e.to_string())?
}

/// Kopiert die Datei eines geladenen Modells an einen Ort deiner Wahl.
#[tauri::command]
#[specta::specta]
pub async fn export_model(app: AppHandle, model_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<Arc<ModelManager>>();
        let path = manager.get_model_path(&model_id).map_err(|e| e.to_string())?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Dateiname unbekannt")?
            .to_string();
        platform::export_model(&app, &path, &name)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Liest eine Modelldatei (.gguf/.bin) ein. Gehört sie zum Katalog, wird die Prüfsumme kontrolliert.
#[tauri::command]
#[specta::specta]
pub async fn import_model(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<Arc<ModelManager>>();
        platform::import_model(&app, &manager)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Nur für den Selbsttest (ohne Oberfläche): führt Export/Import mit dem Testpfad aus.
#[cfg(not(target_os = "android"))]
pub fn selftest_run(app: &AppHandle, spec: &murmel_logic::BackupSpec) -> Result<String, String> {
    match spec.op.as_str() {
        "export" => {
            check_password(&spec.password)?;
            platform::export_backup(app, &spec.password).map(|_| "exportiert".to_string())
        }
        "import" => platform::import_backup(app, &spec.password)
            .map(|r| format!("importiert, Hinweis: {:?}", r.note)),
        "export_model" => {
            let manager = app.state::<Arc<ModelManager>>();
            let path = manager.get_model_path(&spec.model_id).map_err(|e| e.to_string())?;
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("modell").to_string();
            platform::export_model(app, &path, &name).map(|_| "Modell gesichert".to_string())
        }
        "import_model" => {
            let manager = app.state::<Arc<ModelManager>>();
            platform::import_model(app, &manager)
        }
        other => Err(format!("unbekannte Aktion {other}")),
    }
}
