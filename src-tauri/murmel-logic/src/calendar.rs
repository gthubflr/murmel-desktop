//! Sprachbefehle für Kalender-Termine und Anrufe (Android): „Neuer Termin morgen um 15 Uhr
//! für eine Stunde Zahnarzt“, „Rufe Kontakt Anna an“, „Nummer 2“.
//!
//! Titel und Namen werden aus dem Originaltext gelesen (Groß-/Kleinschreibung, Umlaute).

use crate::commands::{normalize, parse_number, Command};

/// Wann ein Termin stattfindet. Das Datum rechnet erst das Gerät aus (es kennt „heute“).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateSpec {
    /// Nicht genannt: heute, oder morgen, wenn die Uhrzeit heute schon vorbei ist.
    None,
    Today,
    Tomorrow,
    DayAfterTomorrow,
    /// Der nächste Wochentag (1 = Sonntag … 7 = Samstag, wie `Calendar`).
    Weekday(u8),
    /// Tag und Monat (1 bis 12); das Jahr ergibt sich: das nächste Mal, dass das Datum kommt.
    Date { day: u8, month: u8 },
}

const MONTHS: &[&str] = &[
    "januar", "februar", "maerz", "april", "mai", "juni", "juli", "august", "september", "oktober",
    "november", "dezember",
];

const PUNCT: &[char] = &['.', ',', '!', '?', ';', ':', '"', '\'', '„', '“', '”', '‚', '‘', '’'];

fn month(token: &str) -> Option<u8> {
    let token = if token == "maerz" || token == "march" { "maerz" } else { token };
    MONTHS.iter().position(|m| *m == token).map(|i| i as u8 + 1)
}

fn weekday_of(token: &str) -> Option<u8> {
    Some(match token {
        "sonntag" => 1,
        "montag" => 2,
        "dienstag" => 3,
        "mittwoch" => 4,
        "donnerstag" => 5,
        "freitag" => 6,
        "samstag" | "sonnabend" => 7,
        _ => return None,
    })
}

/// „3“, „drei“, „dritten“, „zwanzigsten“ -> Zahl (1 bis 31).
fn day_number(token: &str) -> Option<u32> {
    if let Some(n) = parse_number(token) {
        return (1..=31).contains(&n).then_some(n);
    }
    for suffix in ["sten", "ten", "ste", "te", "stem", "tem", "ster", "ter"] {
        if let Some(stem) = token.strip_suffix(suffix) {
            let n = match stem {
                "ers" => Some(1),
                "drit" | "dritt" => Some(3),
                "sieb" => Some(7),
                "ach" => Some(8),
                other => parse_number(other),
            };
            if let Some(n) = n.filter(|n| (1..=31).contains(n)) {
                return Some(n);
            }
        }
    }
    None
}

const DELETE_OR_ASK: &[&str] = &[
    "zeig", "zeige", "wann", "welche", "welcher", "naechster", "naechste", "naechsten", "wecker", "timer",
];

fn unit_seconds(token: &str) -> Option<u32> {
    if token.starts_with("sekunde") {
        Some(1)
    } else if token.starts_with("minute") {
        Some(60)
    } else if token.starts_with("stunde") {
        Some(3600)
    } else {
        None
    }
}

fn is_unit(token: &str) -> bool {
    unit_seconds(token).is_some()
}

/// Dauer in Minuten; markiert die verwendeten Wörter in `used`.
fn duration(tokens: &[&str], used: &mut [bool]) -> Option<u32> {
    let mut total = 0u32;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        let next = tokens.get(i + 1).copied().unwrap_or("");
        if token == "viertelstunde" {
            total += 900;
            used[i] = true;
        } else if matches!(token, "halbe" | "halben") && next.starts_with("stunde") {
            total += 1800;
            used[i] = true;
            used[i + 1] = true;
            i += 1;
        } else if matches!(token, "anderthalb" | "anderthalbe" | "eineinhalb") && next.starts_with("stunde") {
            total += 5400;
            used[i] = true;
            used[i + 1] = true;
            i += 1;
        } else if let (Some(n), Some(factor)) = (parse_number(token), unit_seconds(next)) {
            total += n * factor;
            used[i] = true;
            used[i + 1] = true;
            i += 1;
        }
        i += 1;
    }
    (total >= 60).then_some(total / 60)
}

