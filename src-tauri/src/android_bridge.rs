//! Brücke zum Kotlin-Plugin `MurmelPlugin` (Android): Berechtigungen, schwebender
//! Knopf und Einfügen per Bedienungshilfe. Auf anderen Systemen sind alle
//! Funktionen leere Platzhalter.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;

/// Welche Berechtigungen und Dienste bereit sind.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct AndroidStatus {
    pub microphone: bool,
    pub notifications: bool,
    /// "Über anderen Apps anzeigen"
    pub overlay: bool,
    /// Bedienungshilfe-Dienst eingeschaltet und verbunden
    pub accessibility: bool,
    /// Von der Akku-Optimierung ausgenommen
    pub battery: bool,
    /// Kontakte lesen und anrufen erlaubt
    #[serde(default)]
    pub calls: bool,
    /// Kalender lesen erlaubt
    #[serde(default)]
    pub calendar: bool,
    /// Benachrichtigungszugriff für die Wiedergabeliste (zum ersten/letzten Lied)
    #[serde(default)]
    pub media_access: bool,
    /// Der schwebende Knopf (Vordergrunddienst) läuft
    pub running: bool,
    /// Ergebnis des letzten Einfügeversuchs, als Text (leer, wenn noch keiner lief)
    #[serde(default)]
    pub last_insert: Option<String>,
}

#[cfg(target_os = "android")]
mod imp {
    use super::*;
    use serde::de::DeserializeOwned;
    use tauri::{
        plugin::{Builder, PluginHandle, TauriPlugin},
        Manager, Wry,
    };

    struct Bridge(PluginHandle<Wry>);

    pub fn init() -> TauriPlugin<Wry> {
        Builder::<Wry>::new("murmel")
            .setup(|app, api| {
                let handle = api.register_android_plugin("app.murmel", "MurmelPlugin")?;
                app.manage(Bridge(handle));
                Ok(())
            })
            .build()
    }

    /// Ruft einen Befehl des Kotlin-Plugins auf. Blockiert bis zur Antwort und darf
    /// deshalb nie auf dem Hauptthread laufen.
    pub fn call<T: DeserializeOwned>(
        app: &AppHandle,
        command: &str,
        payload: serde_json::Value,
    ) -> Result<T, String> {
        let bridge = app
            .try_state::<Bridge>()
            .ok_or("Android-Plugin nicht geladen")?;
        bridge
            .0
            .run_mobile_plugin(command, payload)
            .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "android")]
pub use imp::init;

/// Wird von `MurmelPlugin.load` (Kotlin) aufgerufen und trägt JavaVM und Activity in
/// `ndk-context` ein. Ohne das stürzt die Audio-Bibliothek beim Öffnen des Mikrofons ab
/// ("android context was not initialized").
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_app_murmel_MurmelPlugin_nativeInit(
    env: jni::JNIEnv,
    _this: jni::objects::JObject,
    context: jni::objects::JObject,
) {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(&context)) else {
            eprintln!("murmel: Android-Kontext konnte nicht gelesen werden");
            return;
        };
        // SAFETY: Zeiger sind gültig; die globale Referenz wird absichtlich nie freigegeben.
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_java_vm_pointer().cast(),
                global.as_obj().as_raw().cast(),
            );
        }
        std::mem::forget(global);
    });
}

#[cfg(target_os = "android")]
fn call<T: serde::de::DeserializeOwned>(
    app: &AppHandle,
    command: &str,
    payload: serde_json::Value,
) -> Result<T, String> {
    imp::call(app, command, payload)
}

#[cfg(not(target_os = "android"))]
fn call<T>(_app: &AppHandle, _command: &str, _payload: serde_json::Value) -> Result<T, String> {
    Err("nur auf Android verfügbar".to_string())
}

/// Ergebnis des Einfügens (Wert von `PasteAccessibilityService.insert`).
pub const INSERTED: &str = "inserted";
pub const CLIPBOARD: &str = "clipboard";
pub const PASSWORD: &str = "password";

/// Fügt `text` ins fokussierte Eingabefeld ein. Liefert `inserted`, `clipboard`
/// (nur in der Zwischenablage), `password` (Passwortfeld, nichts eingefügt) oder
/// `no_service` (Bedienungshilfe aus).
pub fn insert_text(app: &AppHandle, text: &str) -> Result<String, String> {
    insert_text_with(app, text, None)
}

