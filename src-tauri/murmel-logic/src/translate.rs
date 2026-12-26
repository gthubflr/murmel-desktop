//! Übersetzung: Wegwahl (direkt über das Erkennungsmodell oder Erkennen + Textübersetzer), Sprachlisten,
//! Gesprächsrichtung und Sprachcodes. Reine Logik, ohne Modelle und ohne Oberfläche.
//!
//! Sprachen sind zweibuchstabige Codes (ISO 639-1, z. B. "de"). Fähigkeiten kommen aus den Modellen, nicht
//! aus festen Listen: das Erkennungsmodell nennt seine Sprachen und erlaubten Paare, der Textübersetzer seine
//! Sprachen.

/// Fähigkeiten eines Erkennungsmodells (aus dem Katalog).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SttCaps {
    /// Sprachen, die das Modell versteht.
    pub languages: Vec<String>,
    /// Das Modell erkennt die gesprochene Sprache selbst.
    pub detects_language: bool,
    /// Paare (Quelle, Ziel), die das Modell selbst übersetzen kann. Leer = keine eigene Übersetzung.
    pub pairs: Vec<(String, String)>,
}

/// Fähigkeiten des Textübersetzers (None = keiner installiert).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextCaps {
    pub languages: Vec<String>,
}

/// Wie eine Anfrage ausgeführt wird.
#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    /// Quelle und Ziel gleich: nur erkennen (Diktat).
    Dictate { language: String },
    /// Das Erkennungsmodell übersetzt selbst (ein Schritt).
    Direct { source: String, target: String },
    /// Erst erkennen, dann den Text übersetzen. `source` ist None, wenn die Sprache erst erkannt wird.
    TwoStep { source: Option<String>, target: String },
    /// Nur Text übersetzen (eingefügter Text, keine Aufnahme).
    TextOnly { source: Option<String>, target: String },
    Impossible(Reason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// "Automatisch", aber das Erkennungsmodell erkennt keine Sprache.
    NeedSourceLanguage,
    /// Das Erkennungsmodell versteht die Quellsprache nicht.
    SourceNotSupported,
    /// Das Paar geht nur mit einem Textübersetzer, und der ist nicht installiert.
    NeedTextTranslator,
    /// Der Textübersetzer kennt Quelle oder Ziel nicht.
    LanguageNotSupported,
}

fn has(list: &[String], code: &str) -> bool {
    list.iter().any(|l| l == code)
}

/// Wählt den Weg für eine Aufnahme. `source` None = automatisch. `force_text`: immer über den Textübersetzer.
pub fn plan(source: Option<&str>, target: &str, stt: &SttCaps, text: Option<&TextCaps>, force_text: bool) -> Plan {
    let Some(src) = source else {
        // Automatisch: nur mit Spracherkennung, dann geht es immer über den Text.
        if !stt.detects_language {
            return Plan::Impossible(Reason::NeedSourceLanguage);
        }
        return match text {
            Some(t) if has(&t.languages, target) => Plan::TwoStep { source: None, target: target.to_string() },
            Some(_) => Plan::Impossible(Reason::LanguageNotSupported),
            None => Plan::Impossible(Reason::NeedTextTranslator),
        };
    };
    if !has(&stt.languages, src) {
        return Plan::Impossible(Reason::SourceNotSupported);
    }
    if src == target {
        return Plan::Dictate { language: src.to_string() };
    }
    let direct = stt.pairs.iter().any(|(a, b)| a == src && b == target);
    if direct && !(force_text && text.is_some_and(|t| has(&t.languages, src) && has(&t.languages, target))) {
        return Plan::Direct { source: src.to_string(), target: target.to_string() };
    }
    match text {
        Some(t) if has(&t.languages, src) && has(&t.languages, target) => {
            Plan::TwoStep { source: Some(src.to_string()), target: target.to_string() }
        }
        Some(_) if direct => Plan::Direct { source: src.to_string(), target: target.to_string() },
        Some(_) => Plan::Impossible(Reason::LanguageNotSupported),
        None if direct => Plan::Direct { source: src.to_string(), target: target.to_string() },
        None => Plan::Impossible(Reason::NeedTextTranslator),
    }
}

