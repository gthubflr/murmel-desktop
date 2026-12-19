//! Knopf „Geräte suchen und prüfen“: sucht Lichter und Steckdosen im Netz und meldet, was
//! gefunden und erreichbar ist (oder warum nicht). Für Windows und Android.

/// Sucht und prüft alle eingetragenen Shellys und Kasa-Steckdosen. Jede Zeile ist ein Satz.
#[tauri::command]
#[specta::specta]
pub async fn check_devices(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || Ok(report(&app)))
        .await
        .map_err(|e| e.to_string())?
}

/// Der Bericht selbst (blockiert, darf nicht auf dem Hauptthread laufen).
pub fn report(app: &tauri::AppHandle) -> Vec<String> {
    {
        let settings = crate::murmel_settings::current();
        let mut lines = Vec::new();
        let shellys: Vec<(String, String)> = settings
            .shellys
            .iter()
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect();
        #[cfg(windows)]
        {
            let _ = app;
            lines.extend(crate::shelly::check(&shellys));
        }
        #[cfg(target_os = "android")]
        {
            if !shellys.is_empty() {
                match crate::android_bridge::shelly_check(app, &shellys) {
                    Ok(report) => lines.extend(report),
                    Err(e) => lines.push(format!("Shelly: Prüfung fehlgeschlagen: {e}")),
                }
            }
        }
        #[cfg(not(any(windows, target_os = "android")))]
        {
            let _ = (app, &shellys);
        }
        if !settings.kasas.is_empty() {
            lines.extend(crate::kasa::diagnose(&settings.kasas));
        }
        if lines.is_empty() {
            lines.push("Keine Lichter und Steckdosen eingetragen.".to_string());
        }
        lines
    }
}