/// Wie [`insert_text`]; `method = Some("ime")` erzwingt die Eingabemethode (nur zum Testen).
pub fn insert_text_with(
    app: &AppHandle,
    text: &str,
    method: Option<&str>,
) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Response {
        result: String,
    }
    let response: Response = call(
        app,
        "insertText",
        serde_json::json!({ "text": text, "method": method }),
    )?;
    Ok(response.result)
}

/// Ergebnis eines Kotlin-Bausteins: `ok` und ggf. eine Meldung (Grund bei Fehler).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ActResult {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub message: Option<String>,
    /// Nutzdaten als Text (z. B. entschlüsselte Sicherung).
    #[serde(default)]
    pub json: Option<String>,
}

/// Wie [`act`], liefert aber das ganze Ergebnis (mit Meldung und Nutzdaten).
pub fn act_raw(app: &AppHandle, command: &str, payload: serde_json::Value) -> Result<ActResult, String> {
    call(app, command, payload)
}

/// Eine installierte, startbare App.
#[derive(Debug, Clone, Deserialize)]
pub struct AppEntry {
    pub label: String,
    pub pkg: String,
}

/// Führt einen einfachen Baustein aus (Taschenlampe, Medientaste, …). Ein Fehler der App
/// selbst kommt als `Err(Grund)`.
pub fn act(app: &AppHandle, command: &str, payload: serde_json::Value) -> Result<(), String> {
    let result: ActResult = call(app, command, payload)?;
    if result.ok {
        Ok(())
    } else {
        Err(result.message.unwrap_or_else(|| "Das geht nicht".to_string()))
    }
}

/// Wie [`act`], liefert aber die Antwort-Meldung (z. B. Weckerzeit) zurück.
pub fn act_message(app: &AppHandle, command: &str, payload: serde_json::Value) -> Result<String, String> {
    let result: ActResult = call(app, command, payload)?;
    if result.ok {
        Ok(result.message.unwrap_or_default())
    } else {
        Err(result.message.unwrap_or_else(|| "Das geht nicht".to_string()))
    }
}

/// Text und Auswahl des Eingabefelds mit Fokus (UTF-16-Einheiten, wie Android sie meldet).
pub struct FieldState {
    pub text: String,
    pub start: i32,
    pub end: i32,
}

/// Liest das Eingabefeld mit Fokus. Fehler, wenn keins da ist oder es ein Passwortfeld ist.
pub fn field_state(app: &AppHandle) -> Result<FieldState, String> {
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        ok: bool,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        text: String,
        #[serde(default = "unknown")]
        start: i32,
        #[serde(default = "unknown")]
        end: i32,
    }
    fn unknown() -> i32 {
        -1
    }
    let response: Response = call(app, "fieldState", serde_json::json!({}))?;
    if !response.ok {
        return Err(response.message.unwrap_or_else(|| "Kein Eingabefeld mit Fokus".to_string()));
    }
    Ok(FieldState { text: response.text, start: response.start, end: response.end })
}

/// Setzt Text und Auswahl des Eingabefelds mit Fokus.
pub fn set_field(app: &AppHandle, text: &str, start: usize, end: usize) -> Result<(), String> {
    act(app, "setField", serde_json::json!({ "text": text, "start": start, "end": end }))
}

/// Schaltet Shellys (Kennung, Passwort) ein oder aus. Liefert die Kennungen, die nicht
/// erreicht wurden.
pub fn shelly(app: &AppHandle, devices: &[(String, String)], on: bool) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        failed: Vec<String>,
    }
    let list: Vec<serde_json::Value> = devices
        .iter()
        .map(|(id, password)| serde_json::json!({ "id": id, "password": password }))
        .collect();
    let response: Response = call(app, "shelly", serde_json::json!({ "devices": list, "on": on }))?;
    Ok(response.failed)
}

/// Paketname der App im Vordergrund (leer, wenn unbekannt).
pub fn foreground_app(app: &AppHandle) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        pkg: String,
    }
    let response: Response = call(app, "foregroundApp", serde_json::json!({}))?;
    Ok(response.pkg)
}

