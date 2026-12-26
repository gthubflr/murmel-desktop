//! Murmel-eigene Einstellungen (Android-Oberfläche), getrennt von Handys Einstellungen.
//! Liegen als JSON im App-Datenordner und sind für die Aufnahme jederzeit lesbar.

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::RwLock;
use tauri::{AppHandle, Manager};

const FILE: &str = "murmel-settings.json";
pub const MIN_SILENCE_SECS: f32 = 0.5;
pub const MAX_SILENCE_SECS: f32 = 10.0;
const MIN_SPEECH: f32 = 0.5;
const MAX_SPEECH: f32 = 2.0;
const DEFAULT_KEYWORD: &str = "Computer";

/// Wie Murmel auf einen Befehl antwortet (zusätzlich zur Blase).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum FeedbackMode {
    /// Nur die Blase.
    Off,
    /// Kurze Quittungstöne.
    Tones,
    /// Sprachausgabe mit der Android-Systemstimme.
    Voice,
}

/// Eine schaltbare Steckdose (Kasa HS100/HS110, Tapo P110/P115): Bezeichnung, MAC-Adresse, optional
/// feste IP. Der Typ wird beim Schalten erkannt (erst Kasa, dann Tapo).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct KasaDevice {
    /// Bezeichnung, wie man sie spricht: „Stehlampe“.
    pub name: String,
    /// MAC-Adresse, z. B. `50:C7:BF:01:02:03` (Trennzeichen und Groß-/Kleinschreibung egal).
    pub mac: String,
    /// Feste IP-Adresse. Leer: Murmel sucht das Gerät über die MAC-Adresse im Heimnetz.
    pub ip: String,
}

/// Was bei einem abgelaufenen Timer oder Wecker zu hören ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum RingSound {
    /// Dreifacher Piepton.
    #[default]
    Beep,
    /// Sprachausgabe: „Timer abgelaufen“ bzw. die Weckzeit.
    Voice,
    /// Eigene Tondatei (wav, mp3, flac, ogg).
    File,
}

/// Ein schaltbares Licht (Shelly der neuen Generation, Ausgang 0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct ShellyDevice {
    /// Gerätekennung, z. B. `shelly1minig3-aabbccddeeff` (steht auch im Hostnamen).
    pub id: String,
    /// Bezeichnung, wie man sie spricht: „EG Flur“.
    pub name: String,
    /// Passwort (Benutzer `admin`); leer = keine Anmeldung.
    pub password: String,
}

impl Default for ShellyDevice {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), password: String::new() }
    }
}

/// Eine eigene Verknüpfung für „öffne …“: Sprechname und Ziel (.lnk, .exe, Ordner, Adresse).
/// Android ignoriert dieses Feld.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct LinkEntry {
    pub name: String,
    pub target: String,
}

