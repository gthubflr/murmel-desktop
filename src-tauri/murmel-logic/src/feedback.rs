//! Rückmeldung auf Befehle ohne Ausgabegerät: Quittungstöne als Zahlenfolge, wechselnde Sätze für
//! die Sprachausgabe. Töne und Sätze entsprechen der Android-App (Chirps.kt, Feedback.kt).

/// Abtastrate der Quittungstöne.
pub const CHIRP_RATE: u32 = 22_050;

/// Quittungston als Zahlenfolge (−1…1, mono, [`CHIRP_RATE`]). `kind`: `ok`, `repeat`, sonst „fail“.
pub fn chirp_samples(kind: &str) -> Vec<f32> {
    match kind {
        "ok" => [glide(820.0, 1500.0, 60), silence(14), glide(1250.0, 2100.0, 95)].concat(),
        "repeat" => [
            glide(720.0, 960.0, 70),
            silence(20),
            glide(960.0, 1240.0, 70),
            silence(20),
            glide(1240.0, 900.0, 130),
        ]
        .concat(),
        _ => [glide(470.0, 340.0, 150), silence(30), glide(340.0, 215.0, 240)].concat(),
    }
}

/// Klingelton für Timer und Wecker: drei kurze Piepser, dann eine Pause (gut eine Sekunde).
pub fn alarm_samples() -> Vec<f32> {
    let beep = |ms: u32| glide(1320.0, 1320.0, ms);
    [beep(170), silence(90), beep(170), silence(90), beep(170), silence(350)].concat()
}

const VOLUME: f64 = 0.38;

fn frames(ms: u32) -> usize {
    (CHIRP_RATE * ms / 1000) as usize
}

fn silence(ms: u32) -> Vec<f32> {
    vec![0.0; frames(ms)]
}

/// Ein Ton, dessen Frequenz von `from` nach `to` Hertz gleitet, mit leichtem Vibrato, einem
/// leisen Oberton und kurzem Ein- und Ausblenden.
fn glide(from: f64, to: f64, ms: u32) -> Vec<f32> {
    let n = frames(ms);
    let fade = (n / 3).min((CHIRP_RATE * 12 / 1000) as usize);
    let rate = f64::from(CHIRP_RATE);
    let mut phase = 0.0f64;
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let vibrato = 1.0 + 0.012 * (2.0 * std::f64::consts::PI * 7.0 * t).sin();
            let freq = (from + (to - from) * t) * vibrato;
            phase += 2.0 * std::f64::consts::PI * freq / rate;
            let envelope = if i < fade {
                (std::f64::consts::FRAC_PI_2 * i as f64 / fade as f64).sin()
            } else if i > n - fade {
                (std::f64::consts::FRAC_PI_2 * (n - i) as f64 / fade as f64).sin()
            } else {
                1.0
            };
            let wave = (phase.sin() + 0.28 * (2.0 * phase).sin()) / 1.28 * envelope;
            (wave * VOLUME) as f32
        })
        .collect()
}

/// Verpackt Töne als WAV (16 Bit, mono), damit der Player sie wie eine Datei abspielen kann.
pub fn wav_bytes(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + samples.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // Größe des fmt-Blocks
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes()); // Bytes pro Sekunde
    wav.extend_from_slice(&2u16.to_le_bytes()); // Bytes pro Frame
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bit pro Wert
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        wav.extend_from_slice(&value.to_le_bytes());
    }
    wav
}

/// Bestätigungs- oder Wiederholungssatz, nie derselbe wie `last`. `seed` wählt (z. B. Zeit).
/// Für andere Arten: „Das geht nicht“.
pub fn pick_phrase(kind: &str, last: &str, seed: u64) -> String {
    const CONFIRMATIONS: &[&str] = &[
        "Befehl ausgeführt",
        "Verstanden",
        "Wird ausgeführt",
        "Erledigt",
        "Bestätigt",
        "Ausführung abgeschlossen",
        "Befehl bestätigt",
        "Programm ausgeführt",
    ];
    const REPEATS: &[&str] = &[
        "Bitte wiederholen",
        "Befehl nicht erkannt",
        "Eingabe unklar, bitte wiederholen",
        "Bitte noch einmal",
    ];
    let list = match kind {
        "ok" => CONFIRMATIONS,
        "repeat" => REPEATS,
        _ => return "Das geht nicht".to_string(),
    };
    let candidates: Vec<&&str> = list.iter().filter(|p| **p != last).collect();
    (*candidates[(seed % candidates.len() as u64) as usize]).to_string()
}

