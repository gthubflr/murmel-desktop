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

/// Fähigkeiten der installierten Textübersetzer (zusammengefasst).
///
/// `all`: Sprachen, zwischen denen beliebig übersetzt wird (ein Modell wie NLLB).
/// `pairs`: einzelne Richtungen (Modelle wie Opus-MT, je Paar eines).
/// Fehlt ein direktes Paar, wird über Englisch gegangen, wenn beide Hälften da sind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextCaps {
    pub all: Vec<String>,
    pub pairs: Vec<(String, String)>,
}

impl TextCaps {
    /// Ein Modell für beliebige Paare zwischen den Sprachen.
    pub fn all_pairs(languages: &[&str]) -> Self {
        TextCaps { all: languages.iter().map(|s| s.to_string()).collect(), pairs: vec![] }
    }
    /// Einzelne Richtungen.
    pub fn with_pairs(pairs: &[(&str, &str)]) -> Self {
        TextCaps { all: vec![], pairs: pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
    }

    fn direct(&self, src: &str, tgt: &str) -> bool {
        (has(&self.all, src) && has(&self.all, tgt)) || self.pairs.iter().any(|(a, b)| a == src && b == tgt)
    }

    /// Schritte von `src` nach `tgt`: ein Paar oder über Englisch zwei. None = nicht möglich.
    pub fn route(&self, src: &str, tgt: &str) -> Option<Vec<(String, String)>> {
        if src == tgt {
            return None;
        }
        if self.direct(src, tgt) {
            return Some(vec![(src.to_string(), tgt.to_string())]);
        }
        if src != "en" && tgt != "en" && self.direct(src, "en") && self.direct("en", tgt) {
            return Some(vec![(src.to_string(), "en".to_string()), ("en".to_string(), tgt.to_string())]);
        }
        None
    }

    /// Alle Sprachen, die irgendwo vorkommen.
    pub fn languages(&self) -> Vec<String> {
        let mut v = self.all.clone();
        for (a, b) in &self.pairs {
            v.push(a.clone());
            v.push(b.clone());
        }
        sorted_unique(v)
    }

    /// Ziele, die von `src` aus erreichbar sind.
    pub fn targets_from(&self, src: &str) -> Vec<String> {
        sorted_unique(self.languages().into_iter().filter(|t| self.route(src, t).is_some()).collect())
    }

    /// Ziele, die von irgendeiner Quelle aus erreichbar sind (für "Automatisch").
    pub fn any_targets(&self) -> Vec<String> {
        let langs = self.languages();
        sorted_unique(langs.iter().filter(|t| langs.iter().any(|s| self.route(s, t).is_some())).cloned().collect())
    }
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
            Some(t) if has(&t.any_targets(), target) => Plan::TwoStep { source: None, target: target.to_string() },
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
    if direct && !(force_text && text.is_some_and(|t| t.route(src, target).is_some())) {
        return Plan::Direct { source: src.to_string(), target: target.to_string() };
    }
    match text {
        Some(t) if t.route(src, target).is_some() => {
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
    if source == Some(target) {
        return Plan::Dictate { language: target.to_string() };
    }
    let ok = match source {
        Some(s) => t.route(s, target).is_some(),
        None => has(&t.any_targets(), target),
    };
    if !ok {
        return Plan::Impossible(Reason::LanguageNotSupported);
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
                out.extend(t.targets_from(s));
            }
        }
        None => {
            if stt.detects_language {
                if let Some(t) = text {
                    out.extend(t.any_targets());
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

/// Teilt Text für die Übersetzung in Stücke: an Satzenden (. ! ? und Zeilenumbruch), nie mitten in einer Zahl
/// ("3.5") oder nach einer Abkürzung mit Kleinbuchstaben davor und danach ("z.B."), höchstens `max` Zeichen.
pub fn split_sentences(text: &str, max: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for (i, &ch) in chars.iter().enumerate() {
        cur.push(ch);
        let next = chars.get(i + 1).copied();
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let inner_dot = ch == '.'
            && prev.is_some_and(|p| p.is_alphanumeric())
            && next.is_some_and(|n| n.is_alphanumeric());
        // Abkürzung wie "z.B.": das Wort davor enthält schon einen Punkt.
        let abbreviation = ch == '.' && cur.rsplit(char::is_whitespace).next().is_some_and(|w| w[..w.len() - 1].contains('.'));
        let end = match ch {
            '\n' => true,
            '.' | '!' | '?' => !inner_dot && !abbreviation && next.map_or(true, |n| n.is_whitespace()),
            _ => false,
        };
        if (end && !cur.trim().is_empty()) || cur.chars().count() >= max {
            let t = cur.trim();
            if !t.is_empty() {
                out.push(t.to_string());
            }
            cur.clear();
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        out.push(t.to_string());
    }
    out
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
        TextCaps::all_pairs(&["en", "fr", "de", "it", "es", "pl"])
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
        let eng = TextCaps::all_pairs(&["en"]);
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
    fn route_direkt_oder_ueber_englisch() {
        let t = TextCaps::with_pairs(&[("fr", "de"), ("sv", "en"), ("en", "pl")]);
        assert_eq!(t.route("fr", "de"), Some(vec![("fr".into(), "de".into())]));
        assert_eq!(
            t.route("sv", "pl"),
            Some(vec![("sv".into(), "en".into()), ("en".into(), "pl".into())])
        );
        assert_eq!(t.route("de", "fr"), None);
        assert_eq!(t.route("fr", "fr"), None);
        assert_eq!(t.route("pl", "sv"), None);
    }

    #[test]
    fn nllb_alle_paare_und_opus_gemischt() {
        let mut t = TextCaps::all_pairs(&["de", "fr", "pl"]);
        t.pairs.push(("en".into(), "it".into()));
        t.pairs.push(("de".into(), "en".into()));
        assert_eq!(t.route("pl", "fr"), Some(vec![("pl".into(), "fr".into())]));
        assert_eq!(
            t.route("pl", "it"),
            None,
            "pl->en fehlt, also geht es nicht ueber Englisch"
        );
        assert!(t.route("de", "it").is_some());
    }

    #[test]
    fn ziele_aus_einzelnen_paaren() {
        let t = TextCaps::with_pairs(&[("fr", "de"), ("fr", "en"), ("en", "es")]);
        assert_eq!(t.targets_from("fr"), s(&["de", "en", "es"]));
        assert_eq!(t.targets_from("de"), Vec::<String>::new());
        assert_eq!(t.any_targets(), s(&["de", "en", "es"]));
        assert_eq!(plan(Some("fr"), "es", &canary(), Some(&t), false), Plan::TwoStep { source: Some("fr".into()), target: "es".into() });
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

    #[test]
    fn saetze_werden_getrennt() {
        assert_eq!(
            split_sentences("Hallo Welt. Wie geht es dir? Gut!", 400),
            vec!["Hallo Welt.", "Wie geht es dir?", "Gut!"]
        );
    }

    #[test]
    fn zahlen_und_abkuerzungen_bleiben_ganz() {
        assert_eq!(split_sentences("Es kostet 3.5 Euro, z.B. heute.", 400), vec!["Es kostet 3.5 Euro, z.B. heute."]);
    }

    #[test]
    fn zeilenumbruch_trennt_und_leeres_faellt_weg() {
        assert_eq!(split_sentences("Eins\n\nZwei", 400), vec!["Eins", "Zwei"]);
        assert!(split_sentences("   ", 400).is_empty());
    }

    #[test]
    fn zu_lange_stuecke_werden_gekappt() {
        let t = "a".repeat(10);
        assert_eq!(split_sentences(&t, 4), vec!["aaaa", "aaaa", "aa"]);
    }
}