/// Uhrzeit (Stunde, Minute); markiert die verwendeten Wörter.
fn clock(tokens: &[&str], used: &mut [bool]) -> Option<(u32, u32)> {
    // „Viertel nach drei“, „zehn vor acht“, „Viertel vier“ (= 3:15), „dreiviertel vier“ (= 3:45).
    for i in 0..tokens.len() {
        if used[i] {
            continue;
        }
        let at = |k: usize| tokens.get(i + k).copied().unwrap_or("");
        let hour_at = |k: usize| parse_number(at(k)).filter(|h| (1..=12).contains(h));
        let found = if tokens[i] == "viertel" && matches!(at(1), "nach" | "vor") {
            hour_at(2).map(|h| (if at(1) == "nach" { (h, 15) } else { (h - 1, 45) }, 3))
        } else if tokens[i] == "viertel" {
            hour_at(1).map(|h| ((h - 1, 15), 2))
        } else if matches!(tokens[i], "dreiviertel" | "dreiviertelstunde") {
            hour_at(1).map(|h| ((h - 1, 45), 2))
        } else if matches!(at(1), "nach" | "vor") && parse_number(tokens[i]).is_some_and(|m| (1..30).contains(&m)) {
            let m = parse_number(tokens[i]).unwrap_or(0);
            hour_at(2).map(|h| (if at(1) == "nach" { (h, m) } else { (h - 1, 60 - m) }, 3))
        } else {
            None
        };
        if let Some(((hour, minute), len)) = found {
            for flag in &mut used[i..i + len] {
                *flag = true;
            }
            if i > 0 && tokens[i - 1] == "um" {
                used[i - 1] = true;
            }
            // „Viertel vor eins“ = 12:45.
            let hour = if hour == 0 { 12 } else { hour };
            return Some((hour, minute));
        }
    }
    for i in 0..tokens.len() {
        if used[i] {
            continue;
        }
        if tokens[i] == "halb" {
            let n = tokens.get(i + 1).and_then(|t| parse_number(t))?;
            if (1..=12).contains(&n) {
                used[i] = true;
                used[i + 1] = true;
                return Some((if n == 1 { 12 } else { n - 1 }, 30));
            }
        }
        let Some(hour) = parse_number(tokens[i]) else { continue };
        let after_um = i > 0 && matches!(tokens[i - 1], "um" | "von" | "vom" | "bis" | "ab" | "start" | "beginn" | "ende");
        let uhr = tokens.get(i + 1) == Some(&"uhr");
        if !(uhr || after_um) || hour > 24 {
            continue;
        }
        // „um 9 Uhr 2 Stunden“: die 2 gehört zur Dauer, nicht zur Minute.
        let mut minute = 0;
        let mut end = i + usize::from(uhr);
        if uhr {
            if let Some(m) = tokens.get(i + 2).and_then(|t| parse_number(t)) {
                let unit_follows = tokens.get(i + 3).is_some_and(|t| is_unit(t));
                if m < 60 && !unit_follows {
                    minute = m;
                    end = i + 2;
                    if tokens.get(i + 3) == Some(&"uhr") {
                        end = i + 3;
                    }
                }
            }
        } else if tokens.get(i + 1).is_some_and(|t| is_unit(t)) {
            continue;
        }
        for flag in &mut used[i..=end] {
            *flag = true;
        }
        if after_um {
            used[i - 1] = true;
        }
        return Some((hour % 24, minute));
    }
    None
}

/// Datum; markiert die verwendeten Wörter.
fn date(tokens: &[&str], used: &mut [bool]) -> DateSpec {
    for (i, token) in tokens.iter().enumerate() {
        let found = match *token {
            "heute" => Some(DateSpec::Today),
            "morgen" => Some(DateSpec::Tomorrow),
            "uebermorgen" => Some(DateSpec::DayAfterTomorrow),
            other => weekday_of(other).map(DateSpec::Weekday),
        };
        if let Some(found) = found {
            used[i] = true;
            return found;
        }
        if let Some(m) = month(token) {
            if i > 0 {
                if let Some(day) = day_number(tokens[i - 1]) {
                    used[i] = true;
                    used[i - 1] = true;
                    // „am 17. Dezember 2026“: das Jahr gehört zum Datum.
                    if tokens.get(i + 1).is_some_and(|y| y.len() == 4 && y.starts_with("20")) {
                        used[i + 1] = true;
                    }
                    return DateSpec::Date { day: day as u8, month: m };
                }
            }
        }
    }
    DateSpec::None
}

