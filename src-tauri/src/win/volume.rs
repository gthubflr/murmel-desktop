//! „Ton stumm“ und „Ton wieder an“: die Hauptlautstärke merken, auf Null stellen und stumm schalten,
//! später auf den gemerkten Wert zurücksetzen.

use std::sync::Mutex;
use windows::Win32::{
    Media::Audio::{
        eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator,
    },
    System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
};

/// Lautstärke (0.0 bis 1.0) vor dem Stummschalten.
static SAVED: Mutex<Option<f32>> = Mutex::new(None);

/// Lautstärke, auf die ohne gemerkten Wert zurückgestellt wird.
const FALLBACK: f32 = 0.3;

fn endpoint() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("Audiogeräte nicht lesbar: {e}"))?;
        let device = devices
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|e| format!("Kein Wiedergabegerät: {e}"))?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .map_err(|e| format!("Lautstärke nicht erreichbar: {e}"))
    }
}

/// Merkt die Lautstärke (nur beim ersten Mal) und schaltet auf Null und stumm.
pub fn mute() -> Result<(), String> {
    let volume = endpoint()?;
    unsafe {
        let mut saved = SAVED.lock().map_err(|_| "Zustand nicht lesbar".to_string())?;
        if saved.is_none() {
            let level = volume.GetMasterVolumeLevelScalar().map_err(|e| e.to_string())?;
            *saved = Some(level);
        }
        volume.SetMasterVolumeLevelScalar(0.0, std::ptr::null()).map_err(|e| e.to_string())?;
        volume.SetMute(true, std::ptr::null()).map_err(|e| e.to_string())
    }
}

/// Hebt die Stummschaltung auf und stellt die gemerkte Lautstärke wieder her.
pub fn unmute() -> Result<(), String> {
    let volume = endpoint()?;
    unsafe {
        let mut saved = SAVED.lock().map_err(|_| "Zustand nicht lesbar".to_string())?;
        let level = match saved.take() {
            Some(level) => level,
            // Nichts gemerkt (z. B. nach einem Neustart von Murmel): eine Stimme ist nur zu hören, wenn nicht auf 0.
            None => volume
                .GetMasterVolumeLevelScalar()
                .map(|l| if l < 0.01 { FALLBACK } else { l })
                .unwrap_or(FALLBACK),
        };
        volume.SetMute(false, std::ptr::null()).map_err(|e| e.to_string())?;
        volume.SetMasterVolumeLevelScalar(level, std::ptr::null()).map_err(|e| e.to_string())
    }
}

/// Ändert die Hauptlautstärke um `percent` Prozentpunkte (negativ = leiser). Beim Lauterstellen wird
/// eine Stummschaltung aufgehoben; ein gemerkter Wert vom Stummschalten gilt danach nicht mehr.
pub fn change(percent: i32) -> Result<(), String> {
    let volume = endpoint()?;
    unsafe {
        let current = volume.GetMasterVolumeLevelScalar().map_err(|e| e.to_string())?;
        let wanted = (current + percent as f32 / 100.0).clamp(0.0, 1.0);
        if percent > 0 {
            volume.SetMute(false, std::ptr::null()).map_err(|e| e.to_string())?;
        }
        volume.SetMasterVolumeLevelScalar(wanted, std::ptr::null()).map_err(|e| e.to_string())?;
    }
    if let Ok(mut saved) = SAVED.lock() {
        *saved = None;
    }
    Ok(())
}

/// Stellt die Hauptlautstärke auf das Maximum und hebt eine Stummschaltung auf.
pub fn maximum() -> Result<(), String> {
    let volume = endpoint()?;
    unsafe {
        volume.SetMute(false, std::ptr::null()).map_err(|e| e.to_string())?;
        volume.SetMasterVolumeLevelScalar(1.0, std::ptr::null()).map_err(|e| e.to_string())?;
    }
    if let Ok(mut saved) = SAVED.lock() {
        *saved = None;
    }
    Ok(())
}

/// Stellt die Hauptlautstärke auf `percent` Prozent und hebt eine Stummschaltung auf.
pub fn set_percent(percent: i32) -> Result<(), String> {
    let volume = endpoint()?;
    unsafe {
        volume.SetMute(false, std::ptr::null()).map_err(|e| e.to_string())?;
        volume
            .SetMasterVolumeLevelScalar((percent as f32 / 100.0).clamp(0.0, 1.0), std::ptr::null())
            .map_err(|e| e.to_string())?;
    }
    if let Ok(mut saved) = SAVED.lock() {
        *saved = None;
    }
    Ok(())
}