/// Was die Stimme sagt: bei `info` den Text, bei `fail` den Grund ohne den Klammerzusatz
/// „(gehört: …)“, sonst einen wechselnden Satz.
pub fn spoken_text(kind: &str, text: &str, last: &str, seed: u64) -> String {
    match kind {
        "info" => text.to_string(),
        "fail" => {
            let reason = text.split(" (").next().unwrap_or("").trim();
            if reason.is_empty() {
                "Das geht nicht".to_string()
            } else {
                reason.to_string()
            }
        }
        other => pick_phrase(other, last, seed),
    }
}

/// Farbart der Blase: `info` ist grün wie `ok`.
pub fn bubble_kind(kind: &str) -> &'static str {
    match kind {
        "ok" | "info" => "ok",
        "repeat" => "repeat",
        _ => "fail",
    }
}

/// Eine installierte Stimme (aus Windows) zur Auswahl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceCandidate {
    pub name: String,
    pub language: String,
    pub female: bool,
}

/// Welche Stimme soll sprechen? Eine gewählte Stimme (Name oder Teil davon) gewinnt. Sonst, oder
/// wenn sie nicht (mehr) installiert ist, die erste deutsche weibliche, dann irgendeine deutsche.
/// `None`, wenn keine deutsche Stimme da ist (dann bleibt die Windows-Standardstimme).
pub fn pick_voice(voices: &[VoiceCandidate], wanted: &str) -> Option<usize> {
    let wanted = wanted.trim().to_lowercase();
    if !wanted.is_empty() {
        if let Some(i) = voices.iter().position(|v| v.name.to_lowercase() == wanted) {
            return Some(i);
        }
        if let Some(i) = voices.iter().position(|v| v.name.to_lowercase().contains(&wanted)) {
            return Some(i);
        }
    }
    let german = |v: &VoiceCandidate| v.language.to_lowercase().starts_with("de");
    voices
        .iter()
        .position(|v| german(v) && v.female)
        .or_else(|| voices.iter().position(german))
}

#[cfg(test)]
mod tests {
    use super::{alarm_samples, pick_voice, VoiceCandidate, CHIRP_RATE};