/// „Suche im Kalender nach Zahnarzt“, „Öffne den Kalender und suche nach X und nenne mir die Ergebnisse“.
pub(crate) fn parse_search(text: &str) -> Option<Command> {
    const VERBS: &[&str] = &["suche", "suchen", "such", "durchsuche", "durchsuchen"];
    const READ: &[&str] = &["nenne", "nenn", "nennen", "sage", "sag", "sagen", "lies", "lese", "lesen", "vorlesen"];
    const LEAD: &[&str] = &["im", "in", "dem", "den", "kalender", "akalender", "a kalender", "nach", "mal", "doch", "bitte", "mir", "einen", "eine", "einem", "das", "a"];
    const TRAIL: &[&str] = &["im", "in", "dem", "kalender", "akalender", "a kalender", "bitte", "und", "dann", "danach", "a"];
    let words: Vec<&str> = text.split_whitespace().collect();
    let norm: Vec<String> = words.iter().map(|w| normalize(w)).collect();
    let n: Vec<&str> = norm.iter().map(|s| s.trim()).collect();
    if !n.iter().any(|w| *w == "kalender" || *w == "akalender" || *w == "a kalender") {
        return None;
    }
    let verb = n.iter().position(|w| VERBS.contains(w))?;
    let mut app = None;
    for i in 0..n.len() {
        if n[i] == "akalender" || n[i] == "a kalender" || (n[i] == "a" && n.get(i + 1) == Some(&"kalender")) {
            app = Some("a kalender".to_string());
        }
    }
    let mut end = words.len();
    let mut read_aloud = false;
    if let Some(k) = (verb + 1..n.len()).find(|&k| READ.contains(&n[k])) {
        end = k;
        read_aloud = true;
    }
    let mut start = verb + 1;
    while start < end && LEAD.contains(&n[start]) {
        start += 1;
    }
    while end > start && TRAIL.contains(&n[end - 1]) {
        end -= 1;
    }
    let query = words[start..end].join(" ");
    let query = query.trim_matches(|c: char| PUNCT.contains(&c) || c.is_whitespace());
    (!query.is_empty()).then(|| Command::CalendarSearch { query: query.to_string(), read_aloud, app })
}

/// „Welche Termine habe ich morgen im Kalender“, „Was steht am 24.12. im Kalender“.
pub(crate) fn parse_day(text: &str) -> Option<Command> {
    let dated = numeric_dates(text);
    let words: Vec<&str> = dated.split_whitespace().collect();
    let mut tokens: Vec<String> = Vec::new();
    for word in &words {
        for token in normalize(word).split_whitespace() {
            tokens.push(token.to_string());
        }
    }
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let has = |names: &[&str]| t.iter().any(|x| names.contains(x));
    if !has(&["termin", "termine", "kalender", "akalender", "eintraege"]) {
        return None;
    }
    if !has(&["welche", "was", "habe", "hab", "gibt", "steht", "stehen", "anstehen", "liegen", "liegt", "anliegen", "zeige", "nenne", "sag", "sage"]) {
        return None;
    }
    const NOT_A_QUESTION: &[&str] = &[
        "neuer", "neuen", "neue", "erstelle", "erstellen", "lege", "leg", "anlegen", "trage", "trag", "eintragen",
        "speichern", "speichere", "abbrechen", "verwerfen", "suche", "suchen", "such", "durchsuche", "loesche",
        "loeschen", "oeffne", "oeffnen",
    ];
    if has(NOT_A_QUESTION) {
        return None;
    }
    let mut used = vec![false; t.len()];
    if clock(&t, &mut used).is_some() {
        return None;
    }
    let mut used = vec![false; t.len()];
    match date(&t, &mut used) {
        DateSpec::None => None,
        spec => Some(Command::CalendarDay { date: spec }),
    }
}