/// Anfangs keine Lichter; sie werden in den Einstellungen eingetragen.
fn default_shellys() -> Vec<ShellyDevice> {
    Vec::new()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct MurmelSettings {
    /// Eigene Verknüpfungen (Windows): „öffne Arbeit“ startet das Ziel.
    pub links: Vec<LinkEntry>,
    /// Eigene Tastenkürzel (Windows): `name` wie gesprochen, `target` z. B. „Strg+E“.
    pub key_links: Vec<LinkEntry>,
    /// Uhr-App für Timer und Wecker (Paketname); leer = Android entscheidet bzw. fragt.
    pub clock_app: String,
    /// Kalender-App für Termine (Paketname); leer = Standard-Kalender.
    pub calendar_app: String,
    /// Zeit für Kalender-Apps ausgleichen, die den Zeitzonen-Versatz doppelt addieren (A-Kalender).
    pub calendar_shift: bool,
    /// Android: Medienton (Musik, Videos) stummschalten, solange Murmel zuhört.
    pub mute_listening: bool,
    /// Wie viele Kalender-Treffer vorgelesen werden (0 = alle gefundenen).
    pub calendar_read_count: u32,
    /// Netz, in dem nach Lichtern und Steckdosen gesucht wird (z. B. `192.168.1.0/24`), zusätzlich
    /// zu den Netzen der eigenen Schnittstellen. Leer: automatisch.
    pub search_net: String,
    /// Zusatz für Rechnernamen im Heimnetz (Shelly: `<Kennung>.<Zusatz>`). Leer: `local`.
    pub host_suffix: String,
    /// Telefon-App für Anrufe (Paketname); leer = Standard.
    pub phone_app: String,
    /// Lichter, die per Sprachbefehl geschaltet werden.
    pub shellys: Vec<ShellyDevice>,
    /// Kasa-Steckdosen, die per Sprachbefehl geschaltet werden (wie Lichter).
    pub kasas: Vec<KasaDevice>,
    /// Autorisierungswort für Steckdosen (z. B. „Sesam öffne dich“). Es muss im selben Satz
    /// wie der Schaltbefehl vorkommen. Leer: Steckdosen lassen sich nicht schalten.
    pub kasa_auth: String,
    /// TP-Link-Konto (E-Mail) für Tapo-Steckdosen P110/P115. Leer: Tapo wird nicht benutzt.
    pub tapo_email: String,
    /// Passwort dieses Kontos. Bleibt auf dem Gerät und gelangt nur als Hash zur Steckdose.
    pub tapo_password: String,
    /// Aufnahme endet automatisch nach Stille (statt durch erneutes Tippen).
    pub auto_stop: bool,
    /// So viele Sekunden Stille nach dem Sprechen beenden die Aufnahme.
    pub silence_secs: f32,
    /// Hauptschalter für Sprachbefehle. Aus = Befehle sind nicht nutzbar.
    pub commands_enabled: bool,
    /// Befehl per langem Druck auf den Knopf (er wird blau).
    pub cmd_longpress: bool,
    /// Befehl per Schlüsselwort als erstes Wort.
    pub cmd_keyword: bool,
    /// Das Schlüsselwort, Standard „Computer“.
    pub keyword: String,
    /// Rückmeldung per Ton: aus, Quittungstöne oder Sprachausgabe.
    pub feedback: FeedbackMode,
    /// Kurze Vibration als Rückmeldung.
    pub vibrate: bool,
    /// Sprechtempo der Sprachausgabe (0,5 bis 2).
    pub speech_rate: f32,
    /// Tonhöhe der Sprachausgabe (0,5 bis 2).
    pub speech_pitch: f32,
    /// Gewählte Stimme der Sprachausgabe (Windows, Anzeigename); leer = deutsche weibliche Stimme.
    pub speech_voice: String,
    /// Ton bei abgelaufenem Timer oder Wecker (Windows).
    pub ring_sound: RingSound,
    /// Eigene Tondatei für `RingSound::File`.
    pub ring_file: String,
    /// Wie oft der Ton gespielt wird, bevor das Klingeln von selbst endet (1 bis 20).
    pub ring_repeats: u32,
    /// Pause zwischen zwei Tönen in Sekunden (1 bis 30).
    pub ring_gap_secs: u32,
    /// Erkennungsmodell nur für den Bereich „Übersetzung“ (Modell-ID); leer = Canary 180M Flash.
    pub translate_stt_model: String,
    /// Eingabesprache der Übersetzung: Sprachcode oder „auto“ (nur mit Spracherkennung im Modell).
    pub translate_source: String,
    /// Zielsprache der Übersetzung (Sprachcode).
    pub translate_target: String,
    /// Gesprächsmodus: Sprache der ersten Person (Knopf A).
    pub conv_lang_a: String,
    /// Gesprächsmodus: Sprache der zweiten Person (Knopf B).
    pub conv_lang_b: String,
    /// Übersetzung vorlesen (Gesprächsmodus und Übersetzungsfeld).
    pub translate_speak: bool,
    /// Immer über den Textübersetzer gehen, auch wenn das Erkennungsmodell das Paar selbst kann.
    pub translate_force_text: bool,
    /// Modelle der Übersetzung nach dem Verlassen des Bereichs geladen lassen (braucht mehr Arbeitsspeicher).
    pub translate_keep_loaded: bool,
    /// Gewählte Stimme zum Vorlesen je Sprache (fehlt eine Sprache, nimmt das System seine Standardstimme).
    pub translate_voices: Vec<TranslateVoice>,
}

/// Stimme zum Vorlesen einer Sprache.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct TranslateVoice {
    pub lang: String,
    pub voice: String,
}