/// Wählt den Weg für eingefügten Text (keine Aufnahme).
pub fn plan_text(source: Option<&str>, target: &str, text: Option<&TextCaps>) -> Plan {
    let Some(t) = text else { return Plan::Impossible(Reason::NeedTextTranslator) };
    if !has(&t.languages, target) || source.is_some_and(|s| !has(&t.languages, s)) {
        return Plan::Impossible(Reason::LanguageNotSupported);
    }
    if source == Some(target) {
        return Plan::Dictate { language: target.to_string() };
    }
    Plan::TextOnly { source: source.map(str::to_string), target: target.to_string() }
}

fn sorted_unique(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
}

/// Mögliche Eingabesprachen: alles, was das Erkennungsmodell versteht.
pub fn source_languages(stt: &SttCaps) -> Vec<String> {
    sorted_unique(stt.languages.clone())
}

/// Mögliche Zielsprachen zu einer Eingabesprache (None = automatisch).
pub fn target_languages(source: Option<&str>, stt: &SttCaps, text: Option<&TextCaps>) -> Vec<String> {
    let mut out = Vec::new();
    match source {
        Some(s) => {
            out.push(s.to_string());
            out.extend(stt.pairs.iter().filter(|(a, _)| a == s).map(|(_, b)| b.clone()));
            if let Some(t) = text {
                if has(&t.languages, s) {
                    out.extend(t.languages.iter().cloned());
                }
            }
        }
        None => {
            if stt.detects_language {
                if let Some(t) = text {
                    out.extend(t.languages.iter().cloned());
                }
            }
        }
    }
    sorted_unique(out)
}

/// Gesprächsmodus: Der Knopf von A nimmt A auf und zeigt B (und umgekehrt). Gibt (Quelle, Ziel).
pub fn conversation_turn<'a>(lang_a: &'a str, lang_b: &'a str, speaker_is_a: bool) -> (&'a str, &'a str) {
    if speaker_is_a { (lang_a, lang_b) } else { (lang_b, lang_a) }
}

/// Sprachcode des Textübersetzers NLLB-200 zu einem zweibuchstabigen Code (EU-Sprachen, dazu ru und uk).
pub fn nllb_code(code: &str) -> Option<&'static str> {
    Some(match code {
        "bg" => "bul_Cyrl",
        "cs" => "ces_Latn",
        "da" => "dan_Latn",
        "de" => "deu_Latn",
        "el" => "ell_Grek",
        "en" => "eng_Latn",
        "es" => "spa_Latn",
        "et" => "est_Latn",
        "fi" => "fin_Latn",
        "fr" => "fra_Latn",
        "ga" => "gle_Latn",
        "hr" => "hrv_Latn",
        "hu" => "hun_Latn",
        "it" => "ita_Latn",
        "lt" => "lit_Latn",
        "lv" => "lvs_Latn",
        "mt" => "mlt_Latn",
        "nl" => "nld_Latn",
        "pl" => "pol_Latn",
        "pt" => "por_Latn",
        "ro" => "ron_Latn",
        "sk" => "slk_Latn",
        "sl" => "slv_Latn",
        "sv" => "swe_Latn",
        "ru" => "rus_Cyrl",
        "uk" => "ukr_Cyrl",
        _ => return None,
    })
}