/// „Neuer Termin morgen um 15 Uhr für eine Stunde Zahnarzt“.
pub(crate) fn parse_event(text: &str) -> Option<Command> {
    let dated = numeric_dates(text);
    let text = dated.as_str();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut owner: Vec<usize> = Vec::new();
    for (index, word) in words.iter().enumerate() {
        for token in normalize(word).split_whitespace() {
            tokens.push(token.to_string());
            owner.push(index);
        }
    }
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    if !t.iter().any(|x| matches!(*x, "termin" | "termine" | "kalendereintrag")) {
        return None;
    }
    if t.iter().any(|x| DELETE_OR_ASK.contains(x) || x.starts_with("loesch") || x.starts_with("entfern")) {
        return None;
    }
    let mut used = vec![false; t.len()];
    let (mut hour, minute) = clock(&t, &mut used)?;
    // Eine zweite Uhrzeit nach „bis“ oder „Ende“ ist das Ende des Termins.
    let end_word = t.iter().any(|x| matches!(*x, "bis" | "ende" | "endet" | "enden"));
    let mut trial = used.clone();
    let second = clock(&t, &mut trial);
    let mut end_time = None;
    if end_word {
        if let Some(found) = second {
            used = trial;
            end_time = Some(found);
        }
    }
    let marker = |name: &[&str]| t.iter().any(|x| name.contains(x));
    let evening = marker(&["nachmittags", "nachmittag", "abends", "abend"]);
    let morning = marker(&["morgens", "frueh", "vormittags", "vormittag", "nachts", "nacht"]);
    for (i, x) in t.iter().enumerate() {
        if matches!(*x, "nachmittags" | "nachmittag" | "abends" | "abend" | "morgens" | "frueh" | "vormittags" | "vormittag" | "nachts" | "nacht") {
            used[i] = true;
        }
    }
    // Stunden 1 bis 6 sind nachmittags gemeint, außer bei „morgens“, „nachts“ …
    let fix = |h: u32| if h < 12 && (evening || (!morning && (1..=6).contains(&h))) { h + 12 } else { h };
    hour = fix(hour);
    let date = date(&t, &mut used);
    let spoken_duration = duration(&t, &mut used);
    let duration_min = match end_time {
        Some((end_hour, end_minute)) => {
            let start = hour * 60 + minute;
            let mut end = fix(end_hour) * 60 + end_minute;
            if end <= start {
                // „von 10 bis 1 Uhr“ (13 Uhr) oder über Mitternacht.
                end += if end_hour < 12 && end + 720 > start { 720 } else { 1440 };
            }
            end - start
        }
        None => spoken_duration.unwrap_or(60),
    };
    let mut app = None;
    for i in 0..t.len() {
        if (t[i] == "a" && t.get(i + 1) == Some(&"kalender")) || t[i] == "akalender" {
            app = Some("a kalender".to_string());
            used[i] = true;
            if t[i] == "a" {
                used[i + 1] = true;
            }
        }
    }
    // Titel: die übrigen Originalwörter ohne Füllwörter.
    const FILLER: &[&str] = &[
        "neuer", "neuen", "neue", "termin", "termine", "kalendereintrag", "erstelle", "erstellen", "lege", "leg",
        "anlegen", "an", "trage", "trag", "eintragen", "ein", "im", "in", "am", "kalender", "einen", "eine", "bitte",
        "um", "uhr", "naechste", "naechsten", "kommenden", "zum", "zur", "fuer", "von", "dauer", "lang", "dauert",
        "titel", "namens", "betreff", "und", "stelle", "stell", "stellen", "einstellen", "mache", "mach", "machen",
    ];
    // Verbindungswörter von Uhrzeit und Dauer: nur weg, wenn daneben etwas Erkanntes steht.
    const GLUE_WORDS: &[&str] = &[
        "fuer", "von", "vom", "dauer", "lang", "dauert", "bis", "ab", "start", "beginn", "beginnt", "ende", "endet", "enden",
    ];
    let glue_flag: Vec<bool> = t
        .iter()
        .enumerate()
        .map(|(i, x)| {
            GLUE_WORDS.contains(x) && ((i > 0 && used[i - 1]) || used.get(i + 1).copied().unwrap_or(false))
        })
        .collect();
    // „Titel Zahnarzt“, „Betreff: Besprechung“: alles nach dem Stichwort ist der Titel.
    let marker = t.iter().position(|x| matches!(*x, "titel" | "betreff" | "thema" | "namens" | "bezeichnung"));
    if let Some(m) = marker {
        let after: Vec<&str> = words
            .iter()
            .enumerate()
            .filter(|(i, _)| *i > owner[m])
            .filter(|(i, _)| !t.iter().enumerate().any(|(k, _)| owner[k] == *i && (used[k] || glue_flag[k])))
            .map(|(_, w)| *w)
            .collect();
        let skip = |w: &&str| matches!(normalize(w).as_str(), "ist" | "lautet" | "heisst" | "sei" | "soll" | "sein" | "ein" | "eine");
        let mut after = after;
        while after.first().is_some_and(skip) {
            after.remove(0);
        }
        let title = after.join(" ");
        let title = title.trim_matches(|c: char| PUNCT.contains(&c) || c.is_whitespace()).to_string();
        if !title.is_empty() {
            return Some(Command::CalendarEvent { title, date, hour: hour as u8, minute: minute as u8, duration_min, app });
        }
    }
    let mut keep = vec![true; words.len()];
    for (i, token) in t.iter().enumerate() {
        let glue = glue_flag[i];
        if used[i] || glue || (FILLER.contains(token) && !matches!(*token, "fuer" | "von" | "zum" | "zur" | "lang")) {
            keep[owner[i]] = false;
        }
    }
    let mut title: Vec<&str> = words
        .iter()
        .enumerate()
        .filter(|(i, _)| keep[*i])
        .map(|(_, w)| *w)
        .collect();
    const EDGE: &[&str] = &["fuer", "zum", "zur", "namens", "titel", "betreff", "dem", "den", "die", "das", "der", "wegen", "und", "mit"];
    let edge = |w: &&str| EDGE.contains(&normalize(w).as_str());
    while title.first().is_some_and(edge) {
        title.remove(0);
    }
    while title.last().is_some_and(edge) {
        title.pop();
    }
    let title = title.join(" ");
    let title = title.trim_matches(|c: char| PUNCT.contains(&c) || c.is_whitespace());
    Some(Command::CalendarEvent {
        title: if title.is_empty() { "Termin".to_string() } else { title.to_string() },
        date,
        hour: hour as u8,
        minute: minute as u8,
        duration_min,
        app,
    })
}