impl Default for MurmelSettings {
    fn default() -> Self {
        Self {
            links: Vec::new(),
            key_links: Vec::new(),
            clock_app: String::new(),
            calendar_app: String::new(),
            calendar_shift: false,
            mute_listening: false,
            calendar_read_count: 0,
            search_net: String::new(),
            host_suffix: "local".to_string(),
            phone_app: String::new(),
            shellys: default_shellys(),
            kasas: Vec::new(),
            kasa_auth: String::new(),
            tapo_email: String::new(),
            tapo_password: String::new(),
            auto_stop: false,
            silence_secs: 2.0,
            commands_enabled: false,
            cmd_longpress: true,
            cmd_keyword: true,
            keyword: DEFAULT_KEYWORD.to_string(),
            feedback: FeedbackMode::Tones,
            vibrate: false,
            speech_rate: 1.0,
            speech_pitch: 1.0,
            speech_voice: String::new(),
            ring_sound: RingSound::Beep,
            ring_file: String::new(),
            ring_repeats: 3,
            ring_gap_secs: 4,
            translate_stt_model: String::new(),
            translate_source: "de".to_string(),
            translate_target: "en".to_string(),
            conv_lang_a: "de".to_string(),
            conv_lang_b: "fr".to_string(),
            translate_speak: false,
            translate_force_text: false,
            translate_keep_loaded: false,
            translate_voices: Vec::new(),
        }
    }
}

impl MurmelSettings {
    fn clamped(mut self) -> Self {
        let defaults = Self::default();
        let fix = |value: f32, min: f32, max: f32, default: f32| {
            if value.is_finite() {
                value.clamp(min, max)
            } else {
                default
            }
        };
        self.silence_secs = fix(self.silence_secs, MIN_SILENCE_SECS, MAX_SILENCE_SECS, defaults.silence_secs);
        self.speech_rate = fix(self.speech_rate, MIN_SPEECH, MAX_SPEECH, defaults.speech_rate);
        self.ring_file = self.ring_file.trim().chars().take(500).collect();
        self.ring_repeats = self.ring_repeats.clamp(1, 20);
        self.ring_gap_secs = self.ring_gap_secs.clamp(1, 30);
        self.speech_voice = self.speech_voice.trim().chars().take(100).collect();
        let code = |v: &str, default: &str| -> String {
            let v: String = v.trim().chars().take(8).collect();
            if v.is_empty() { default.to_string() } else { v }
        };
        self.translate_stt_model = self.translate_stt_model.trim().chars().take(100).collect();
        self.translate_source = code(&self.translate_source, &defaults.translate_source);
        self.translate_target = code(&self.translate_target, &defaults.translate_target);
        self.conv_lang_a = code(&self.conv_lang_a, &defaults.conv_lang_a);
        self.conv_lang_b = code(&self.conv_lang_b, &defaults.conv_lang_b);
        self.translate_voices.retain(|v| !v.lang.trim().is_empty() && !v.voice.trim().is_empty());
        self.translate_voices.truncate(60);
        for v in &mut self.translate_voices {
            v.lang = v.lang.trim().chars().take(8).collect();
            v.voice = v.voice.trim().chars().take(200).collect();
        }
        self.speech_pitch = fix(self.speech_pitch, MIN_SPEECH, MAX_SPEECH, defaults.speech_pitch);
        for device in &mut self.shellys {
            device.id = device.id.trim().to_string();
            device.name = device.name.trim().to_string();
        }
        for device in &mut self.kasas {
            device.name = device.name.trim().to_string();
            device.mac = device.mac.trim().to_string();
            device.ip = device.ip.trim().to_string();
        }
        // Tapo-Steckdosen brauchen die feste IP; MAC oder IP genügt.
        self.kasas.retain(|d| !d.name.is_empty() && (!d.mac.is_empty() || !d.ip.is_empty()));
        self.kasas.truncate(40);
        self.kasa_auth = self.kasa_auth.trim().chars().take(100).collect();
        self.tapo_email = self.tapo_email.trim().chars().take(200).collect();
        self.tapo_password = self.tapo_password.chars().take(200).collect();
        self.calendar_read_count = self.calendar_read_count.min(50);
        self.search_net = self.search_net.trim().chars().take(40).collect();
        self.host_suffix = self.host_suffix.trim().trim_matches('.').chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).take(40).collect();
        self.shellys.retain(|d| !d.id.is_empty() && !d.name.is_empty());
        self.shellys.truncate(40);
        for link in &mut self.links {
            link.name = link.name.trim().to_string();
            link.target = link.target.trim().to_string();
        }
        self.links.retain(|l| !l.name.is_empty() && !l.target.is_empty());
        for link in &mut self.key_links {
            link.name = link.name.trim().to_string();
            link.target = link.target.trim().to_string();
        }
        // Ob die Kombination lesbar ist, zeigt die Oberfläche; beim Senden werden unlesbare und
        // gesperrte (Alt+F4) abgelehnt.
        self.key_links.retain(|l| !l.name.is_empty() && !l.target.is_empty());
        self.key_links.truncate(100);
        self.links.truncate(100);
        let keyword: String = self.keyword.trim().chars().take(30).collect();
        self.keyword = if keyword.is_empty() {
            DEFAULT_KEYWORD.to_string()
        } else {
            keyword
        };
        self
    }

    /// Schlüsselwörter für den Befehlsleser: das eingestellte, jeweils durch Komma getrennt.
    pub fn keywords(&self) -> Vec<String> {
        self.keyword
            .split(',')
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .collect()
    }
}