/// Passt die Einstellungen an die Fähigkeiten an: unbekannte Sprachen werden durch eine gültige ersetzt.
/// Gibt (Quelle, Ziel) zurück; Quelle None = automatisch.
pub fn sanitize_pair(
    source: Option<&str>,
    target: &str,
    stt: &SttCaps,
    text: Option<&TextCaps>,
) -> (Option<String>, String) {
    let src: Option<String> = match source {
        Some(s) if has(&stt.languages, s) => Some(s.to_string()),
        None if stt.detects_language && text.is_some() => None,
        _ => stt.languages.first().cloned(),
    };
    let targets = target_languages(src.as_deref(), stt, text);
    let tgt = if has(&targets, target) {
        target.to_string()
    } else {
        targets.first().cloned().unwrap_or_else(|| target.to_string())
    };
    (src, tgt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    /// Canary 180M Flash: de/en/es/fr, Paare nur mit Englisch, keine Spracherkennung.
    fn canary() -> SttCaps {
        SttCaps {
            languages: s(&["en", "de", "es", "fr"]),
            detects_language: false,
            pairs: pairs(&[("en", "de"), ("de", "en"), ("en", "es"), ("es", "en"), ("en", "fr"), ("fr", "en")]),
        }
    }
    /// Nano: erkennt die Sprache, übersetzt nicht.
    fn nano() -> SttCaps {
        SttCaps { languages: s(&["en", "fr", "de", "it", "es"]), detects_language: true, pairs: vec![] }
    }
    fn nllb() -> TextCaps {
        TextCaps { languages: s(&["en", "fr", "de", "it", "es", "pl"]) }
    }

    #[test]
    fn gleiche_sprache_ist_diktat() {
        assert_eq!(plan(Some("de"), "de", &canary(), None, false), Plan::Dictate { language: "de".into() });
    }

    #[test]
    fn paar_mit_englisch_geht_direkt() {
        assert_eq!(
            plan(Some("fr"), "en", &canary(), Some(&nllb()), false),
            Plan::Direct { source: "fr".into(), target: "en".into() }
        );
    }

    #[test]
    fn franzoesisch_deutsch_geht_ueber_den_text() {
        assert_eq!(
            plan(Some("fr"), "de", &canary(), Some(&nllb()), false),
            Plan::TwoStep { source: Some("fr".into()), target: "de".into() }
        );
    }

    #[test]
    fn ohne_textuebersetzer_ist_franzoesisch_deutsch_unmoeglich() {
        assert_eq!(plan(Some("fr"), "de", &canary(), None, false), Plan::Impossible(Reason::NeedTextTranslator));
    }

    #[test]
    fn erzwungen_ueber_den_text_auch_bei_direktem_paar() {
        assert_eq!(
            plan(Some("fr"), "en", &canary(), Some(&nllb()), true),
            Plan::TwoStep { source: Some("fr".into()), target: "en".into() }
        );
    }

    #[test]
    fn erzwungen_ohne_textuebersetzer_nimmt_den_direkten_weg() {
        assert_eq!(
            plan(Some("fr"), "en", &canary(), None, true),
            Plan::Direct { source: "fr".into(), target: "en".into() }
        );
    }

    #[test]
    fn textuebersetzer_kennt_die_sprache_nicht_aber_direkt_geht() {
        let eng = TextCaps { languages: s(&["en"]) };
        assert_eq!(
            plan(Some("de"), "en", &canary(), Some(&eng), true),
            Plan::Direct { source: "de".into(), target: "en".into() }
        );
    }

    #[test]
    fn automatisch_braucht_spracherkennung() {
        assert_eq!(plan(None, "de", &canary(), Some(&nllb()), false), Plan::Impossible(Reason::NeedSourceLanguage));
    }

    #[test]
    fn automatisch_mit_erkennung_geht_ueber_den_text() {
        assert_eq!(
            plan(None, "de", &nano(), Some(&nllb()), false),
            Plan::TwoStep { source: None, target: "de".into() }
        );
    }

    #[test]
    fn automatisch_ohne_textuebersetzer_ist_unmoeglich() {
        assert_eq!(plan(None, "de", &nano(), None, false), Plan::Impossible(Reason::NeedTextTranslator));
    }

    #[test]
    fn automatisch_mit_unbekanntem_ziel() {
        assert_eq!(plan(None, "ja", &nano(), Some(&nllb()), false), Plan::Impossible(Reason::LanguageNotSupported));
    }

    #[test]
    fn quellsprache_ausserhalb_des_modells() {
        assert_eq!(plan(Some("pl"), "de", &canary(), Some(&nllb()), false), Plan::Impossible(Reason::SourceNotSupported));
    }

    #[test]
    fn text_einfuegen() {
        assert_eq!(
            plan_text(Some("fr"), "de", Some(&nllb())),
            Plan::TextOnly { source: Some("fr".into()), target: "de".into() }
        );
        assert_eq!(plan_text(None, "de", Some(&nllb())), Plan::TextOnly { source: None, target: "de".into() });
        assert_eq!(plan_text(Some("de"), "de", Some(&nllb())), Plan::Dictate { language: "de".into() });
        assert_eq!(plan_text(Some("fr"), "de", None), Plan::Impossible(Reason::NeedTextTranslator));
        assert_eq!(plan_text(Some("fr"), "ja", Some(&nllb())), Plan::Impossible(Reason::LanguageNotSupported));
    }

    #[test]
    fn eingabesprachen_sind_sortiert_und_einmalig() {
        assert_eq!(source_languages(&canary()), s(&["de", "en", "es", "fr"]));
    }

    #[test]
    fn ziele_ohne_textuebersetzer_nur_direkte_paare_und_dieselbe_sprache() {
        assert_eq!(target_languages(Some("fr"), &canary(), None), s(&["en", "fr"]));
        assert_eq!(target_languages(Some("en"), &canary(), None), s(&["de", "en", "es", "fr"]));
    }

    #[test]
    fn ziele_mit_textuebersetzer_alle_seine_sprachen() {
        assert_eq!(
            target_languages(Some("fr"), &canary(), Some(&nllb())),
            s(&["de", "en", "es", "fr", "it", "pl"])
        );
    }

    #[test]
    fn ziele_bei_automatisch() {
        assert_eq!(target_languages(None, &nano(), Some(&nllb())), s(&["de", "en", "es", "fr", "it", "pl"]));
        assert!(target_languages(None, &canary(), Some(&nllb())).is_empty());
        assert!(target_languages(None, &nano(), None).is_empty());
    }

    #[test]
    fn gespraech_richtung() {
        assert_eq!(conversation_turn("de", "fr", true), ("de", "fr"));
        assert_eq!(conversation_turn("de", "fr", false), ("fr", "de"));
    }

    #[test]
    fn nllb_codes() {
        assert_eq!(nllb_code("fr"), Some("fra_Latn"));
        assert_eq!(nllb_code("el"), Some("ell_Grek"));
        assert_eq!(nllb_code("lv"), Some("lvs_Latn"));
        assert_eq!(nllb_code("ja"), None);
    }

    #[test]
    fn alle_eu_sprachen_haben_einen_code() {
        for c in [
            "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "ga", "hr", "hu", "it", "lt", "lv", "mt", "nl",
            "pl", "pt", "ro", "sk", "sl", "sv",
        ] {
            assert!(nllb_code(c).is_some(), "{c}");
        }
    }

    #[test]
    fn einstellungen_werden_an_neues_modell_angepasst() {
        // Quelle polnisch passt nicht zu Canary -> erste Modellsprache; Ziel wird gültig gemacht.
        let (src, tgt) = sanitize_pair(Some("pl"), "xx", &canary(), None);
        assert_eq!(src.as_deref(), Some("en"));
        assert_eq!(tgt, "de");
        // Gültige Werte bleiben.
        let (src, tgt) = sanitize_pair(Some("fr"), "de", &canary(), Some(&nllb()));
        assert_eq!((src.as_deref(), tgt.as_str()), (Some("fr"), "de"));
        // Automatisch bleibt, wenn möglich; sonst feste Sprache.
        assert_eq!(sanitize_pair(None, "de", &nano(), Some(&nllb())).0, None);
        assert_eq!(sanitize_pair(None, "de", &canary(), Some(&nllb())).0.as_deref(), Some("en"));
    }
}