const CALL_VERBS: &[&str] = &["rufe", "ruf", "rufen", "anrufen", "anrufe", "telefoniere", "telefonieren", "waehle", "waehlen", "call"];

/// „Nummer 2“, „die erste Nummer“, „Rufe die Nummer 1 an“ -> 1-basierte Auswahl.
fn parse_choice(tokens: &[&str]) -> Option<Command> {
    if !tokens.iter().any(|t| matches!(*t, "nummer" | "nummern" | "option")) {
        return None;
    }
    const OK: &[&str] = &["nummer", "nummern", "option", "die", "der", "das", "diese", "rufe", "ruf", "an", "anrufen", "bitte", "waehle", "waehlen", "nimm", "nehme", "mal", "doch"];
    let mut choice = None;
    for t in tokens {
        if OK.contains(t) {
            continue;
        }
        let n = match *t {
            "erste" | "ersten" | "erster" => Some(1),
            "zweite" | "zweiten" | "zweiter" => Some(2),
            "dritte" | "dritten" | "dritter" => Some(3),
            "vierte" | "vierten" | "vierter" => Some(4),
            "fuenfte" | "fuenften" => Some(5),
            other => parse_number(other).filter(|n| (1..=9).contains(n)),
        };
        match n {
            Some(n) if choice.is_none() => choice = Some(n),
            _ => return None,
        }
    }
    choice.map(Command::CallChoice)
}