static CURRENT: Lazy<RwLock<MurmelSettings>> = Lazy::new(|| RwLock::new(MurmelSettings::default()));

/// Ersetzt die aktuellen Einstellungen nur im Speicher (Selbsttest), ohne zu speichern.
pub fn override_current(settings: MurmelSettings) {
    if let Ok(mut current) = CURRENT.write() {
        *current = settings;
    }
}

/// Aktuelle Einstellungen (für die Aufnahme).
pub fn current() -> MurmelSettings {
    CURRENT.read().map(|s| s.clone()).unwrap_or_default()
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok().map(|dir| dir.join(FILE))
}

/// Beim Start aus der Datei laden; fehlt oder defekt, gelten die Standardwerte.
pub fn load(app: &AppHandle) {
    let loaded = path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str::<MurmelSettings>(&raw).ok())
        .map(MurmelSettings::clamped)
        .unwrap_or_default();
    if let Ok(mut current) = CURRENT.write() {
        *current = loaded;
    }
}

/// Meldet dem Knopf (Kotlin), ob der lange Druck als Befehl gilt.
pub fn push_to_android(app: &AppHandle) {
    let s = current();
    crate::android_bridge::configure(app, s.commands_enabled && s.cmd_longpress,
        &s.clock_app,
        &s.calendar_app,
        &s.phone_app,
        s.calendar_shift,
        &murmel_logic::parse_search_net(&s.search_net)
            .map(|(network, prefix)| format!("{network}/{prefix}"))
            .unwrap_or_default(),
        &s.host_suffix,
    );
}

/// Die installierten Stimmen der Sprachausgabe (Anzeigenamen, deutsche zuerst). Nur Windows.
#[tauri::command]
#[specta::specta]
pub fn list_speech_voices() -> Vec<String> {
    #[cfg(windows)]
    {
        crate::win::speech::voice_names()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_murmel_settings() -> MurmelSettings {
    current()
}

#[tauri::command]
#[specta::specta]
pub fn set_murmel_settings(app: AppHandle, settings: MurmelSettings) -> Result<MurmelSettings, String> {
    let settings = settings.clamped();
    if let Ok(mut current) = CURRENT.write() {
        *current = settings.clone();
    }
    let path = path(&app).ok_or("Datenordner nicht gefunden")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner anlegen: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("Einstellungen speichern: {e}"))?;
    push_to_android(&app);
    Ok(settings)
}