    #[test]
    fn alarm_tone_is_audible_bounded_and_about_one_second() {
        let samples = alarm_samples();
        let seconds = samples.len() as f32 / CHIRP_RATE as f32;
        assert!((0.9..1.4).contains(&seconds), "Länge {seconds} s");
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.2 && peak <= 1.0, "Spitze {peak}");
        assert!(samples.iter().rev().take(2000).all(|s| s.abs() < 0.001), "endet mit Stille");
    }

    fn voice(name: &str, language: &str, female: bool) -> VoiceCandidate {
        VoiceCandidate { name: name.into(), language: language.into(), female }
    }

    fn voices() -> Vec<VoiceCandidate> {
        vec![
            voice("Microsoft Zira", "en-US", true),
            voice("Microsoft Stefan", "de-DE", false),
            voice("Microsoft Katja", "de-DE", true),
            voice("Microsoft Hedda", "de-DE", true),
        ]
    }

    #[test]
    fn a_chosen_voice_wins_even_if_it_is_male() {
        assert_eq!(pick_voice(&voices(), "Microsoft Stefan"), Some(1));
        assert_eq!(pick_voice(&voices(), "hedda"), Some(3), "Groß-/Kleinschreibung und Teilname");
    }

    #[test]
    fn without_a_choice_a_german_female_voice_is_preferred() {
        assert_eq!(pick_voice(&voices(), ""), Some(2));
    }

    #[test]
    fn an_unknown_choice_falls_back_to_the_default() {
        assert_eq!(pick_voice(&voices(), "Microsoft Gibtsnicht"), Some(2));
    }

    #[test]
    fn without_a_female_german_voice_any_german_one_is_used() {
        let only = vec![voice("Microsoft Zira", "en-US", true), voice("Microsoft Stefan", "de-DE", false)];
        assert_eq!(pick_voice(&only, ""), Some(1));
        assert_eq!(pick_voice(&[voice("Microsoft Zira", "en-US", true)], ""), None);
        assert_eq!(pick_voice(&[], ""), None);
    }

    use super::*;

    fn n(ms: u32) -> usize {
        (CHIRP_RATE * ms / 1000) as usize
    }

    #[test]
    fn chirp_lengths_match_the_android_tones() {
        assert_eq!(chirp_samples("ok").len(), n(60) + n(14) + n(95));
        assert_eq!(chirp_samples("repeat").len(), n(70) + n(20) + n(70) + n(20) + n(130));
        assert_eq!(chirp_samples("fail").len(), n(150) + n(30) + n(240));
    }

    #[test]
    fn unknown_kinds_sound_like_fail() {
        assert_eq!(chirp_samples("nonsense"), chirp_samples("fail"));
    }

    #[test]
    fn chirps_are_quiet_audible_and_start_and_end_softly() {
        for kind in ["ok", "repeat", "fail"] {
            let samples = chirp_samples(kind);
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak <= 0.4, "{kind}: zu laut ({peak})");
            assert!(peak > 0.2, "{kind}: fast stumm ({peak})");
            assert!(samples[0].abs() < 0.01, "{kind}: harter Anfang");
            assert!(samples[samples.len() - 1].abs() < 0.01, "{kind}: hartes Ende");
        }
    }

    #[test]
    fn wav_has_a_valid_header_and_size() {
        let wav = wav_bytes(&[0.0, 0.5, -0.5], 22_050);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 3 * 2);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 22_050);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
        // 0,5 als 16-Bit-Wert
        assert_eq!(i16::from_le_bytes(wav[46..48].try_into().unwrap()), 16383);
    }

    #[test]
    fn phrases_never_repeat_the_last_one() {
        for seed in 0..60 {
            let first = pick_phrase("ok", "", seed);
            for seed2 in 0..60 {
                assert_ne!(pick_phrase("ok", &first, seed2), first);
            }
            let again = pick_phrase("repeat", "Bitte wiederholen", seed);
            assert_ne!(again, "Bitte wiederholen");
        }
    }

    #[test]
    fn phrases_come_from_the_lists() {
        assert!(["Befehl ausgeführt", "Verstanden", "Wird ausgeführt", "Erledigt", "Bestätigt",
            "Ausführung abgeschlossen", "Befehl bestätigt", "Programm ausgeführt"]
            .contains(&pick_phrase("ok", "", 3).as_str()));
        assert_eq!(pick_phrase("fail", "", 0), "Das geht nicht");
    }

    #[test]
    fn spoken_text_by_kind() {
        assert_eq!(spoken_text("info", "Nächster Wecker: Mittwoch", "", 0), "Nächster Wecker: Mittwoch");
        assert_eq!(spoken_text("fail", "Welches Licht? (gehört: flur)", "", 0), "Welches Licht?");
        assert_eq!(spoken_text("fail", "", "", 0), "Das geht nicht");
        assert_eq!(spoken_text("fail", "Keine Lichter eingetragen", "", 0), "Keine Lichter eingetragen");
        assert!(!spoken_text("ok", "Home", "", 1).is_empty());
    }

    #[test]
    fn bubble_colors() {
        assert_eq!(bubble_kind("info"), "ok");
        assert_eq!(bubble_kind("ok"), "ok");
        assert_eq!(bubble_kind("repeat"), "repeat");
        assert_eq!(bubble_kind("irgendwas"), "fail");
    }
}