/// „Rufe Kontakt Anna an“, „Anna anrufen“, „telefoniere mit Anna“, „Nummer 2“.
pub(crate) fn parse_call(text: &str) -> Option<Command> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let norm: Vec<String> = words.iter().map(|w| normalize(w)).collect();
    let flat: Vec<&str> = norm.iter().flat_map(|n| n.split_whitespace()).collect();
    if let Some(choice) = parse_choice(&flat) {
        return Some(choice);
    }
    if flat.iter().any(|t| DELETE_OR_ASK.contains(t)) {
        return None;
    }
    let verb = flat.iter().position(|t| CALL_VERBS.contains(t))?;
    // „rufe … an“ braucht das „an“; „anrufen“, „telefoniere“, „wähle“ nicht.
    if matches!(flat[verb], "rufe" | "ruf" | "rufen") && !flat.contains(&"an") {
        return None;
    }
    const DROP: &[&str] = &[
        "rufe", "ruf", "rufen", "anrufen", "anrufe", "telefoniere", "telefonieren", "waehle", "waehlen", "call",
        "an", "den", "die", "das", "dem", "kontakt", "kontakte", "bitte", "mal", "doch", "jetzt", "mit", "mich",
    ];
    let name: Vec<&str> = words
        .iter()
        .zip(&norm)
        .filter(|(_, n)| !n.is_empty() && !n.split_whitespace().all(|t| DROP.contains(&t)))
        .map(|(w, _)| *w)
        .collect();
    let name = name.join(" ");
    let name = name.trim_matches(|c: char| PUNCT.contains(&c) || c.is_whitespace());
    (!name.is_empty()).then(|| Command::Call(name.to_string()))
}


/// „Termin speichern“, „Termin verwerfen“, „Termin abbrechen“ (nur mit dem Wort „Termin“; das
/// bloße „speichern“ bleibt eine Taste).
pub(crate) fn parse_event_finish(text: &str) -> Option<Command> {
    let norm = normalize(text);
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if !tokens.iter().any(|t| matches!(*t, "termin" | "eintrag" | "kalendereintrag")) {
        return None;
    }
    const FILLER: &[&str] = &["termin", "eintrag", "kalendereintrag", "den", "der", "diesen", "das", "bitte", "jetzt", "mal", "und", "ihn", "ab"];
    let mut result = None;
    for t in &tokens {
        let action = match *t {
            "speichern" | "speichere" | "sichern" | "sichere" | "bestaetigen" | "bestaetige" | "uebernehmen" | "uebernimm" => Some(Command::CalendarSave),
            "abbrechen" | "abbruch" | "breche" | "verwerfen" | "verwirf" | "verwerfe" | "loeschen" | "loesche" | "vergiss" => Some(Command::CalendarCancel),
            other if FILLER.contains(&other) => None,
            _ => return None,
        };
        if let Some(action) = action {
            if result.is_some() {
                return None;
            }
            result = Some(action);
        }
    }
    result
}

/// „17.12.“, „3.1.2027“ -> „17 dezember“, „3 januar“ (mit Jahr entfällt es). Uhrzeiten wie „15.30 Uhr“
/// bleiben unberührt, weil 30 kein Monat ist.
fn numeric_dates(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let start_of_number = chars[i].is_ascii_digit()
            && (i == 0 || (!chars[i - 1].is_ascii_digit() && chars[i - 1] != '.' && chars[i - 1] != ':'));
        if start_of_number {
            let digits = |from: usize, max: usize| -> (String, usize) {
                let mut j = from;
                let mut s = String::new();
                while j < chars.len() && chars[j].is_ascii_digit() && s.len() <= max {
                    s.push(chars[j]);
                    j += 1;
                }
                (s, j)
            };
            let (day, j) = digits(i, 2);
            if day.len() <= 2 && chars.get(j) == Some(&'.') {
                let (mon, k) = digits(j + 1, 2);
                if !mon.is_empty() && mon.len() <= 2 && chars.get(k) == Some(&'.') {
                    let (d, m) = (day.parse::<u32>().unwrap_or(0), mon.parse::<usize>().unwrap_or(0));
                    if (1..=31).contains(&d) && (1..=12).contains(&m) {
                        out.push_str(&format!("{d} {}", MONTHS[m - 1]));
                        let (year, y) = digits(k + 1, 4);
                        i = if year.len() == 4 || year.len() == 2 { y } else { k + 1 };
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}