/// Alle startbaren Apps mit Namen und Paketnamen.
pub fn list_apps(app: &AppHandle) -> Result<Vec<AppEntry>, String> {
    #[derive(Deserialize)]
    struct Response {
        apps: Vec<AppEntry>,
    }
    let response: Response = call(app, "listApps", serde_json::json!({}))?;
    Ok(response.apps)
}

/// Wurde die Aufnahme per langem Druck gestartet (Befehlsmodus)? Setzt den Merker zurück.
pub fn take_command_flag(app: &AppHandle) -> bool {
    #[derive(Deserialize)]
    struct Response {
        value: bool,
    }
    call::<Response>(app, "takeCommandFlag", serde_json::json!({}))
        .map(|r| r.value)
        .unwrap_or(false)
}

/// Sagt dem Knopf, ob ein langer Druck als Befehl gilt.
pub fn configure(app: &AppHandle, longpress: bool, clock_app: &str, calendar_app: &str, phone_app: &str, calendar_shift: bool, search_net: &str, host_suffix: &str) {
    let app = app.clone();
    let clock_app = clock_app.to_string();
    let calendar_app = calendar_app.to_string();
    let phone_app = phone_app.to_string();
    let search_net = search_net.to_string();
    let host_suffix = host_suffix.to_string();
    std::thread::spawn(move || {
        let _ignored: Result<serde_json::Value, String> = call(
            &app,
            "configure",
            serde_json::json!({
                "longpress": longpress, "clockApp": clock_app,
                "calendarApp": calendar_app, "phoneApp": phone_app, "calendarShift": calendar_shift,
                "searchNet": search_net, "hostSuffix": host_suffix
            }),
        );
    });
}

/// Prüfbericht der Shellys (Kennung, Name je Gerät) vom Kotlin-Teil. Blockiert bis zum Ergebnis.
pub fn shelly_check(app: &AppHandle, devices: &[(String, String)]) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        lines: Vec<String>,
    }
    let list: Vec<serde_json::Value> = devices
        .iter()
        .map(|(id, name)| serde_json::json!({ "id": id, "name": name }))
        .collect();
    let response: Response = call(app, "shellyCheck", serde_json::json!({ "devices": list }))?;
    Ok(response.lines)
}

/// Schaltet den Medienton stumm oder wieder ein (Android). Blockiert bis zur Antwort.
pub fn set_media_mute(app: &AppHandle, muted: bool) {
    let result: Result<serde_json::Value, String> =
        call(app, "setMute", serde_json::json!({ "muted": muted }));
    if let Err(e) = result {
        eprintln!("murmel: Medienton schalten fehlgeschlagen: {e}");
    }
}

/// Apps, die Timer und Wecker stellen können (Name, Paketname).
#[tauri::command]
#[specta::specta]
pub async fn android_clock_apps(app: AppHandle) -> Result<Vec<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[derive(Deserialize)]
        struct Response {
            apps: Vec<AppEntry>,
        }
        let response: Response = call(&app, "clockApps", serde_json::json!({}))?;
        Ok(response.apps.into_iter().map(|a| (a.label, a.pkg)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Apps für Kalender-Termine (`calendar`) bzw. Anrufe (`phone`): Name, Paketname.
#[tauri::command]
#[specta::specta]
pub async fn android_intent_apps(app: AppHandle, kind: String) -> Result<Vec<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[derive(Deserialize)]
        struct Response {
            apps: Vec<AppEntry>,
        }
        let response: Response = call(&app, "intentApps", serde_json::json!({ "kind": kind }))?;
        Ok(response.apps.into_iter().map(|a| (a.label, a.pkg)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Rückmeldung: Blase plus (je nach Einstellung) Ton, Stimme und Vibration.
/// `kind`: `ok`, `repeat`, `fail`. `mode`: `off`, `tones`, `voice`.
pub fn feedback(
    app: &AppHandle,
    kind: &str,
    text: &str,
    mode: &str,
    vibrate: bool,
    rate: f32,
    pitch: f32,
) {
    let _ignored: Result<serde_json::Value, String> = call(
        app,
        "feedback",
        serde_json::json!({
            "kind": kind, "text": text, "mode": mode,
            "vibrate": vibrate, "rate": rate, "pitch": pitch,
        }),
    );
}

/// Liest `text` mit der Android-Systemstimme der Sprache `lang` (z. B. "fr") vor. `voice` ist der Name einer
/// bestimmten Stimme (leer = Standard).
pub fn speak_text(app: &AppHandle, text: &str, lang: &str, voice: &str, rate: f32, pitch: f32) -> Result<(), String> {
    let _ignored: serde_json::Value = call(
        app,
        "speakText",
        serde_json::json!({ "text": text, "lang": lang, "voice": voice, "rate": rate, "pitch": pitch }),
    )?;
    Ok(())
}

/// Namen der Offline-Stimmen des Systems für die Sprache `lang`.
pub fn list_voices(app: &AppHandle, lang: &str) -> Result<Vec<String>, String> {
    let v: serde_json::Value = call(app, "listVoices", serde_json::json!({ "lang": lang }))?;
    Ok(v.get("voices")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_string)).collect())
        .unwrap_or_default())
}

/// Öffnet die Sprachausgabe-Einstellungen von Android (dort lassen sich Stimmen installieren).
pub fn open_voice_settings(app: &AppHandle) -> Result<(), String> {
    let _ignored: serde_json::Value = call(app, "openVoiceSettings", serde_json::json!({}))?;
    Ok(())
}

/// Meldet dem Knopf den Zustand (`idle`, `recording`, `transcribing`). Läuft in einem
/// eigenen Thread, weil der Aufruf blockiert und der Aufrufer der Hauptthread sein kann.
pub fn set_state(app: &AppHandle, state: &'static str) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _ignored: Result<serde_json::Value, String> =
            call(&app, "setState", serde_json::json!({ "state": state }));
    });
}

