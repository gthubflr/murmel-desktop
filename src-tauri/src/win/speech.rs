//! Sprachausgabe mit den Windows-Stimmen (WinRT `SpeechSynthesizer`), ohne Zusatzinstallation.
//! Liefert die Sprache als WAV-Daten, die der Player wie jede andere Datei abspielt.

use windows::core::HSTRING;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

/// Erzeugt die Sprache für `text`. Bevorzugt eine deutsche Stimme. `rate` und `pitch` wie in den
/// Einstellungen (0,5 bis 2, 1 = normal). Läuft blockierend und gehört auf einen eigenen Thread.
pub fn synthesize(text: &str, rate: f32, pitch: f32) -> Result<(Vec<u8>, String), String> {
    unsafe {
        // Schon initialisiert ist kein Fehler (S_FALSE bzw. anderer Modus).
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let fail = |what: &str, e: windows::core::Error| format!("Sprachausgabe ({what}): {e}");

    let synthesizer = SpeechSynthesizer::new().map_err(|e| fail("anlegen", e))?;
    let mut voice_name = String::from("Standardstimme");
    if let Ok(voices) = SpeechSynthesizer::AllVoices() {
        for voice in voices {
            let language = voice.Language().map(|l| l.to_string()).unwrap_or_default();
            if language.to_lowercase().starts_with("de") {
                if synthesizer.SetVoice(&voice).is_ok() {
                    voice_name = voice.DisplayName().map(|n| n.to_string()).unwrap_or(language);
                }
                break;
            }
        }
    }
    if let Ok(options) = synthesizer.Options() {
        let _ = options.SetSpeakingRate(f64::from(rate.clamp(0.5, 2.0)));
        let _ = options.SetAudioPitch(f64::from(pitch.clamp(0.5, 2.0)));
    }

    let stream = synthesizer
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .map_err(|e| fail("starten", e))?
        .get()
        .map_err(|e| fail("erzeugen", e))?;
    let size = stream.Size().map_err(|e| fail("Größe", e))? as u32;
    if size == 0 {
        return Err("Sprachausgabe: leere Antwort".to_string());
    }
    let input = stream.GetInputStreamAt(0).map_err(|e| fail("lesen", e))?;
    let reader = DataReader::CreateDataReader(&input).map_err(|e| fail("Leser", e))?;
    reader
        .LoadAsync(size)
        .map_err(|e| fail("laden", e))?
        .get()
        .map_err(|e| fail("laden", e))?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).map_err(|e| fail("Bytes", e))?;
    Ok((bytes, voice_name))
}
