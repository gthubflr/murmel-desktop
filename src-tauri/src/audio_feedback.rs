use crate::audio_toolkit::audio::output_device_name;
use crate::settings::SoundTheme;
use crate::settings::{self, AppSettings};
use log::{debug, error, warn};
use rodio::cpal::traits::HostTrait;
use rodio::DeviceSinkBuilder;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use tauri::{AppHandle, Manager};

pub enum SoundType {
    Start,
    Stop,
}

fn resolve_sound_path(
    app: &AppHandle,
    settings: &AppSettings,
    sound_type: SoundType,
) -> Option<PathBuf> {
    let sound_file = get_sound_path(settings, sound_type);
    let base_dir = get_sound_base_dir(settings);
    match base_dir {
        tauri::path::BaseDirectory::AppData => {
            crate::portable::resolve_app_data(app, &sound_file).ok()
        }
        _ => app.path().resolve(&sound_file, base_dir).ok(),
    }
}

fn get_sound_path(settings: &AppSettings, sound_type: SoundType) -> String {
    match (settings.sound_theme, sound_type) {
        (SoundTheme::Custom, SoundType::Start) => "custom_start.wav".to_string(),
        (SoundTheme::Custom, SoundType::Stop) => "custom_stop.wav".to_string(),
        (_, SoundType::Start) => settings.sound_theme.to_start_path(),
        (_, SoundType::Stop) => settings.sound_theme.to_stop_path(),
    }
}

fn get_sound_base_dir(settings: &AppSettings) -> tauri::path::BaseDirectory {
    match settings.sound_theme {
        SoundTheme::Custom => tauri::path::BaseDirectory::AppData,
        _ => tauri::path::BaseDirectory::Resource,
    }
}

pub fn play_feedback_sound(app: &AppHandle, sound_type: SoundType) {
    let settings = settings::get_settings(app);
    if !settings.audio_feedback {
        return;
    }
    if let Some(path) = resolve_sound_path(app, &settings, sound_type) {
        play_sound_async(app, path);
    }
}

pub fn play_feedback_sound_blocking(app: &AppHandle, sound_type: SoundType) {
    let settings = settings::get_settings(app);
    if !settings.audio_feedback {
        return;
    }
    if let Some(path) = resolve_sound_path(app, &settings, sound_type) {
        play_sound_blocking(app, &path);
    }
}

pub fn play_test_sound(app: &AppHandle, sound_type: SoundType) {
    let settings = settings::get_settings(app);
    if let Some(path) = resolve_sound_path(app, &settings, sound_type) {
        play_sound_blocking(app, &path);
    }
}

fn play_sound_async(app: &AppHandle, path: PathBuf) {
    let app_handle = app.clone();
    thread::spawn(move || {
        if let Err(e) = play_sound_at_path(&app_handle, path.as_path()) {
            error!("Failed to play sound '{}': {}", path.display(), e);
        }
    });
}

fn play_sound_blocking(app: &AppHandle, path: &Path) {
    if let Err(e) = play_sound_at_path(app, path) {
        error!("Failed to play sound '{}': {}", path.display(), e);
    }
}

fn play_sound_at_path(app: &AppHandle, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let settings = settings::get_settings(app);
    let volume = settings.audio_feedback_volume;
    let selected_device = settings.selected_output_device.clone();
    play_audio_file(path, selected_device, volume)
}

fn play_audio_file(
    path: &std::path::Path,
    selected_device: Option<String>,
    volume: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = File::open(path)?;
    play_reader(BufReader::new(file), selected_device, volume, None)
}

/// Zähler für die Sprachausgabe: wer ihn erhöht, bricht alles ab, was davor begonnen wurde.
static SPEECH_GEN: AtomicU64 = AtomicU64::new(0);

/// Der aktuelle Stand des Zählers; vor dem Erzeugen der Sprache lesen und an [`play_speech_bytes`] geben.
pub fn speech_generation() -> u64 {
    SPEECH_GEN.load(Ordering::SeqCst)
}

/// Bricht die laufende (und jede schon angeforderte) Sprachausgabe ab.
pub fn stop_speech() {
    SPEECH_GEN.fetch_add(1, Ordering::SeqCst);
}

/// Wie [`play_wav_bytes`], aber mit [`stop_speech`] abbrechbar.
pub fn play_speech_bytes(app: &AppHandle, wav: Vec<u8>, generation: u64) -> Result<(), Box<dyn std::error::Error>> {
    if speech_generation() != generation {
        return Ok(());
    }
    let settings = settings::get_settings(app);
    play_reader(
        std::io::Cursor::new(wav),
        settings.selected_output_device.clone(),
        1.0,
        Some(generation),
    )
}

/// Spielt WAV-Daten aus dem Speicher auf dem gewählten Ausgabegerät (für Murmels Rückmeldung).
pub fn play_wav_bytes(app: &AppHandle, wav: Vec<u8>) -> Result<(), Box<dyn std::error::Error>> {
    let settings = settings::get_settings(app);
    play_reader(
        std::io::Cursor::new(wav),
        settings.selected_output_device.clone(),
        1.0,
        None,
    )
}

fn play_reader<R>(
    reader: R,
    selected_device: Option<String>,
    volume: f32,
    stop_generation: Option<u64>,
) -> Result<(), Box<dyn std::error::Error>>
where
    R: std::io::Read + std::io::Seek + Send + Sync + 'static,
{
    let sink_builder = if let Some(device_name) = selected_device {
        if device_name == "Default" {
            debug!("Using default device");
            DeviceSinkBuilder::from_default_device()?
        } else {
            let host = crate::audio_toolkit::get_cpal_host();
            let found_device = host
                .output_devices()?
                .find(|device| output_device_name(device).as_deref() == Some(&device_name));

            match found_device {
                Some(device) => DeviceSinkBuilder::from_device(device)?,
                None => {
                    warn!("Device '{}' not found, using default device", device_name);
                    DeviceSinkBuilder::from_default_device()?
                }
            }
        }
    } else {
        debug!("Using default device");
        DeviceSinkBuilder::from_default_device()?
    };

    // rodio defaults to a fixed 2048-frame buffer, which some Bluetooth
    // outputs reject (#2524).
    let device_sink = sink_builder
        .with_buffer_size(rodio::cpal::BufferSize::Default)
        .open_stream()?;
    let mixer = device_sink.mixer();

    let player = rodio::play(mixer, reader)?;
    player.set_volume(volume);
    match stop_generation {
        None => player.sleep_until_end(),
        Some(generation) => {
            // Alle 40 ms nachsehen, ob die Sprachausgabe abgebrochen wurde.
            while !player.empty() {
                if speech_generation() != generation {
                    player.stop();
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(40));
            }
        }
    }

    Ok(())
}
