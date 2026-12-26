//! Sprachausgabe mit den Windows-Stimmen (WinRT `SpeechSynthesizer`), ohne Zusatzinstallation.
//! Liefert die Sprache als WAV-Daten, die der Player wie jede andere Datei abspielt.

use windows::core::HSTRING;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

/// Erzeugt die Sprache für `text`. Bevorzugt eine deutsche Stimme. `rate` und `pitch` wie in den
/// Einstellungen (0,5 bis 2, 1 = normal). Läuft blockierend und gehört auf einen eigenen Thread.
pub fn synthesize(
    text: &str,
    rate: f32,
    pitch: f32,
    wanted_voice: &str,
) -> Result<(Vec<u8>, String), String> {
    run(text, rate, pitch, &|_, candidates| murmel_logic::pick_voice(candidates, wanted_voice))
}

/// Wie `synthesize`, aber mit einer Stimme der Sprache `lang` (z. B. "fr"). `wanted` ist der Anzeigename einer
/// bestimmten Stimme (leer = die erste dieser Sprache). Gibt es keine, ist das ein Fehler mit Hinweis, statt mit einer
/// falschen Stimme zu sprechen.
pub fn synthesize_for_language(
    text: &str,
    rate: f32,
    pitch: f32,
    lang: &str,
    wanted: &str,
) -> Result<(Vec<u8>, String), String> {
    let lang = lang.to_ascii_lowercase();
    let found = std::cell::Cell::new(false);
    let result = run(text, rate, pitch, &|_, candidates| {
        let matching = |c: &murmel_logic::VoiceCandidate| {
            let l = c.language.to_ascii_lowercase();
            l == lang || l.starts_with(&format!("{lang}-"))
        };
        let i = candidates
            .iter()
            .position(|c| matching(c) && !wanted.is_empty() && c.name == wanted)
            .or_else(|| candidates.iter().position(matching));
        found.set(i.is_some());
        i
    });
    if !found.get() {
        return Err(format!("Keine Windows-Stimme für die Sprache „{lang}“ installiert"));
    }
    result
}

/// Anzeigenamen der installierten Stimmen für die Sprache `lang`.
pub fn voices_for_language(lang: &str) -> Vec<String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let lang = lang.to_ascii_lowercase();
    let Ok(voices) = SpeechSynthesizer::AllVoices() else { return Vec::new() };
    let voices: Vec<_> = voices.into_iter().collect();
    let mut names: Vec<String> = candidates(&voices)
        .into_iter()
        .filter(|c| {
            let l = c.language.to_ascii_lowercase();
            l == lang || l.starts_with(&format!("{lang}-"))
        })
        .map(|c| c.name)
        .collect();
    names.sort();
    names.dedup();
    names
}

fn run(
    text: &str,
    rate: f32,
    pitch: f32,
    choose: &dyn Fn(&[windows::Media::SpeechSynthesis::VoiceInformation], &[murmel_logic::VoiceCandidate]) -> Option<usize>,
) -> Result<(Vec<u8>, String), String> {
    unsafe {
        // Schon initialisiert ist kein Fehler (S_FALSE bzw. anderer Modus).
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let fail = |what: &str, e: windows::core::Error| format!("Sprachausgabe ({what}): {e}");

    let synthesizer = SpeechSynthesizer::new().map_err(|e| fail("anlegen", e))?;
    let mut voice_name = String::from("Standardstimme");
    if let Ok(voices) = SpeechSynthesizer::AllVoices() {
        let voices: Vec<_> = voices.into_iter().collect();
        let candidates = candidates(&voices);
        if let Some(i) = choose(&voices, &candidates) {
            if synthesizer.SetVoice(&voices[i]).is_ok() {
                voice_name = candidates[i].name.clone();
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

fn candidates(voices: &[windows::Media::SpeechSynthesis::VoiceInformation]) -> Vec<murmel_logic::VoiceCandidate> {
    use windows::Media::SpeechSynthesis::VoiceGender;
    voices
        .iter()
        .map(|v| murmel_logic::VoiceCandidate {
            name: v.DisplayName().map(|n| n.to_string()).unwrap_or_default(),
            language: v.Language().map(|l| l.to_string()).unwrap_or_default(),
            female: v.Gender().is_ok_and(|g| g == VoiceGender::Female),
        })
        .collect()
}

/// Anzeigenamen aller installierten Stimmen, deutsche zuerst.
pub fn voice_names() -> Vec<String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let Ok(voices) = SpeechSynthesizer::AllVoices() else { return Vec::new() };
    let voices: Vec<_> = voices.into_iter().collect();
    let mut list = candidates(&voices);
    list.sort_by_key(|v| !v.language.to_lowercase().starts_with("de"));
    list.into_iter().map(|v| v.name).filter(|n| !n.is_empty()).collect()
}