pub fn status(app: &AppHandle) -> Result<AndroidStatus, String> {
    call(app, "status", serde_json::json!({}))
}

fn request(app: &AppHandle, kind: &str) -> Result<(), String> {
    let _: serde_json::Value = call(app, "request", serde_json::json!({ "kind": kind }))?;
    Ok(())
}

fn set_overlay(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let command = if enabled { "startOverlay" } else { "stopOverlay" };
    let _: serde_json::Value = call(app, command, serde_json::json!({}))?;
    Ok(())
}

/// Test-Knopf in den Einstellungen: spielt die Rückmeldung `kind` (`ok`, `repeat`, `fail`)
/// mit den aktuellen Einstellungen.
#[tauri::command]
#[specta::specta]
pub async fn android_feedback_test(app: AppHandle, kind: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let s = crate::murmel_settings::current();
        let text = match kind.as_str() {
            "ok" => "Verstanden",
            "repeat" => "Bitte wiederholen",
            _ => "Das geht nicht",
        };
        feedback(
            &app,
            &kind,
            text,
            crate::voice_commands::mode_str(s.feedback),
            s.vibrate,
            s.speech_rate,
            s.speech_pitch,
        );
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn android_status(app: AppHandle) -> Result<AndroidStatus, String> {
    tauri::async_runtime::spawn_blocking(move || status(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// `kind`: microphone, notifications, overlay, accessibility, battery.
#[tauri::command]
#[specta::specta]
pub async fn android_request(app: AppHandle, kind: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || request(&app, &kind))
        .await
        .map_err(|e| e.to_string())?
}

/// Schwebenden Knopf (Vordergrunddienst) ein- oder ausschalten.
#[tauri::command]
#[specta::specta]
pub async fn android_overlay(app: AppHandle, enabled: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || set_overlay(&app, enabled))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn android_pick_image(app: AppHandle) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "android")]
    {
        let res = act_raw(&app, "pickImage", serde_json::json!({}))?;
        if !res.ok {
            return Err(res.message.unwrap_or_else(|| "Abgebrochen".into()));
        }
        let b64 = res.json.ok_or("Keine Bilddaten erhalten")?;
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("Nur unter Android verfügbar".into())
    }
}

#[tauri::command]
#[specta::specta]
pub async fn android_capture_image(app: AppHandle) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "android")]
    {
        let res = act_raw(&app, "captureImage", serde_json::json!({}))?;
        if !res.ok {
            return Err(res.message.unwrap_or_else(|| "Abgebrochen".into()));
        }
        let b64 = res.json.ok_or("Keine Bilddaten erhalten")?;
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("Nur unter Android verfügbar".into())
    }
}
