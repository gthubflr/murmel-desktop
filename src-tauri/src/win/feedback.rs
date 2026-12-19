//! Rückmeldung auf Befehle unter Windows: Blase, dazu je nach Einstellung Quittungston oder
//! Sprachausgabe. Die Töne und Sätze kommen aus `murmel-logic` (wie unter Android).

use super::{bubble, speech};
use crate::murmel_settings::{FeedbackMode, MurmelSettings};
use murmel_logic::{bubble_kind, chirp_samples, spoken_text, wav_bytes, CHIRP_RATE};
use std::sync::Mutex;
use tauri::AppHandle;

/// Der zuletzt gesprochene Satz, damit sich Antworten nicht direkt wiederholen.
static LAST_PHRASE: Mutex<String> = Mutex::new(String::new());

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// Bei `MURMEL_MUTE=1` (Tests) wird nichts abgespielt, aber alles erzeugt und protokolliert.
fn muted() -> bool {
    crate::selftest_log::test_env("MURMEL_MUTE").is_some_and(|v| v == "1")
}

fn play(app: &AppHandle, wav: Vec<u8>, what: &str) {
    crate::selftest_log::line(&format!("{what}: {} Bytes WAV", wav.len()));
    if muted() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = crate::audio_feedback::play_wav_bytes(&app, wav) {
            log::warn!("Rückmeldung nicht abspielbar: {e}");
        }
    });
}

/// Wie [`play`], aber die Wiedergabe lässt sich mit `audio_feedback::stop_speech` abbrechen.
fn play_speech(app: &AppHandle, wav: Vec<u8>, what: &str, generation: u64) {
    crate::selftest_log::line(&format!("{what}: {} Bytes WAV", wav.len()));
    if muted() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = crate::audio_feedback::play_speech_bytes(&app, wav, generation) {
            log::warn!("Sprachausgabe nicht abspielbar: {e}");
        }
    });
}

fn play_tone(app: &AppHandle, kind: &str) {
    play(app, wav_bytes(&chirp_samples(kind), CHIRP_RATE), &format!("Ton {kind}"));
}

fn speak(app: &AppHandle, kind: &str, text: &str, settings: &MurmelSettings) {
    let (rate, pitch, voice) = (settings.speech_rate, settings.speech_pitch, settings.speech_voice.clone());
    let last = LAST_PHRASE.lock().map(|l| l.clone()).unwrap_or_default();
    let phrase = spoken_text(kind, text, &last, seed());
    if let Ok(mut l) = LAST_PHRASE.lock() {
        *l = phrase.clone();
    }
    let app = app.clone();
    let kind = kind.to_string();
    // Der Stand des Abbruch-Zählers vor dem Erzeugen: wer währenddessen „Stopp“ sagt, hört nichts mehr.
    let generation = crate::audio_feedback::speech_generation();
    std::thread::spawn(move || match speech::synthesize(&phrase, rate, pitch, &voice) {
        Ok((wav, voice)) => play_speech(&app, wav, &format!("Stimme {voice} sagt „{phrase}“"), generation),
        Err(e) => {
            // Keine Stimme: wenigstens der Ton.
            log::warn!("{e}");
            crate::selftest_log::line(&format!("Stimme nicht verfügbar: {e}"));
            play_tone(&app, &kind);
        }
    });
}

/// Der Klingelton für Timer und Wecker: Piepton, Sprachausgabe oder eigene Tondatei. Ist die
/// Datei nicht lesbar, klingelt der Piepton.
pub fn play_ring(app: &AppHandle, settings: &MurmelSettings, text: &str) {
    use crate::murmel_settings::RingSound;
    let beep = |app: &AppHandle| {
        play(app, wav_bytes(&murmel_logic::alarm_samples(), CHIRP_RATE), "Klingelton Piepton");
    };
    match settings.ring_sound {
        RingSound::Beep => beep(app),
        RingSound::Voice => {
            let (rate, pitch, voice) = (settings.speech_rate, settings.speech_pitch, settings.speech_voice.clone());
            let app = app.clone();
            let text = text.to_string();
            std::thread::spawn(move || match speech::synthesize(&text, rate, pitch, &voice) {
                Ok((wav, name)) => play(&app, wav, &format!("Klingelton Stimme {name}")),
                Err(e) => {
                    log::warn!("{e}");
                    play(&app, wav_bytes(&murmel_logic::alarm_samples(), CHIRP_RATE), "Klingelton Piepton");
                }
            });
        }
        RingSound::File => match std::fs::read(&settings.ring_file) {
            Ok(bytes) if !bytes.is_empty() => play(app, bytes, "Klingelton Datei"),
            _ => {
                crate::selftest_log::line("Klingeldatei nicht lesbar, es klingelt der Piepton");
                beep(app)
            }
        },
    }
}

/// Zeigt die Blase und gibt je nach Einstellung Ton oder Stimme aus. `kind`: `ok`, `info`,
/// `repeat`, `fail`.
pub fn show(app: &AppHandle, settings: &MurmelSettings, kind: &str, text: &str) {
    // „speak“: Ergebnisse, die der Nutzer ausdrücklich vorgelesen haben will (auch bei „Töne“).
    let (kind, mode) = if kind == "speak" { ("info", FeedbackMode::Voice) } else { (kind, settings.feedback) };
    let color = bubble_kind(kind);
    bubble::show(app, color, text);
    match mode {
        FeedbackMode::Off => {}
        FeedbackMode::Tones => play_tone(app, color),
        FeedbackMode::Voice => speak(app, kind, text, settings),
    }
}
