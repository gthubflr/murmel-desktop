//! Sprachbefehle: Schlüsselwort erkennen, Satz in Befehle zerlegen, App-Namen zuordnen.

/// Ein-/Ausschalten oder umschalten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    Toggle,
}

/// Welche Einstellungsseite geöffnet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    General,
    Wifi,
    Bluetooth,
}

/// Ein ausführbarer Befehl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Die Standard-Kalender-App öffnen (nur Android).
    CalendarOpen,
    /// Einen neuen Termin vorbereiten (nur Android). `app`: Kalender-App wie gesprochen.
    CalendarEvent {
        title: String,
        date: crate::calendar::DateSpec,
        hour: u8,
        minute: u8,
        duration_min: u32,
        app: Option<String>,
    },
    /// Im Kalender suchen. `read_aloud`: die Treffer zusätzlich vorlesen. `app`: genannte Kalender-App.
    CalendarSearch { query: String, read_aloud: bool, app: Option<String> },
    /// Welche Termine gibt es an diesem Tag? Die Antwort wird vorgelesen.
    CalendarDay { date: crate::calendar::DateSpec },
    /// Die laufende Sprachausgabe (Vorlesen) abbrechen.
    StopSpeech,
    /// Den vorbereiteten Termin in der Kalender-App speichern (nur Android).
    CalendarSave,
    /// Den vorbereiteten Termin verwerfen, ohne zu speichern (nur Android).
    CalendarCancel,
    /// Einen Kontakt anrufen (nur Android). Name wie gesprochen.
    Call(String),
    /// Bei mehreren Nummern: die gewählte (1-basiert).
    CallChoice(u32),
    OpenApp(String),
    Home,
    Back,
    LockScreen,
    Screenshot,
    Torch(Switch),
    MusicPlay,
    MusicPause,
    MusicNext,
    MusicPrevious,
    /// So viele Lieder vor oder zurück („springe 3 Lieder vor“).
    MusicSkip { forward: bool, count: u32 },
    /// Zum ersten oder letzten Lied der Wiedergabeliste.
    MusicEdge { last: bool },
    VolumeUp,
    VolumeDown,
    /// Lautstärke um so viele Prozent des Bereichs ändern (negativ = leiser).
    VolumeBy { percent: i32 },
    /// Lautstärke auf das Maximum stellen.
    VolumeMax,
    /// Lautstärke auf einen Zielwert in Prozent stellen.
    VolumeSet { percent: i32 },
    Timer { seconds: u32 },
    Alarm { hour: u8, minute: u8 },
    PowerMenu,
    OpenSettings(SettingsPage),
    /// App schließen: nur wenn sie im Vordergrund ist, dann Startseite. `None` = die
    /// gerade offene App.
    CloseApp(Option<String>),
    /// Klingelnden/laufenden Timer stoppen, oder (`delete`) löschen.
    TimerStop { delete: bool },
    /// Wecker stoppen, oder (`delete`) löschen.
    AlarmStop { delete: bool },
    /// Pausierten Timer weiterlaufen lassen.
    TimerResume,
    /// Alle Timer löschen.
    TimerDeleteAll,
    /// Wann klingelt der nächste Wecker?
    NextAlarm,
    /// Weckerliste der Uhr-App öffnen.
    ShowAlarms,
    /// Wecker für einen Wochentag (1 = Sonntag … 7 = Samstag, wie `Calendar`).
    AlarmDay { hour: u8, minute: u8, weekday: u8 },
    /// Wecker an mehreren Wochentagen (1 = Sonntag … 7 = Samstag, aufsteigend, mindestens zwei).
    AlarmDays { hour: u8, minute: u8, days: Vec<u8> },
    /// Webadresse öffnen, optional in einer bestimmten App (Name wie gesprochen).
    OpenUrl { url: String, app: Option<String> },
    /// Wie [`Command::Light`], aber mit Autorisierungswort im selben Satz: Steckdosen dürfen schalten.
    LightAuthorized { target: String, on: bool },
    /// Licht schalten. `target`: gesprochene Bezeichnung, siehe [`match_devices`].
    Light { target: String, on: bool },
    /// Zu einem offenen Fenster wechseln (nur Windows). Name wie gesprochen.
    SwitchWindow(String),
    /// Zum nächsten Fenster wechseln (nur Windows, wie Alt+Tab).
    NextWindow,
    /// Eine Taste oder Tastenkombination an das vordere Fenster senden (nur Windows).
    Keys { combo: KeyCombo, label: String },
    /// Ein selbst angelegtes Tastenkürzel (Name wie gesprochen, nur Windows).
    CustomKeys(String),
    /// Das Fenster unter dem Mauszeiger scrollen (nur Windows).
    Scroll { down: bool, amount: ScrollAmount },
    /// Um ganze Seiten scrollen (Bild hoch/runter).
    ScrollPages { down: bool, pages: u32 },
    /// Startmenü öffnen (nur Windows).
    StartMenu,
    /// Im Startmenü suchen: Startmenü öffnen und den Begriff tippen (nur Windows).
    StartSearch(String),
    /// Alle Wecker löschen (nur Windows; Timer und Wecker sind dort selbst verwaltet).
    AlarmDeleteAll,
    /// Alle Wecker (oder alle einer Uhrzeit) ein- oder ausschalten, ohne sie zu löschen (Android).
    AlarmSwitch { on: bool, time: Option<(u8, u8)>, days: Vec<u8> },
    /// Alles stumm schalten und die bisherigen Lautstärken merken.
    Mute,
    /// Die gemerkten Lautstärken wiederherstellen.
    Unmute,
    /// Nach Ablauf des Countdowns herunterfahren; gilt nur mit Sicherheitsphrase (`authorized`).
    SelfDestruct { seconds: u32, authorized: bool },
    /// Den laufenden Countdown abbrechen; verlangt ebenfalls die Sicherheitsphrase.
    SelfDestructCancel { authorized: bool },
    /// Alle Timer und alle Wecker löschen (nur Windows).
    ScheduleClear,
    /// Die letzten Wörter im aktuellen Textfeld löschen (Strg+Rücktaste bzw. Textbearbeitung).
    DeleteWords(u32),
    /// Den Cursor im aktuellen Textfeld bewegen.
    MoveCursor(TextNav),
    /// Die Zeile mit dem Cursor löschen (samt Zeilenumbruch).
    DeleteLine,
    /// Die nächsten Wörter rechts vom Cursor löschen.
    DeleteNextWords(u32),
    /// Im aktuellen Textfeld den ganzen Text löschen (Strg+A, Entf; nur Windows).
    ClearText,
    /// Eine bestimmte Seite der Windows-Einstellungen öffnen (nur Windows).
    SettingsTopic { uri: &'static str, label: &'static str },
    /// Im Browser suchen (nur Windows): Adressleiste, Suchbegriff, Enter. `browser`: Name wie
    /// gesprochen, `None` = der gerade vordere Browser oder der Standardbrowser.
    Search { query: String, browser: Option<String> },
}

/// Wohin der Cursor springt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextNav {
    /// Ganz an den Anfang des Textes.
    TextStart,
    /// Ganz ans Ende des Textes.
    TextEnd,
    /// An den Anfang der Zeile.
    LineStart,
    /// Ans Ende der Zeile.
    LineEnd,
    /// So viele Zeichen verschieben: negativ nach links, positiv nach rechts.
    Chars(i32),
}

/// Wie weit gescrollt wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAmount {
    Small,
    Normal,
    Large,
    /// Ganz nach oben oder unten.
    Edge,
}

use crate::keycombo::{combo_from_words, is_modifier_word, key_from_word, Key, KeyCombo};

/// Gibt es den Befehl unter Windows? (Taschenlampe nicht.)
pub fn supported_on_windows(command: &Command) -> bool {
    !matches!(
        command,
        Command::Torch(_)
            | Command::Call(_)
            | Command::CallChoice(_)
    )
}

/// Gibt es den Befehl unter Android? Fenster, Startmenü und Tastenkürzel nicht; Textbearbeitung
/// im Feld mit Fokus, Scrollen und die Suche im Browser schon.
pub fn supported_on_android(command: &Command) -> bool {
    match command {
        Command::SwitchWindow(_)
        | Command::NextWindow
        | Command::CustomKeys(_)
        | Command::StartMenu
        | Command::StartSearch(_)
        | Command::AlarmDeleteAll
        | Command::ScheduleClear => false,
        Command::Keys { .. } => crate::textedit::text_action(command).is_some(),
        _ => true,
    }
}

impl Command {
    /// Für „x Lieder vor/zurück“: (vorwärts?, Anzahl Tastendrücke). Ein Druck auf „Vorheriges“ geht bei
    /// AIMP sofort ein Lied zurück (kein Neustart des laufenden Liedes), also genau x Drücke.
    pub fn music_plan(&self) -> Option<(bool, u32)> {
        match self {
            Command::MusicSkip { forward: true, count } => Some((true, *count)),
            Command::MusicSkip { forward: false, count } => Some((false, *count)),
            _ => None,
        }
    }

    /// Kurze Beschriftung für die Rückmeldung. `app_label`: der echte Name der App.
    pub fn describe(&self, app_label: Option<&str>) -> String {
        match self {
            Command::CalendarOpen => "Kalender".into(),
            Command::CalendarEvent { title, hour, minute, .. } => {
                format!("Termin {title} um {hour}:{minute:02}")
            }
            Command::CalendarSearch { query, .. } => format!("Kalender: {query}"),
            Command::CalendarDay { .. } => "Termine".into(),
            // Leer: nach „Stopp“ bleibt Murmel still.
            Command::StopSpeech => String::new(),
            Command::CalendarSave => "Termin gespeichert".into(),
            Command::CalendarCancel => "Termin verworfen".into(),
            Command::Call(name) => format!("Anruf: {name}"),
            Command::CallChoice(n) => format!("Nummer {n}"),
            Command::OpenApp(name) => format!("Öffne {}", app_label.unwrap_or(name)),
            Command::Home => "Startseite".into(),
            Command::Back => "Zurück".into(),
            Command::LockScreen => "Bildschirm gesperrt".into(),
            Command::Screenshot => "Screenshot".into(),
            Command::Torch(Switch::On) => "Taschenlampe an".into(),
            Command::Torch(Switch::Off) => "Taschenlampe aus".into(),
            Command::Torch(Switch::Toggle) => "Taschenlampe".into(),
            Command::MusicPlay => "Musik".into(),
            Command::MusicPause => "Pause".into(),
            Command::MusicNext => "Nächstes Lied".into(),
            Command::MusicPrevious => "Vorheriges Lied".into(),
            Command::MusicSkip { forward, count } => format!(
                "{count} {} {}",
                if *count == 1 { "Lied" } else { "Lieder" },
                if *forward { "vor" } else { "zurück" }
            ),
            Command::MusicEdge { last } => if *last { "Letztes Lied" } else { "Erstes Lied" }.into(),
            Command::VolumeUp => "Lauter".into(),
            Command::VolumeDown => "Leiser".into(),
            Command::VolumeMax => "Lautstärke maximal".into(),
            Command::VolumeSet { percent } => format!("Lautstärke {percent} %"),
            Command::VolumeBy { percent } if *percent >= 0 => format!("Lauter um {percent} %"),
            Command::VolumeBy { percent } => format!("Leiser um {} %", -percent),
            Command::Timer { seconds } => format!("Timer {}", duration_text(*seconds)),
            Command::Alarm { hour, minute } => format!("Wecker {hour:02}:{minute:02}"),
            Command::PowerMenu => "Ausschaltmenü".into(),
            Command::SwitchWindow(name) => format!("Wechsle zu {name}"),
            Command::NextWindow => "Nächstes Fenster".into(),
            Command::Keys { label, .. } => label.clone(),
            Command::CustomKeys(name) => name.clone(),
            Command::Scroll { down: true, amount: ScrollAmount::Edge } => "Ganz nach unten".into(),
            Command::Scroll { down: false, amount: ScrollAmount::Edge } => "Ganz nach oben".into(),
            Command::ScrollPages { down, pages } => {
                format!("{pages} {} {}", if *pages == 1 { "Seite" } else { "Seiten" }, if *down { "nach unten" } else { "nach oben" })
            }
            Command::Scroll { down: true, .. } => "Nach unten".into(),
            Command::Scroll { down: false, .. } => "Nach oben".into(),
            Command::Search { query, browser: None } => format!("Suche: {query}"),
            Command::Search { query, browser: Some(browser) } => {
                let mut name = browser.chars();
                let name: String = name.next().map(|c| c.to_uppercase().chain(name).collect()).unwrap_or_default();
                format!("Suche in {name}: {query}")
            }
            Command::ClearText => "Text gelöscht".into(),
            Command::MoveCursor(TextNav::TextStart) => "Cursor am Anfang".into(),
            Command::MoveCursor(TextNav::TextEnd) => "Cursor am Ende".into(),
            Command::MoveCursor(TextNav::LineStart) => "Cursor am Zeilenanfang".into(),
            Command::MoveCursor(TextNav::LineEnd) => "Cursor am Zeilenende".into(),
            Command::MoveCursor(TextNav::Chars(n)) if *n < 0 => format!("Cursor {} links", n.unsigned_abs()),
            Command::MoveCursor(TextNav::Chars(n)) => format!("Cursor {n} rechts"),
            Command::DeleteLine => "Zeile gelöscht".into(),
            Command::DeleteNextWords(1) => "Nächstes Wort gelöscht".into(),
            Command::DeleteNextWords(n) => format!("Nächste {n} Wörter gelöscht"),
            Command::DeleteWords(1) => "Wort gelöscht".into(),
            Command::DeleteWords(n) => format!("{n} Wörter gelöscht"),
            Command::StartMenu => "Startmenü".into(),
            Command::StartSearch(query) => format!("Startmenü: {query}"),
            Command::AlarmDeleteAll => "Alle Wecker gelöscht".into(),
            Command::Mute => "Ton stumm".into(),
            Command::Unmute => "Ton wieder an".into(),
            Command::SelfDestruct { seconds, .. } => format!("Selbstzerstörungssequenz initiiert. Selbstzerstörung in {}", countdown_text(*seconds)),
            Command::SelfDestructCancel { .. } => "Selbstzerstörungssequenz abgebrochen".into(),
            Command::AlarmSwitch { on, time, days } => {
                let state = if *on { "eingeschaltet" } else { "ausgeschaltet" };
                let day_part = if days.is_empty() { String::new() } else { format!(" {}", days_label(days)) };
                match time {
                    Some((h, m)) if days.is_empty() => format!("Alle Wecker um {h:02}:{m:02} {state}"),
                    Some((h, m)) => format!("Wecker um {h:02}:{m:02}{day_part} {state}"),
                    None if days.is_empty() => format!("Alle Wecker {state}"),
                    None => format!("Wecker{day_part} {state}"),
                }
            }
            Command::ScheduleClear => "Alle Timer und Wecker gelöscht".into(),
            Command::SettingsTopic { label, .. } => format!("Öffne {label}"),
            Command::TimerResume => "Timer läuft weiter".into(),
            Command::TimerDeleteAll => "Alle Timer gelöscht".into(),
            Command::Light { on: true, .. } | Command::LightAuthorized { on: true, .. } => "Licht an".into(),
            Command::Light { on: false, .. } | Command::LightAuthorized { on: false, .. } => "Licht aus".into(),
            Command::NextAlarm => "Nächster Wecker".into(),
            Command::ShowAlarms => "Weckerliste".into(),
            Command::AlarmDay { hour, minute, weekday } => {
                format!("Wecker {} {hour:02}:{minute:02}", weekday_short(*weekday))
            }
            Command::AlarmDays { hour, minute, days } => {
                format!("Wecker {} {hour:02}:{minute:02}", days_label(days))
            }
            Command::OpenUrl { url, .. } => {
                format!("Öffne {}", url.trim_start_matches("https://"))
            }
            Command::CloseApp(_) => "App geschlossen".into(),
            Command::TimerStop { delete: false } => "Timer gestoppt".into(),
            Command::TimerStop { delete: true } => "Timer gelöscht".into(),
            Command::AlarmStop { delete: false } => "Wecker gestoppt".into(),
            Command::AlarmStop { delete: true } => "Wecker gelöscht".into(),
            Command::OpenSettings(SettingsPage::General) => "Einstellungen".into(),
            Command::OpenSettings(SettingsPage::Wifi) => "WLAN-Einstellungen".into(),
            Command::OpenSettings(SettingsPage::Bluetooth) => "Bluetooth-Einstellungen".into(),
        }
    }
}

fn weekday_short(day: u8) -> &'static str {
    ["", "So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"].get(day as usize).copied().unwrap_or("")
}

/// Wochentag als Zahl (1 = Sonntag … 7 = Samstag) und ob es die Kurzform ist („mo“, „di“ …).
fn day_word(token: &str) -> Option<(u8, bool)> {
    let long = |t: &str| match t {
        "sonntag" => Some(1),
        "montag" => Some(2),
        "dienstag" => Some(3),
        "mittwoch" => Some(4),
        "donnerstag" => Some(5),
        "freitag" => Some(6),
        "samstag" | "sonnabend" => Some(7),
        _ => None,
    };
    if let Some(d) = long(token).or_else(|| token.strip_suffix('s').and_then(long)) {
        return Some((d, false));
    }
    match token {
        "so" => Some((1, true)),
        "mo" => Some((2, true)),
        "di" => Some((3, true)),
        "mi" => Some((4, true)),
        "do" => Some((5, true)),
        "fr" => Some((6, true)),
        "sa" => Some((7, true)),
        _ => None,
    }
}

/// Platz in der Woche ab Montag: Montag 0 … Sonntag 6.
fn week_pos(day: u8) -> u8 {
    (day + 5) % 7
}

fn day_at(pos: u8) -> u8 {
    (pos + 1) % 7 + 1
}

/// Alle genannten Wochentage, aufsteigend (1 = Sonntag … 7 = Samstag): einzelne Tage, „und“-Listen,
/// Bereiche („Montag bis Freitag“, „Mo-Di“, auch über das Wochenende „Freitag bis Montag“), „werktags“,
/// „am Wochenende“, „täglich“. Kurzformen („mo“, „di“ …) zählen nur in einem Bereich, weil „so“ und „do“ sonst
/// ganz normale Wörter sind.
pub(crate) fn weekday_set(tokens: &[&str]) -> Vec<u8> {
    let mut days: Vec<u8> = Vec::new();
    let add_range = |a: u8, b: u8, days: &mut Vec<u8>| {
        let (from, to) = (week_pos(a), week_pos(b));
        let mut pos = from;
        loop {
            days.push(day_at(pos));
            if pos == to {
                break;
            }
            pos = (pos + 1) % 7;
        }
    };
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i];
        match t {
            "werktags" | "werktage" | "wochentags" | "wochentage" => days.extend([2, 3, 4, 5, 6]),
            "wochenende" | "wochenendes" | "wochenenden" => days.extend([7, 1]),
            "taeglich" => days.extend(1..=7),
            "jeden" if tokens.get(i + 1) == Some(&"tag") => days.extend(1..=7),
            _ => {
                if let Some((a, _)) = day_word(t) {
                    let next = tokens.get(i + 1).copied();
                    let after = tokens.get(i + 2).copied().and_then(day_word);
                    if next == Some("bis") && after.is_some() {
                        add_range(a, after.map(|d| d.0).unwrap_or(a), &mut days);
                        i += 3;
                        continue;
                    }
                    if let Some((b, true)) = next.and_then(day_word) {
                        if day_word(t).is_some_and(|d| d.1) {
                            add_range(a, b, &mut days);
                            i += 2;
                            continue;
                        }
                    }
                    if !day_word(t).is_some_and(|d| d.1) {
                        days.push(a);
                    }
                }
            }
        }
        i += 1;
    }
    days.sort_unstable();
    days.dedup();
    days
}

/// Tage als kurzer Text: „täglich“, „Mo–Fr“ (ab drei aufeinanderfolgenden), sonst „Mo, Mi“.
pub fn days_label(days: &[u8]) -> String {
    let mut sorted: Vec<u8> = days.iter().copied().filter(|d| (1..=7).contains(d)).collect();
    sorted.sort_by_key(|d| week_pos(*d));
    sorted.dedup();
    if sorted.len() == 7 {
        return "täglich".to_string();
    }
    // Eine zusammenhängende Folge (auch über das Wochenende hinweg, z. B. Fr–Mo) beginnt bei dem Tag,
    // dessen Vorgänger fehlt.
    let in_set = |pos: u8| sorted.iter().any(|d| week_pos(*d) == pos);
    if sorted.len() >= 3 && sorted.len() < 7 {
        if let Some(start) = sorted.iter().map(|d| week_pos(*d)).find(|p| !in_set((p + 6) % 7)) {
            let run = (0..sorted.len() as u8).all(|k| in_set((start + k) % 7));
            if run {
                let end = (start + sorted.len() as u8 - 1) % 7;
                return format!("{}–{}", weekday_short(day_at(start)), weekday_short(day_at(end)));
            }
        }
    }
    sorted.iter().map(|d| weekday_short(*d)).collect::<Vec<_>>().join(", ")
}

const TLDS: &[&str] = &[
    "de", "com", "org", "net", "eu", "at", "ch", "io", "info", "app", "dev", "tv", "uk", "fr",
    "it", "nl", "es", "us", "co", "me", "ai",
];

/// „öffne URL www golem de in Firefox“ -> (Adresse, Browser-Name). Nur mit gültiger Endung.
fn open_url(tokens: &[&str]) -> Option<(String, Option<String>)> {
    if !tokens.first().is_some_and(|t| OPEN_VERBS.contains(t)) {
        return None;
    }
    let rest = &tokens[1..];
    // Browser: alles nach dem letzten „in“ / „im“.
    let split = rest.iter().rposition(|t| matches!(*t, "in" | "im" | "mit" | "ueber"));
    let (address, app) = match split {
        Some(i) => {
            let name: Vec<&str> =
                rest[i + 1..].iter().copied().filter(|t| !FILLERS.contains(t)).collect();
            let app = (!name.is_empty() && name != ["browser"]).then(|| name.join(" "));
            (&rest[..i], app)
        }
        None => (rest, None),
    };
    let parts: Vec<&str> = address
        .iter()
        .copied()
        .filter(|t| {
            !FILLERS.contains(t)
                && !matches!(*t, "url" | "adresse" | "webseite" | "website" | "seite" | "punkt" | "internetseite")
        })
        .collect();
    if parts.len() < 2 || !TLDS.contains(parts.last()?) {
        return None;
    }
    if !parts.iter().all(|p| p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return None;
    }
    Some((format!("https://{}", parts.join(".")), app))
}

/// „5 Min“, „1 Std 30 Min“, „30 Sek“.
fn duration_text(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!("{h} Std"));
    }
    if m > 0 {
        parts.push(format!("{m} Min"));
    }
    if s > 0 || parts.is_empty() {
        parts.push(format!("{s} Sek"));
    }
    parts.join(" ")
}

/// Ergebnis von [`parse_commands`]: die erkannten Befehle und die Satzteile ohne Treffer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    pub commands: Vec<Command>,
    pub unknown: Vec<String>,
}

/// Wie ein erkannter Satz behandelt wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Normaler Diktat-Text: einfügen.
    Dictation,
    /// Diese Befehle ausführen.
    Commands(Vec<Command>),
    /// Befehlsmodus, aber nichts Verständliches: „bitte wiederholen“.
    NotUnderstood(String),
}

/// Einstellungen für [`route`].
#[derive(Debug, Clone, PartialEq)]
pub struct RouteConfig {
    pub commands_enabled: bool,
    pub keyword_enabled: bool,
    /// Gültige Schlüsselwörter (ein oder mehrere Wörter), z. B. „Computer“.
    pub keywords: Vec<String>,
    /// Bezeichnungen schaltbarer Geräte (Lichter). „Flur an“ gilt per Schlüsselwort nur
    /// als Befehl, wenn es dazu ein Gerät gibt.
    pub devices: Vec<String>,
    /// Autorisierungswort für Steckdosen (z. B. „Sesam öffne dich“): muss im selben Satz
    /// vorkommen, sonst schaltet Murmel keine Steckdose. `None` = nie freigegeben.
    pub auth_phrase: Option<String>,
}

/// Gleiches Wort? Zahlen als Wort oder Ziffer („zehn“ = „10“) und ähnliche Schreibweisen zählen.
fn same_token(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if let (Some(x), Some(y)) = (number_word(a), number_word(b)) {
        return x == y;
    }
    a.chars().count() >= 5 && b.chars().count() >= 5 && similarity(a, b) >= 0.8
}

/// Sucht `phrase` (aufeinanderfolgende Wörter) im Satz. Liefert den Satz ohne die Phrase und ob sie
/// vorkam. Eine leere Phrase kommt nie vor.
fn take_auth(text: &str, phrase: Option<&str>) -> (String, bool) {
    let Some(phrase) = phrase else { return (text.to_string(), false) };
    let wanted: Vec<String> = normalize(phrase).split_whitespace().map(str::to_string).collect();
    if wanted.is_empty() {
        return (text.to_string(), false);
    }
    // Pro Wort des Satzes die normalisierten Teile; „10:30“ o. Ä. kann mehrere ergeben.
    let words: Vec<&str> = text.split_whitespace().collect();
    let norm: Vec<String> = words.iter().map(|w| normalize(w).trim().to_string()).collect();
    'start: for start in 0..words.len() {
        for (offset, want) in wanted.iter().enumerate() {
            match norm.get(start + offset) {
                Some(got) if same_token(got, want) => {}
                _ => continue 'start,
            }
        }
        let rest: Vec<&str> = words[..start].iter().chain(words[start + wanted.len()..].iter()).copied().collect();
        return (rest.join(" "), true);
    }
    (text.to_string(), false)
}

/// Markiert Lichtbefehle als freigegeben (Steckdosen dürfen dann schalten).
fn authorize(commands: Vec<Command>) -> Vec<Command> {
    commands
        .into_iter()
        .map(|c| match c {
            Command::Light { target, on } => Command::LightAuthorized { target, on },
            Command::SelfDestruct { seconds, .. } => Command::SelfDestruct { seconds, authorized: true },
            Command::SelfDestructCancel { .. } => Command::SelfDestructCancel { authorized: true },
            other => other,
        })
        .collect()
}

/// Entfernt ein Schlüsselwort am Satzanfang und liefert den Rest. `None`, wenn der Satz
/// nicht damit beginnt. Satzzeichen und Groß-/Kleinschreibung zählen nicht, ähnliche
/// Schreibweisen reichen.
pub fn strip_keyword(text: &str, keywords: &[String]) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    for keyword in keywords {
        let key = normalize(keyword);
        let n = key.split_whitespace().count();
        if n == 0 || words.len() < n {
            continue;
        }
        let head = normalize(&words[..n].join(" "));
        if similarity(&head.replace(' ', ""), &key.replace(' ', "")) >= KEYWORD_SIMILARITY {
            return Some(words[n..].join(" "));
        }
    }
    None
}

/// Zerlegt einen Satz (ohne Schlüsselwort) an „und“ / „dann“ in einzelne Befehle.
pub fn parse_commands(text: &str) -> Parsed {
    // Termine und Anrufe lesen Titel und Namen aus dem Originaltext und nehmen den ganzen Satz.
    if let Some(command) = crate::calendar::parse_search(text)
        .or_else(|| crate::calendar::parse_day(text))
        .or_else(|| crate::calendar::parse_event(text))
        .or_else(|| crate::calendar::parse_event_finish(text))
        .or_else(|| crate::calendar::parse_call(text)) {
        return Parsed { commands: vec![command], unknown: Vec::new() };
    }
    // Die Suche nimmt den Rest des Satzes als Suchbegriff mit (ein „und“ darin trennt nicht)
    // und behält Groß-/Kleinschreibung und Umlaute: deshalb aus dem Originaltext gelesen.
    let words: Vec<&str> = text.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        let starts_segment = i == 0 || matches!(normalize(words[i - 1]).trim(), "und" | "dann" | "danach");
        if starts_segment && matches!(normalize(word).trim(), "suche" | "suchen" | "such") {
            if let Some(search) = parse_search(&words[i..]) {
                let mut parsed = parse_commands(&words[..i].join(" "));
                parsed.commands.push(search);
                return parsed;
            }
        }
    }
    let normalized = normalize(text);
    // „alle Timer und alle Wecker löschen“: ein Satz mit „und“, der nicht getrennt werden darf.
    {
        let words: Vec<&str> = normalized.split_whitespace().collect();
        let delete = words.iter().any(|w| w.starts_with("loesch") || w.starts_with("entfern"));
        let all = words.iter().any(|w| matches!(*w, "alle" | "alles" | "saemtliche"));
        if delete && all && words.contains(&"timer") && words.contains(&"wecker") {
            return Parsed { commands: vec![Command::ScheduleClear], unknown: Vec::new() };
        }
    }
    let mut parsed = Parsed::default();
    let mut segment: Vec<&str> = Vec::new();
    let mut flush = |segment: &mut Vec<&str>, parsed: &mut Parsed| {
        if segment.is_empty() {
            return;
        }
        match parse_segment(segment) {
            Some(command) => parsed.commands.push(command),
            None => parsed.unknown.push(segment.join(" ")),
        }
        segment.clear();
    };
    let words: Vec<&str> = normalized.split_whitespace().collect();
    for (i, token) in words.iter().copied().enumerate() {
        // „Montag und Mittwoch“ ist eine Aufzählung von Tagen, kein zweiter Befehl.
        let between_days = token == "und"
            && i > 0
            && day_word(words[i - 1]).is_some_and(|d| !d.1)
            && words.get(i + 1).copied().and_then(day_word).is_some_and(|d| !d.1);
        if !between_days && matches!(token, "und" | "dann" | "danach" | "anschliessend") {
            flush(&mut segment, &mut parsed);
        } else if !between_days {
            segment.push(token);
        }
    }
    flush(&mut segment, &mut parsed);
    parsed
}

/// Wählt aus `labels` (Namen installierter Apps) den, der dem gesprochenen Namen am
/// ähnlichsten ist. Liefert den Index.
pub fn best_app_match(spoken: &str, labels: &[String]) -> Option<usize> {
    let spoken = normalize(spoken).replace(' ', "");
    if spoken.chars().count() < 2 {
        return None;
    }
    let mut best: Option<(usize, f32)> = None;
    for (index, label) in labels.iter().enumerate() {
        let label = normalize(label).replace(' ', "");
        if label.is_empty() {
            continue;
        }
        let score = if label == spoken {
            1.0
        } else if (label.chars().count() >= 4 && spoken.contains(&label))
            || (spoken.chars().count() >= 4 && label.contains(&spoken))
        {
            0.9
        } else {
            similarity(&spoken, &label)
        };
        if score >= APP_SIMILARITY && best.is_none_or(|(_, b)| score > b) {
            best = Some((index, score));
        }
    }
    best.map(|(index, _)| index)
}

/// Entscheidet, was mit einem erkannten Satz geschieht.
/// `forced`: Befehlsmodus (langer Druck), das Schlüsselwort ist dann nicht nötig.
pub fn route(text: &str, forced: bool, cfg: &RouteConfig) -> Route {
    if !cfg.commands_enabled {
        return Route::Dictation;
    }
    if forced {
        let body = strip_keyword(text, &cfg.keywords).unwrap_or_else(|| text.to_string());
        let (body, authorized) = take_auth(&body, cfg.auth_phrase.as_deref());
        return match all_known(&body) {
            Some(commands) if authorized => Route::Commands(authorize(commands)),
            Some(commands) => Route::Commands(commands),
            None => Route::NotUnderstood(text.to_string()),
        };
    }
    if !cfg.keyword_enabled {
        return Route::Dictation;
    }
    let Some(rest) = strip_keyword(text, &cfg.keywords) else {
        return Route::Dictation;
    };
    let (rest, authorized) = take_auth(&rest, cfg.auth_phrase.as_deref());
    match all_known(&rest) {
        Some(commands) if lights_known(&commands, &cfg.devices) => {
            Route::Commands(if authorized { authorize(commands) } else { commands })
        }
        _ => Route::Dictation,
    }
}

const GENERIC_SUFFIXES: &[&str] = &["beleuchtung", "lichtschalter", "licht", "lampe", "leuchte"];
const GENERIC_WORDS: &[&str] = &[
    "licht", "lichter", "lampe", "lampen", "leuchte", "beleuchtung", "schalter", "lichtschalter",
    "das", "die", "den", "dem", "der", "im", "in", "am", "an", "alle", "alles",
];

/// Suchwörter eines Namens: ohne Füllwörter, „Kellerlicht“ -> „keller“.
fn device_keys(text: &str) -> Vec<String> {
    let normalized = normalize(text);
    // „e g“ -> „eg“ und die Kürzel für Stockwerke ausschreiben.
    let mut words: Vec<String> = Vec::new();
    for word in normalized.split_whitespace() {
        let joined = match (words.last().map(String::as_str), word) {
            (Some("e"), "g") => Some("eg"),
            (Some("o"), "g") => Some("og"),
            (Some("u"), "g") => Some("ug"),
            _ => None,
        };
        match joined {
            Some(j) => *words.last_mut().unwrap_or(&mut String::new()) = j.to_string(),
            None => words.push(word.to_string()),
        }
    }
    words
        .iter()
        .map(|w| match w.as_str() {
            "eg" => "erdgeschoss",
            "og" => "obergeschoss",
            "ug" => "untergeschoss",
            // Synonyme: „Fernseher“ ist „TV“.
            "fernseher" | "fernsehgeraet" | "fernsehapparat" => "tv",
            other => other,
        })
        .filter(|t| !GENERIC_WORDS.contains(t))
        .map(|t| {
            GENERIC_SUFFIXES
                .iter()
                .find(|s| t.len() > s.len() && t.ends_with(*s))
                .map_or(t, |s| &t[..t.len() - s.len()])
                .to_string()
        })
        .filter(|t| !t.is_empty())
        .collect()
}

fn same_word(a: &str, b: &str) -> bool {
    a == b
        || similarity(a, b) >= 0.8
        || (a.len().min(b.len()) >= 4 && (a.starts_with(b) || b.starts_with(a)))
}

/// Welche Geräte (Indizes in `labels`) meint die gesprochene Bezeichnung? Ein Gerät passt,
/// wenn jedes Suchwort zu einem Wort seiner Bezeichnung passt. „Kellerlicht“ trifft also
/// alle Geräte mit „Keller“, „alle Lichter“ alle. Ohne Suchwort: keines.
pub fn match_devices(target: &str, labels: &[String]) -> Vec<usize> {
    let words = normalize(target);
    if words.split_whitespace().any(|w| w == "alle" || w == "alles") {
        return (0..labels.len()).collect();
    }
    let wanted = device_keys(target);
    if wanted.is_empty() {
        return Vec::new();
    }
    // Entspricht die Bezeichnung genau einem Gerät („TV“ gegenüber „Schlafzimmer TV“), meint sie nur
    // dieses. Sonst würden „TV an“ und „Schlafzimmer TV an“ beide Geräte schalten.
    let mut wanted_set = wanted.clone();
    wanted_set.sort();
    wanted_set.dedup();
    let exact: Vec<usize> = labels
        .iter()
        .enumerate()
        .filter(|(_, label)| {
            let mut keys = device_keys(label);
            keys.sort();
            keys.dedup();
            keys == wanted_set
        })
        .map(|(i, _)| i)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    // Pro Gerät: wie viele Suchwörter passen?
    let hits: Vec<usize> = labels
        .iter()
        .map(|label| {
            let have = device_keys(label);
            wanted.iter().filter(|w| have.iter().any(|h| same_word(w, h))).count()
        })
        .collect();
    let full: Vec<usize> =
        (0..labels.len()).filter(|&i| hits[i] == wanted.len()).collect();
    if !full.is_empty() {
        return full;
    }
    // Nichts passt ganz (z. B. ein Wort wurde falsch erkannt): die besten Treffer nehmen,
    // wenn mindestens die Hälfte der Wörter stimmt.
    let best = hits.iter().copied().max().unwrap_or(0);
    if wanted.len() <= 3 && best >= 1 && best * 2 >= wanted.len() {
        return (0..labels.len()).filter(|&i| hits[i] == best).collect();
    }
    Vec::new()
}

/// Passt jeder Licht-Befehl zu mindestens einem Gerät?
fn lights_known(commands: &[Command], devices: &[String]) -> bool {
    commands.iter().all(|c| match c {
        Command::Light { target, .. } => !match_devices(target, devices).is_empty(),
        _ => true,
    })
}

/// Alle Befehle, wenn der ganze Satz verstanden wurde (mindestens einer, kein Rest).
fn all_known(text: &str) -> Option<Vec<Command>> {
    let parsed = parse_commands(text);
    (parsed.unknown.is_empty() && !parsed.commands.is_empty()).then_some(parsed.commands)
}

const KEYWORD_SIMILARITY: f32 = 0.75;
const APP_SIMILARITY: f32 = 0.72;

/// Kleinschreibung, Umlaute als ae/oe/ue/ss, Satzzeichen weg. Uhrzeiten wie „7:30“
/// werden zu „7 uhr 30“.
pub(crate) fn normalize(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let between_digits = i > 0
            && chars[i - 1].is_ascii_digit()
            && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        if (c == ':' || c == '.') && between_digits {
            out.push_str(" uhr ");
        } else if c.is_alphanumeric() {
            for lower in c.to_lowercase() {
                match lower {
                    'ä' => out.push_str("ae"),
                    'ö' => out.push_str("oe"),
                    'ü' => out.push_str("ue"),
                    'ß' => out.push_str("ss"),
                    other => out.push(other),
                }
            }
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 1,0 = gleich, 0,0 = nichts gemeinsam (Levenshtein, auf die Länge normiert).
fn similarity(a: &str, b: &str) -> f32 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 0.0;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut current = vec![i];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            current.push((previous[j] + 1).min(current[j - 1] + 1).min(previous[j - 1] + cost));
        }
        previous = current;
    }
    1.0 - previous[b.len()] as f32 / longest as f32
}

fn has(tokens: &[&str], words: &[&str]) -> bool {
    tokens.iter().any(|t| words.contains(t))
}

fn has_prefix(tokens: &[&str], prefix: &str) -> bool {
    tokens.iter().any(|t| t.starts_with(prefix))
}

const ON: &[&str] = &["an", "ein", "einschalten", "anschalten", "anmachen", "aktivieren", "einmachen"];
const OFF: &[&str] = &["aus", "ausschalten", "ausmachen", "abschalten", "deaktivieren"];

/// Ein Satzteil (normalisierte Wörter) als Befehl, oder `None`.
fn parse_segment(tokens: &[&str]) -> Option<Command> {
    let joined = tokens.join("");

    // „Sprachausgabe stoppen“, „Vorlesen stoppen“, „hör auf zu lesen“, „sei still“.
    let speech_word = has(
        tokens,
        &["sprachausgabe", "vorlesen", "vorzulesen", "vorlesung", "reden", "sprechen", "lesen", "ansage", "stimme"],
    );
    let stop_word = has(tokens, &["stop", "stopp", "stoppe", "stoppen", "halt", "beende", "beenden", "abbrechen", "aus", "ausschalten"]);
    if (speech_word && (stop_word || (has(tokens, &["hoer", "hoere"]) && has(tokens, &["auf"]))))
        || joined == "seistill"
        || joined == "seiruhig"
        || joined == "ruhe"
    {
        return Some(Command::StopSpeech);
    }

    if has(tokens, &["taschenlampe", "taschenlampen"]) {
        let on = has(tokens, ON);
        let off = has(tokens, OFF);
        return Some(Command::Torch(match (on, off) {
            (true, false) => Switch::On,
            (false, true) => Switch::Off,
            _ => Switch::Toggle,
        }));
    }
    let device = has(tokens, &["handy", "telefon", "smartphone", "geraet", "rechner", "pc", "laptop"]);
    if (device
        && has(
            tokens,
            &["aus", "ausschalten", "abschalten", "herunterfahren", "runterfahren", "neu", "neustarten", "neustart", "reboot"],
        ))
        || has(tokens, &["ausschaltmenue", "neustart", "herunterfahren", "runterfahren"])
    {
        return Some(Command::PowerMenu);
    }
    let delete = tokens.iter().any(|t| {
        t.starts_with("loesch") || t.starts_with("entfern")
    }) || has(tokens, &["beenden", "beende", "abbrechen", "breche"]);
    let stop = delete
        || has(
            tokens,
            &[
                "stoppen", "stoppe", "stopp", "stop", "pausieren", "pausiere", "pause",
                "anhalten", "halte", "aus", "ausschalten", "ausmachen", "abschalten",
            ],
        );
    if has(tokens, &["weckerliste", "timerliste", "wecker-liste"]) {
        return Some(Command::ShowAlarms);
    }
    if has(tokens, &["timer"]) {
        if has(tokens, &["fortsetzen", "fortsetze", "weiter", "weiterlaufen", "fortfahren"]) {
            return Some(Command::TimerResume);
        }
        if delete && has(tokens, &["alle", "alles"]) {
            return Some(Command::TimerDeleteAll);
        }
        if stop {
            return Some(Command::TimerStop { delete });
        }
        return timer_seconds(tokens).map(|seconds| Command::Timer { seconds });
    }
    if has(tokens, &["wecker"]) {
        let days = weekday_set(tokens);
        let time = alarm_time(tokens);
        // „alle Wecker (um 7:30) / Wecker um 6 Uhr (Montag bis Freitag) aktivieren / ausschalten“: nur schalten.
        let creating = tokens.iter().any(|t| {
            t.starts_with("stell") || t.starts_with("erstell") || t.starts_with("setz") || t.starts_with("leg")
        });
        let all = has(tokens, &["alle", "alles", "saemtliche"]);
        if !delete && (all || ((time.is_some() || !days.is_empty()) && !creating)) {
            let on = has(tokens, ON) || tokens.iter().any(|t| t.starts_with("aktivier"));
            let off = has(tokens, OFF) || tokens.iter().any(|t| t.starts_with("deaktivier"));
            if on != off {
                return Some(Command::AlarmSwitch { on, time, days });
            }
        }
        if delete && has(tokens, &["alle", "alles", "saemtliche"]) {
            return Some(Command::AlarmDeleteAll);
        }
        if has(tokens, &["wann", "naechste", "naechsten", "naechster", "klingelt"]) {
            return Some(Command::NextAlarm);
        }
        if has(tokens, &["zeig", "zeige", "anzeigen", "liste", "welche", "alle", "oeffne"]) {
            return Some(Command::ShowAlarms);
        }
        if stop {
            return Some(Command::AlarmStop { delete });
        }
        return time.map(|(hour, minute)| match days.as_slice() {
            [] => Command::Alarm { hour, minute },
            [weekday] => Command::AlarmDay { hour, minute, weekday: *weekday },
            _ => Command::AlarmDays { hour, minute, days },
        });
    }
    if let Some(command) = key_command(tokens) {
        return Some(command);
    }
    if let Some((url, app)) = open_url(tokens) {
        return Some(Command::OpenUrl { url, app });
    }
    if let Some(name) = close_app_name(tokens) {
        return Some(Command::CloseApp(name));
    }
    if has(tokens, &["screenshot", "bildschirmfoto", "bildschirmfotos"]) {
        return Some(Command::Screenshot);
    }
    if has_prefix(tokens, "sperr") && has(tokens, &["bildschirm", "display"]) {
        return Some(Command::LockScreen);
    }
    if joined.contains("wlan") || joined.contains("wifi") {
        return Some(Command::OpenSettings(SettingsPage::Wifi));
    }
    if joined.contains("bluetooth") {
        return Some(Command::OpenSettings(SettingsPage::Bluetooth));
    }
    if let Some((uri, label)) = settings_topic(tokens) {
        return Some(Command::SettingsTopic { uri, label });
    }
    if has(tokens, &["einstellungen", "einstellung"]) {
        return Some(Command::OpenSettings(SettingsPage::General));
    }
    {
        let about_sound = has(tokens, &["lautstaerke", "ton"]);
        let max_word = has(tokens, &["maximum", "maximal", "maximale", "voll", "volle", "volles", "hoechste", "hoechster", "hoechstwert"]);
        let hundred = has(tokens, &["auf"]) && tokens.iter().any(|t| parse_number(t) == Some(100));
        if about_sound && (max_word || hundred) {
            return Some(Command::VolumeMax);
        }
    }
    {
        let about_sound = has(tokens, &["lautstaerke", "ton"]);
        let relative = has(tokens, &["lauter", "leiser", "erhoehen", "senken", "senke", "verringern", "reduzieren", "runter", "hoch", "rauf", "um"]);
        let set_word = has(tokens, &["auf", "setze", "setzen", "stelle", "stellen", "einstellen", "stell"]);
        if about_sound && (set_word || tokens.len() <= 3) && !relative {
            if let Some(n) = tokens.iter().filter_map(|t| parse_number(t)).find(|n| (1..=99).contains(n)) {
                return Some(Command::VolumeSet { percent: n as i32 });
            }
        }
    }
    // „Lautstärke um 10 Prozent erhöhen“, „Ton 10% lauter“, „20 Prozent leiser“ (das %-Zeichen fällt beim Normalisieren weg).
    {
        let louder = has(tokens, &["lauter", "erhoehen", "erhoehe", "hoeher", "rauf", "hoch", "steigern"]);
        let quieter = has(tokens, &["leiser", "senken", "senke", "verringern", "verringere", "reduzieren", "reduziere", "runter", "niedriger"]);
        let about_sound = has(tokens, &["lautstaerke", "ton", "lauter", "leiser"]);
        if about_sound && louder != quieter && !has(tokens, &["wecker", "timer", "uhr"]) {
            if let Some(n) = tokens.iter().filter_map(|t| parse_number(t)).find(|n| (1..=100).contains(n)) {
                let n = n as i32;
                return Some(Command::VolumeBy { percent: if louder { n } else { -n } });
            }
        }
    }
    if tokens.iter().any(|t| t.starts_with("selbstzerstoer")) {
        if has(tokens, &["abbrechen", "abbruch", "stoppen", "stoppe", "stopp", "beenden", "breche"]) {
            return Some(Command::SelfDestructCancel { authorized: false });
        }
        return countdown_seconds(tokens).map(|seconds| Command::SelfDestruct { seconds, authorized: false });
    }
    let sound = has(tokens, &["ton", "lautstaerke", "sound", "audio", "klang"]);
    let muted = tokens.iter().any(|t| t.starts_with("stumm"));
    let undo = has(tokens, &["aufheben", "aufhebung", "beenden", "vorherigen", "vorherige", "vorheriger", "vorher", "wiederherstellen", "wiederherstellung", "zurueck", "frueheren", "fruehere", "wieder"]);
    let switch_word = has(tokens, &["schalten", "schalte", "machen", "mache"]);
    if (muted && (undo || (has(tokens, OFF) && !switch_word)))
        || (sound && undo && !muted)
        || (has(tokens, &["ton"]) && has(tokens, ON) && !muted)
    {
        return Some(Command::Unmute);
    }
    if muted
        || (has(tokens, &["lautstaerke"]) && has(tokens, &["null", "0", "stumm", "aus"]))
        || (has(tokens, &["ton"]) && has(tokens, OFF))
    {
        return Some(Command::Mute);
    }
    if has(tokens, &["lauter"])
        || (has(tokens, &["lautstaerke"]) && has(tokens, &["erhoehen", "hoeher", "hoch", "rauf", "laut"]))
    {
        return Some(Command::VolumeUp);
    }
    if has(tokens, &["leiser"])
        || (has(tokens, &["lautstaerke"])
            && has(tokens, &["runter", "senken", "niedriger", "verringern", "reduzieren", "leise"]))
    {
        return Some(Command::VolumeDown);
    }
    if let Some(jump) = music_jump(tokens) {
        return Some(jump);
    }
    if has(tokens, &["fenster"]) && tokens.len() <= 3 {
        let wants_next = has(tokens, &["naechstes", "naechste", "naechsten", "wechseln", "wechsle"]);
        if wants_next && !has(tokens, &["zu", "zum", "auf"]) {
            return Some(Command::NextWindow);
        }
    }
    if let Some(name) = switch_window_name(tokens) {
        return Some(Command::SwitchWindow(name));
    }
    let media_word = has(tokens, &["musik", "lied", "titel", "song", "wiedergabe"]);
    if has(tokens, &["naechstes", "naechster", "naechste", "ueberspringen", "skip"]) {
        return Some(Command::MusicNext);
    }
    if has(tokens, &["voriges", "voriger", "vorheriges", "vorheriger", "vorherige", "vorige"])
        || (has(tokens, &["zurueck"]) && media_word)
    {
        return Some(Command::MusicPrevious);
    }
    if has(tokens, &["pause", "pausiere", "pausieren", "stopp", "stop", "stoppe", "anhalten"]) {
        return Some(Command::MusicPause);
    }
    if has(tokens, &["spiele", "spielen", "abspielen", "play", "fortsetzen", "weiterspielen"]) {
        return Some(Command::MusicPlay);
    }
    if media_word {
        return Some(if has(tokens, OFF) { Command::MusicPause } else { Command::MusicPlay });
    }
    if has(tokens, HOME_WORDS) {
        return Some(Command::Home);
    }
    if has(tokens, &["zurueck"]) && tokens.len() <= 3 {
        return Some(Command::Back);
    }
    if let Some(light) = light_command(tokens) {
        return Some(light);
    }
    open_app_name(tokens).map(|name| {
        if name == "kalender" {
            Command::CalendarOpen
        } else {
            Command::OpenApp(name)
        }
    })
}

/// Seiten der Windows-Einstellungen: (Wörter, Adresse, Beschriftung, auch ohne „Einstellungen“).
const SETTINGS_TOPICS: &[(&[&str], &str, &str, bool)] = &[
    (&["update", "updates", "aktualisierung", "aktualisierungen", "windowsupdate"], "ms-settings:windowsupdate", "Windows Update", true),
    (&["bildschirm", "anzeige", "display", "monitor"], "ms-settings:display", "Anzeige", false),
    (&["sound", "ton", "audio", "klang"], "ms-settings:sound", "Sound", false),
    (&["apps", "anwendungen", "programme"], "ms-settings:appsfeatures", "Apps", false),
    (&["netzwerk", "internet"], "ms-settings:network", "Netzwerk", false),
    (&["personalisierung", "hintergrund", "farben", "design", "themes"], "ms-settings:personalization", "Personalisierung", false),
    (&["konto", "konten", "benutzerkonto", "benutzerkonten"], "ms-settings:yourinfo", "Konto", false),
    (&["datenschutz"], "ms-settings:privacy", "Datenschutz", false),
    (&["akku", "energie", "energiesparen", "energieoptionen", "strom"], "ms-settings:powersleep", "Energie", false),
    (&["speicher", "speicherplatz"], "ms-settings:storagesense", "Speicher", false),
    (&["standardapps", "standardprogramme"], "ms-settings:defaultapps", "Standard-Apps", false),
    (&["datum", "uhrzeit", "zeit"], "ms-settings:dateandtime", "Datum und Uhrzeit", false),
    (&["sprache", "region", "spracheinstellungen"], "ms-settings:regionlanguage", "Sprache und Region", false),
    (&["drucker", "scanner"], "ms-settings:printers", "Drucker", false),
    (&["maus", "touchpad"], "ms-settings:mousetouchpad", "Maus", false),
    (&["tastatur", "eingabe"], "ms-settings:typing", "Eingabe", false),
    (&["benachrichtigungen", "mitteilungen"], "ms-settings:notifications", "Benachrichtigungen", false),
    (&["taskleiste"], "ms-settings:taskbar", "Taskleiste", false),
    (&["autostart"], "ms-settings:startupapps", "Autostart", false),
    (&["wiederherstellung", "zuruecksetzen"], "ms-settings:recovery", "Wiederherstellung", false),
    (&["barrierefreiheit"], "ms-settings:easeofaccess", "Barrierefreiheit", false),
    (&["vpn"], "ms-settings:network-vpn", "VPN", false),
    (&["hotspot"], "ms-settings:network-mobilehotspot", "Hotspot", false),
    (&["flugmodus"], "ms-settings:network-airplanemode", "Flugmodus", false),
    (&["nachtlicht", "nachtmodus"], "ms-settings:nightlight", "Nachtlicht", false),
    (&["systeminfo", "systeminformationen", "geraeteinformationen"], "ms-settings:about", "Systeminfo", false),
    (&["defender", "windowssicherheit", "sicherheit"], "windowsdefender:", "Windows-Sicherheit", false),
];

/// „Einstellungen Bildschirm“, „Soundeinstellungen“, „Windows Update“: die passende Seite.
fn settings_topic(tokens: &[&str]) -> Option<(&'static str, &'static str)> {
    // „Soundeinstellungen“ in „sound“ und „einstellungen“ zerlegen.
    let mut words: Vec<&str> = Vec::new();
    for token in tokens {
        match token.strip_suffix("einstellungen").or_else(|| token.strip_suffix("einstellung")) {
            Some(prefix) if !prefix.is_empty() => {
                words.push(prefix);
                words.push("einstellungen");
            }
            _ => words.push(token),
        }
    }
    let wants_settings = has(&words, &["einstellungen", "einstellung"]);
    SETTINGS_TOPICS
        .iter()
        .find(|(keys, _, _, bare)| has(&words, keys) && (wants_settings || *bare))
        .map(|(_, uri, label, _)| (*uri, *label))
}

/// „Cursor ans Ende“, „Cursor an den Anfang“, „Zeilenende“, „Cursor drei Zeichen nach links“.
fn cursor_move(tokens: &[&str]) -> Option<TextNav> {
    let cursor = has(tokens, &["cursor", "zeiger", "einfuegemarke", "textcursor"]);
    if has(tokens, &["zeilenanfang", "zeilenstart", "zeilenbeginn"]) {
        return Some(TextNav::LineStart);
    }
    if has(tokens, &["zeilenende"]) {
        return Some(TextNav::LineEnd);
    }
    if has(tokens, &["textanfang", "textbeginn"]) {
        return Some(TextNav::TextStart);
    }
    if has(tokens, &["textende"]) {
        return Some(TextNav::TextEnd);
    }
    if cursor && has(tokens, &["ende", "schluss"]) {
        return Some(TextNav::TextEnd);
    }
    if cursor && has(tokens, &["anfang", "beginn"]) {
        return Some(TextNav::TextStart);
    }
    if (cursor || has(tokens, &["zeichen"])) && has(tokens, &["links", "rechts"]) {
        let count = tokens.iter().find_map(|t| number_word(t)).unwrap_or(1).clamp(1, 200) as i32;
        return Some(TextNav::Chars(if has(tokens, &["links"]) { -count } else { count }));
    }
    None
}

/// „drei“ oder „3“ als Zahl (bis zwölf als Wort).
fn number_word(word: &str) -> Option<u32> {
    if let Ok(n) = word.parse::<u32>() {
        return Some(n);
    }
    Some(match word {
        "ein" | "eine" | "einen" | "einem" | "eins" => 1,
        "zwei" => 2,
        "drei" => 3,
        "vier" => 4,
        "fuenf" => 5,
        "sechs" => 6,
        "sieben" => 7,
        "acht" => 8,
        "neun" => 9,
        "zehn" => 10,
        "elf" => 11,
        "zwoelf" => 12,
        _ => return None,
    })
}

const BROWSERS: &[&str] = &["firefox", "chrome", "edge", "brave", "opera", "vivaldi"];

/// „suche in Firefox nach Wetter“ aus den Originalwörtern (ab „suche“ bis zum Satzende).
fn parse_search(words: &[&str]) -> Option<Command> {
    const GLUE: &[&str] = &["in", "im", "bei", "mit", "auf", "ueber", "per", "den", "die", "das", "dem", "bitte", "mal", "browser"];
    const GENERIC: &[&str] = &["internet", "web", "netz", "google"];
    let rest = &words[1..];
    let nach = rest.iter().position(|w| normalize(w).trim() == "nach");
    let (browser_words, query_words): (&[&str], &[&str]) = match nach {
        Some(n) => (&rest[..n], &rest[n + 1..]),
        // „suche in Firefox Shelly“ ohne „nach“: Präposition und Browsername, dann der Suchbegriff.
        None if rest.len() >= 3
            && matches!(normalize(rest[0]).trim(), "in" | "im" | "bei")
            && (BROWSERS.contains(&normalize(rest[1]).trim())
                || matches!(normalize(rest[1]).trim(), "startmenue" | "startmenu")) =>
        {
            (&rest[..2], &rest[2..])
        }
        // „Start Menü“ in zwei Wörtern.
        None if rest.len() >= 4
            && matches!(normalize(rest[0]).trim(), "in" | "im" | "bei")
            && normalize(rest[1]).trim() == "start"
            && matches!(normalize(rest[2]).trim(), "menue" | "menu") =>
        {
            (&rest[..3], &rest[3..])
        }
        None => (&[], rest),
    };
    let browser: Vec<String> = browser_words
        .iter()
        .map(|w| normalize(w).trim().to_string())
        .filter(|w| !w.is_empty() && !GLUE.contains(&w.as_str()))
        .collect();
    if browser.len() > 3 {
        return None;
    }
    // „suche im Startmenü nach Rechner“: kein Browser, sondern die Startmenü-Suche.
    if matches!(browser.join("").as_str(), "startmenue" | "startmenu") {
        let query = query_words
            .join(" ")
            .trim_matches(|c: char| ".,!?;:\"'„“”‚‘’".contains(c) || c.is_whitespace())
            .to_string();
        return (!query.is_empty()).then_some(Command::StartSearch(query));
    }
    let mut browser = (!browser.is_empty() && !GENERIC.contains(&browser.join(" ").as_str()))
        .then(|| browser.join(" "));
    let mut query: Vec<&str> = query_words.to_vec();
    // „suche nach Katzen in Firefox“: der Browser am Ende gehört nicht zum Suchbegriff.
    if browser.is_none() && query.len() >= 3 {
        let (prep, name) = (normalize(query[query.len() - 2]), normalize(query[query.len() - 1]));
        if matches!(prep.trim(), "in" | "im" | "bei") && BROWSERS.contains(&name.trim()) {
            browser = Some(name.trim().to_string());
            query.truncate(query.len() - 2);
        }
    }
    let query = query
        .join(" ")
        .trim_matches(|c: char| ".,!?;:\"'„“”‚‘’".contains(c) || c.is_whitespace())
        .to_string();
    (!query.is_empty()).then_some(Command::Search { query, browser })
}

/// Tasten („Enter“, „kopieren“, „Strg C“, „nächster Tab“), Scrollen und „drücke Name“.
fn key_command(tokens: &[&str]) -> Option<Command> {
    const PRESS: &[&str] = &["druecke", "druecken", "sende", "senden", "taste"];
    let pressing = tokens.iter().any(|t| matches!(*t, "druecke" | "druecken" | "sende" | "senden"));
    let words: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| !FILLERS.contains(t) && !PRESS.contains(t))
        .collect();
    let keys = |combo: KeyCombo, label: &str| Some(Command::Keys { combo, label: label.to_string() });

    // Startmenü öffnen: „Startmenü“, „öffne das Startmenü“, „Start Menü“.
    if has(tokens, &["startmenue", "startmenu"]) || (has(tokens, &["start"]) && has(tokens, &["menue", "menu"])) {
        return Some(Command::StartMenu);
    }

    // Scrollen: „scrolle nach unten“, „ganz nach oben scrollen“.
    if has_prefix(tokens, "scroll") {
        let up = has(tokens, &["hoch", "oben", "rauf", "aufwaerts", "zurueck"]);
        // „zum Anfang“, „zum Ende“, „zum Seitenanfang“.
        if has(tokens, &["anfang", "seitenanfang", "dokumentanfang", "beginn", "seitenbeginn"]) {
            return Some(Command::Scroll { down: false, amount: ScrollAmount::Edge });
        }
        if has(tokens, &["ende", "seitenende", "dokumentende", "schluss"]) {
            return Some(Command::Scroll { down: true, amount: ScrollAmount::Edge });
        }
        // „scrolle 3 Seiten nach unten“, „eine Seite hoch“.
        if let Some(i) = tokens.iter().position(|t| matches!(*t, "seite" | "seiten")) {
            let count = if i > 0 { parse_number(tokens[i - 1]) } else { None };
            let pages = count.or((tokens[i] == "seite").then_some(1));
            if let Some(pages) = pages.filter(|p| (1..=200).contains(p)) {
                return Some(Command::ScrollPages { down: !up, pages });
            }
        }
        let amount = if has(tokens, &["ganz"]) {
            ScrollAmount::Edge
        } else if has(tokens, &["viel", "weit", "mehr", "weiter"]) && !has(tokens, &["etwas"]) {
            ScrollAmount::Large
        } else if has(tokens, &["etwas", "bisschen", "kurz", "wenig", "leicht"]) {
            ScrollAmount::Small
        } else {
            ScrollAmount::Normal
        };
        return Some(Command::Scroll { down: !up, amount });
    }

    // Tabs im Browser.
    if has(tokens, &["tab", "reiter"]) {
        if has(tokens, &["taste"]) {
            return keys(KeyCombo::key(Key::Tab), "Tab");
        }
        let number = words.iter().find_map(|t| match *t {
            "eins" | "1" => Some(1),
            "zwei" | "2" => Some(2),
            "drei" | "3" => Some(3),
            "vier" | "4" => Some(4),
            "fuenf" | "5" => Some(5),
            "sechs" | "6" => Some(6),
            "sieben" | "7" => Some(7),
            "acht" | "8" => Some(8),
            "neun" | "9" => Some(9),
            _ => None,
        });
        if let Some(n) = number {
            return keys(KeyCombo::ctrl(Key::Digit(n)), &format!("Tab {n}"));
        }
        if has(tokens, &["naechster", "naechsten", "naechste", "naechstes", "weiter", "rechts"]) {
            return keys(KeyCombo::ctrl(Key::Tab), "Nächster Tab");
        }
        if has(tokens, &["vorheriger", "vorherigen", "vorherige", "voriger", "vorigen", "vorige", "zurueck", "links"]) {
            return keys(KeyCombo::new(true, true, false, Key::Tab), "Vorheriger Tab");
        }
        if has_prefix(tokens, "schliess") {
            return keys(KeyCombo::ctrl(Key::Letter('w')), "Tab schließen");
        }
        if has_prefix(tokens, "neu") || has_prefix(tokens, "oeffn") {
            return keys(KeyCombo::ctrl(Key::Letter('t')), "Neuer Tab");
        }
        return None;
    }

    if has(tokens, &["adressleiste", "adresszeile", "adressfeld"]) {
        return keys(KeyCombo::ctrl(Key::Letter('l')), "Adressleiste");
    }
    if has(tokens, &["aktualisieren"]) || (has(tokens, &["laden"]) && has_prefix(tokens, "neu")) {
        return keys(KeyCombo::key(Key::F(5)), "Seite neu laden");
    }
    if has(tokens, &["seite"]) {
        if has(tokens, &["runter", "unten", "ab"]) {
            return keys(KeyCombo::key(Key::PageDown), "Seite runter");
        }
        if has(tokens, &["hoch", "oben", "rauf", "auf"]) {
            return keys(KeyCombo::key(Key::PageUp), "Seite hoch");
        }
    }
    if has(tokens, &["pfeil"]) && !words.first().is_some_and(|w| is_modifier_word(w)) {
        let arrow = words.iter().find_map(|t| match *t {
            "hoch" | "rauf" | "oben" => Some((Key::Up, "Pfeil hoch")),
            "runter" | "unten" => Some((Key::Down, "Pfeil runter")),
            "links" => Some((Key::Left, "Pfeil links")),
            "rechts" => Some((Key::Right, "Pfeil rechts")),
            _ => None,
        });
        if let Some((key, label)) = arrow {
            return keys(KeyCombo::key(key), label);
        }
    }

    // Textfelder wechseln: „nächstes Feld“ (Tab), „vorheriges Feld“ (Umschalt+Tab).
    if has(tokens, &["feld", "textfeld", "eingabefeld"]) {
        if has(tokens, &["naechstes", "naechste", "naechsten", "weiter"]) {
            return keys(KeyCombo::key(Key::Tab), "Nächstes Feld");
        }
        if has(tokens, &["vorheriges", "voriges", "vorherige", "vorige", "zurueck"]) {
            return keys(KeyCombo::new(false, true, false, Key::Tab), "Vorheriges Feld");
        }
    }
    // Cursor bewegen: „Cursor ans Ende“, „Cursor drei Zeichen nach links“.
    if let Some(nav) = cursor_move(tokens) {
        return Some(Command::MoveCursor(nav));
    }
    let deleting = has_prefix(tokens, "loesch") || has_prefix(tokens, "entfern");
    // Zeile löschen.
    if deleting && has(tokens, &["zeile", "zeilen"]) {
        return Some(Command::DeleteLine);
    }
    // Die nächsten Wörter rechts vom Cursor löschen: „lösche die nächsten zwei Wörter“.
    if deleting
        && tokens.iter().any(|t| t.starts_with("wort") || t.starts_with("woert"))
        && has(tokens, &["naechsten", "naechste", "naechstes", "folgenden", "folgende", "folgendes"])
    {
        let count = tokens.iter().find_map(|t| number_word(t)).unwrap_or(1);
        return Some(Command::DeleteNextWords(count.clamp(1, 50)));
    }
    // Wörter löschen: „Wort löschen“, „die letzten drei Wörter löschen“.
    if (has_prefix(tokens, "loesch") || has_prefix(tokens, "entfern"))
        && tokens.iter().any(|t| t.starts_with("wort") || t.starts_with("woert"))
    {
        let count = tokens.iter().find_map(|t| number_word(t)).unwrap_or(1);
        return Some(Command::DeleteWords(count.clamp(1, 50)));
    }
    // Text im aktuellen Feld ganz löschen.
    if has_prefix(tokens, "loesch") || has_prefix(tokens, "entfern") || has_prefix(tokens, "leer") {
        let whole = has(tokens, &["text", "alles", "feld", "textfeld", "eingabefeld", "inhalt"]);
        let part = has(tokens, &["zeichen", "wort", "buchstabe", "buchstaben"]);
        if whole && !part {
            return Some(Command::ClearText);
        }
    }

    // Feste Wendungen (ohne Füllwörter genau diese Wörter).
    const PHRASES: &[(&[&str], KeyCombo, &str)] = &[
        (&["enter"], KeyCombo::key(Key::Enter), "Enter"),
        (&["eingabe"], KeyCombo::key(Key::Enter), "Enter"),
        (&["eingabetaste"], KeyCombo::key(Key::Enter), "Enter"),
        (&["bestaetigen"], KeyCombo::key(Key::Enter), "Enter"),
        (&["escape"], KeyCombo::key(Key::Escape), "Esc"),
        (&["esc"], KeyCombo::key(Key::Escape), "Esc"),
        (&["abbrechen"], KeyCombo::key(Key::Escape), "Esc"),
        (&["abbruch"], KeyCombo::key(Key::Escape), "Esc"),
        (&["verwerfen"], KeyCombo::key(Key::Escape), "Esc"),
        (&["kopieren"], KeyCombo::ctrl(Key::Letter('c')), "Kopieren"),
        (&["kopiere"], KeyCombo::ctrl(Key::Letter('c')), "Kopieren"),
        (&["einfuegen"], KeyCombo::ctrl(Key::Letter('v')), "Einfügen"),
        (&["fuege", "ein"], KeyCombo::ctrl(Key::Letter('v')), "Einfügen"),
        (&["ausschneiden"], KeyCombo::ctrl(Key::Letter('x')), "Ausschneiden"),
        (&["schneide", "aus"], KeyCombo::ctrl(Key::Letter('x')), "Ausschneiden"),
        (&["alles", "markieren"], KeyCombo::ctrl(Key::Letter('a')), "Alles markieren"),
        (&["markiere", "alles"], KeyCombo::ctrl(Key::Letter('a')), "Alles markieren"),
        (&["alles", "auswaehlen"], KeyCombo::ctrl(Key::Letter('a')), "Alles markieren"),
        (&["waehle", "alles", "aus"], KeyCombo::ctrl(Key::Letter('a')), "Alles markieren"),
        (&["rueckgaengig"], KeyCombo::ctrl(Key::Letter('z')), "Rückgängig"),
        (&["mach", "rueckgaengig"], KeyCombo::ctrl(Key::Letter('z')), "Rückgängig"),
        (&["wiederherstellen"], KeyCombo::ctrl(Key::Letter('y')), "Wiederherstellen"),
        (&["speichern"], KeyCombo::ctrl(Key::Letter('s')), "Speichern"),
        (&["entf"], KeyCombo::key(Key::Delete), "Entf"),
        (&["delete"], KeyCombo::key(Key::Delete), "Entf"),
        (&["backspace"], KeyCombo::key(Key::Backspace), "Rücktaste"),
        (&["rueck"], KeyCombo::key(Key::Backspace), "Rücktaste"),
        (&["ruecktaste"], KeyCombo::key(Key::Backspace), "Rücktaste"),
        (&["zeichen", "loeschen"], KeyCombo::key(Key::Backspace), "Zeichen gelöscht"),
        (&["letztes", "zeichen", "loeschen"], KeyCombo::key(Key::Backspace), "Zeichen gelöscht"),
        (&["leertaste"], KeyCombo::key(Key::Space), "Leertaste"),
        (&["leerzeichen"], KeyCombo::key(Key::Space), "Leertaste"),
        (&["neue", "zeile"], KeyCombo::key(Key::Enter), "Neue Zeile"),
        (&["zeilenumbruch"], KeyCombo::key(Key::Enter), "Neue Zeile"),
    ];
    for (phrase, combo, label) in PHRASES {
        if words.as_slice() == *phrase {
            return keys(*combo, label);
        }
    }

    // Gesprochene Kombination: „Strg C“, „Strg Umschalt T“, „Alt Pfeil links“ (Zusatztaste zuerst).
    if words.first().is_some_and(|w| is_modifier_word(w)) {
        let spoken: Vec<&str> = words.iter().copied().filter(|w| *w != "pfeil").collect();
        if let Some(combo) = combo_from_words(&spoken) {
            return keys(combo, &combo.label());
        }
    }
    // „drücke Enter“, „drücke F5“, sonst ein eigenes Tastenkürzel „drücke Equalizer“.
    if pressing && !words.is_empty() {
        if words.len() == 1 {
            if let Some(key) = key_from_word(words[0]) {
                let combo = KeyCombo::key(key);
                return keys(combo, &combo.label());
            }
        }
        return Some(Command::CustomKeys(words.join(" ")));
    }
    None
}

/// „Kellerlicht aus“, „schalte Flur an“: ein Ein-/Aus-Wort plus eine Bezeichnung.
fn light_command(tokens: &[&str]) -> Option<Command> {
    const NOISE: &[&str] = &[
        "schalte", "schalt", "schalten", "mach", "mache", "machen", "bitte", "mal", "das", "die",
        "den", "dem", "im", "in", "am", "der", "des",
    ];
    // Das Ein-/Aus-Wort steht am Ende („Flur an“); „ein“ mitten im Satz ist ein Artikel.
    let last = tokens.last()?;
    let on = ON.contains(last);
    if !on && !OFF.contains(last) {
        return None;
    }
    let target: Vec<&str> = tokens[..tokens.len() - 1]
        .iter()
        .copied()
        .filter(|t| !NOISE.contains(t))
        .collect();
    (!target.is_empty()).then(|| Command::Light { target: target.join(" "), on })
}

/// Wörter für „zum Desktop“ (Win+D): Startseite, Startbildschirm, Desktop, Arbeitsfläche …
const HOME_WORDS: &[&str] = &[
    "startseite", "startbildschirm", "home", "homescreen", "hauptbildschirm", "desktop", "arbeitsflaeche",
    "schreibtisch",
];

const OPEN_VERBS: &[&str] = &["oeffne", "oeffnen", "oeffnet", "starte", "starten", "start", "launch", "open"];
const FILLERS: &[&str] = &["die", "den", "das", "dem", "app", "anwendung", "applikation", "programm", "bitte", "mal"];

/// „wechsle zu Firefox“ -> `Some("firefox")`. Verb (wechsle, gehe) plus zu/auf/zum und ein Name.
fn switch_window_name(tokens: &[&str]) -> Option<String> {
    const VERBS: &[&str] = &["wechsle", "wechseln", "gehe", "geh", "springe", "wechsel"];
    const PREPOSITIONS: &[&str] = &["zu", "zum", "zur", "auf"];
    let first = tokens.first()?;
    if !VERBS.contains(first) {
        return None;
    }
    let preposition = tokens.iter().position(|t| PREPOSITIONS.contains(t))?;
    let name: Vec<&str> = tokens[preposition + 1..]
        .iter()
        .copied()
        .filter(|t| !FILLERS.contains(t) && !matches!(*t, "fenster" | "programm"))
        .collect();
    // „gehe zum Desktop“ ist Win+D, kein Fenster namens Desktop.
    if name.len() == 1 && HOME_WORDS.contains(&name[0]) {
        return None;
    }
    (!name.is_empty()).then(|| name.join(" "))
}

/// „App schließen“ -> `Some(None)`, „Aimp schließen“ -> `Some(Some("aimp"))`, sonst `None`.
fn close_app_name(tokens: &[&str]) -> Option<Option<String>> {
    const CLOSE: &[&str] = &["schliessen", "schliesse", "schliess", "beende", "beenden", "schliesst"];
    if !tokens.iter().any(|t| CLOSE.contains(t)) {
        return None;
    }
    let name: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| !CLOSE.contains(t) && !FILLERS.contains(t))
        .collect();
    Some((!name.is_empty()).then(|| name.join(" ")))
}

/// „öffne die App Aimp“ oder „Aimp öffnen“ -> „aimp“.
fn open_app_name(tokens: &[&str]) -> Option<String> {
    let rest: &[&str] = if tokens.first().is_some_and(|t| OPEN_VERBS.contains(t)) {
        &tokens[1..]
    } else if tokens.len() > 1 && tokens.last().is_some_and(|t| OPEN_VERBS.contains(t)) {
        &tokens[..tokens.len() - 1]
    } else {
        return None;
    };
    let name: Vec<&str> = rest
        .iter()
        .copied()
        .skip_while(|t| FILLERS.contains(t))
        .collect();
    (!name.is_empty()).then(|| name.join(" "))
}

/// „Springe 3 Lieder vor“, „gehe zum letzten Lied“, „gehe zum Anfang der Playlist“.
fn music_jump(tokens: &[&str]) -> Option<Command> {
    const SONGS: &[&str] = &["lied", "lieder", "titel", "song", "songs", "track", "tracks"];
    const LISTS: &[&str] = &["playlist", "wiedergabeliste", "album"];
    let song = has(tokens, SONGS);
    if !song && !has(tokens, LISTS) {
        return None;
    }
    let forward = has(tokens, &["vor", "vorwaerts", "weiter", "voran"]);
    let backward = has(tokens, &["zurueck", "rueckwaerts"]);
    // „zum ersten Lied“, „zum Anfang der Playlist“; „zum 1. Lied“ nur ohne Richtungswort.
    if has(tokens, &["erste", "erstes", "ersten", "anfang", "beginn"])
        || (has(tokens, &["zum", "zur"]) && has(tokens, &["1"]) && !forward && !backward)
    {
        return Some(Command::MusicEdge { last: false });
    }
    if has(tokens, &["letzte", "letztes", "letzten", "ende", "schluss"]) {
        return Some(Command::MusicEdge { last: true });
    }
    if !song || forward == backward {
        return None;
    }
    let at = tokens.iter().position(|t| SONGS.contains(t))?;
    let count = if at > 0 { parse_number(tokens[at - 1]) } else { None }?;
    (1..=50).contains(&count).then_some(Command::MusicSkip { forward, count })
}

/// Zahl aus Ziffern oder deutschem Zahlwort (0 bis 99, auch „fünfundzwanzig“).
pub(crate) fn parse_number(token: &str) -> Option<u32> {
    if let Ok(n) = token.parse::<u32>() {
        return Some(n);
    }
    let unit = |w: &str| -> Option<u32> {
        Some(match w {
            "null" => 0,
            "ein" | "eine" | "einen" | "einem" | "einer" | "eins" => 1,
            "zwei" | "zwo" => 2,
            "drei" => 3,
            "vier" => 4,
            "fuenf" => 5,
            "sechs" => 6,
            "sieben" => 7,
            "acht" => 8,
            "neun" => 9,
            "zehn" => 10,
            "elf" => 11,
            "zwoelf" => 12,
            "dreizehn" => 13,
            "vierzehn" => 14,
            "fuenfzehn" => 15,
            "sechzehn" => 16,
            "siebzehn" => 17,
            "achtzehn" => 18,
            "neunzehn" => 19,
            "zwanzig" => 20,
            "dreissig" => 30,
            "vierzig" => 40,
            "fuenfzig" => 50,
            "sechzig" => 60,
            "siebzig" => 70,
            "achtzig" => 80,
            "neunzig" => 90,
            _ => return None,
        })
    };
    if let Some(n) = unit(token) {
        return Some(n);
    }
    let (ones, tens) = token.split_once("und")?;
    match (unit(ones)?, unit(tens)?) {
        (o @ 1..=9, t @ (20 | 30 | 40 | 50 | 60 | 70 | 80 | 90)) => Some(o + t),
        _ => None,
    }
}

fn timer_seconds(tokens: &[&str]) -> Option<u32> {
    let mut total = 0u32;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        if token == "viertelstunde" {
            total += 900;
        } else if matches!(token, "halbe" | "halben") && tokens.get(i + 1).is_some_and(|t| t.starts_with("stunde")) {
            total += 1800;
            i += 1;
        } else if let (Some(n), Some(unit)) = (parse_number(token), tokens.get(i + 1)) {
            let factor = if unit.starts_with("sekunde") {
                1
            } else if unit.starts_with("minute") {
                60
            } else if unit.starts_with("stunde") {
                3600
            } else {
                0
            };
            if factor > 0 {
                total += n * factor;
                i += 1;
            }
        }
        i += 1;
    }
    (total > 0).then_some(total)
}

/// „01:30:00“ (normalisiert „01 uhr 30 uhr 00“) als Stunden:Minuten:Sekunden, „01:30“ als Minuten:Sekunden,
/// oder in Worten („15 Sekunden“, „2 Minuten 30 Sekunden“). Gelesen wird nach dem Wort „countdown“.
fn countdown_seconds(tokens: &[&str]) -> Option<u32> {
    let start = tokens.iter().position(|t| t.starts_with("countdown"))? + 1;
    let rest = &tokens[start..];
    let mut numbers = Vec::new();
    let mut i = 0;
    while let Some(n) = rest.get(i).and_then(|t| parse_number(t)) {
        numbers.push(n);
        if rest.get(i + 1) == Some(&"uhr") && rest.get(i + 2).and_then(|t| parse_number(t)).is_some() {
            i += 2;
        } else {
            break;
        }
    }
    let clock = match numbers.as_slice() {
        [h, m, s] if rest.get(1) == Some(&"uhr") && *m < 60 && *s < 60 => Some(h * 3600 + m * 60 + s),
        [m, s] if rest.get(1) == Some(&"uhr") && *s < 60 => Some(m * 60 + s),
        _ => None,
    };
    clock.filter(|s| *s > 0).or_else(|| timer_seconds(rest))
}

/// „1:30:00“, „2:30“ oder „15 Sekunden“ für Meldungen.
pub fn countdown_text(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else if m > 0 {
        format!("{m}:{s:02}")
    } else {
        format!("{s} Sekunden")
    }
}

fn alarm_time(tokens: &[&str]) -> Option<(u8, u8)> {
    for (i, token) in tokens.iter().enumerate() {
        if *token == "halb" {
            let hour = parse_number(tokens.get(i + 1)?)?;
            if (1..=24).contains(&hour) {
                return Some((((hour + 23) % 24) as u8, 30));
            }
        }
        if let Some(hour) = parse_number(token) {
            if tokens.get(i + 1) == Some(&"uhr") {
                // „6 Uhr ein“ (stelle … ein) ist keine Minute.
                let minute = tokens
                    .get(i + 2)
                    .filter(|t| !matches!(**t, "ein" | "eine"))
                    .and_then(|t| parse_number(t))
                    .unwrap_or(0);
                if hour < 24 && minute < 60 {
                    return Some((hour as u8, minute as u8));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::DateSpec;

    // ---- Kalender-Termin und Anruf ----
    fn event(text: &str) -> Option<Command> {
        cmds(text).into_iter().next().filter(|c| matches!(c, Command::CalendarEvent { .. }))
    }

    #[test]
    fn calendar_event_with_tomorrow_time_and_duration() {
        assert_eq!(
            event("Neuer Termin morgen um 15 Uhr für eine Stunde Zahnarzt"),
            Some(Command::CalendarEvent {
                title: "Zahnarzt".into(), date: DateSpec::Tomorrow, hour: 15, minute: 0,
                duration_min: 60, app: None
            })
        );
    }

    #[test]
    fn calendar_event_with_weekday_half_hour_and_minutes() {
        assert_eq!(
            event("Termin am Montag um halb vier für 90 Minuten Besprechung mit Müller"),
            Some(Command::CalendarEvent {
                title: "Besprechung mit Müller".into(), date: DateSpec::Weekday(2), hour: 15, minute: 30,
                duration_min: 90, app: None
            })
        );
        // Stunden 1 bis 6 ohne „morgens/nachts“ sind nachmittags gemeint, „morgens“ bleibt.
        assert_eq!(
            event("Termin Montag um drei Uhr nachmittags").map(|c| match c {
                Command::CalendarEvent { hour, .. } => hour,
                _ => 0,
            }),
            Some(15)
        );
        assert_eq!(
            event("Termin Montag um sechs Uhr morgens").map(|c| match c {
                Command::CalendarEvent { hour, .. } => hour,
                _ => 0,
            }),
            Some(6)
        );
    }

    #[test]
    fn calendar_event_with_date_digits_and_ordinals() {
        let date = |t: &str| match event(t) {
            Some(Command::CalendarEvent { date, .. }) => Some(date),
            _ => None,
        };
        assert_eq!(date("Termin am 3. Januar um 9:30 Uhr"), Some(DateSpec::Date { day: 3, month: 1 }));
        assert_eq!(date("Termin am dritten Januar um 9 Uhr"), Some(DateSpec::Date { day: 3, month: 1 }));
        assert_eq!(date("Termin am zwanzigsten März um 9 Uhr"), Some(DateSpec::Date { day: 20, month: 3 }));
        assert_eq!(date("Termin am 1. Dezember um 9 Uhr"), Some(DateSpec::Date { day: 1, month: 12 }));
        assert_eq!(date("Termin übermorgen um 9 Uhr"), Some(DateSpec::DayAfterTomorrow));
        assert_eq!(date("Termin heute um 18 Uhr"), Some(DateSpec::Today));
        assert_eq!(date("Termin um 18 Uhr"), Some(DateSpec::None));
    }

    #[test]
    fn calendar_event_defaults_and_app() {
        match event("Neuer Termin in A-Kalender morgen um 8 Uhr Arzt") {
            Some(Command::CalendarEvent { title, duration_min, hour, app, .. }) => {
                assert_eq!((title.as_str(), duration_min, hour), ("Arzt", 60, 8));
                assert_eq!(app.as_deref(), Some("a kalender"));
            }
            other => panic!("{other:?}"),
        }
        match event("Termin morgen um 8 Uhr") {
            Some(Command::CalendarEvent { title, .. }) => assert_eq!(title, "Termin"),
            other => panic!("{other:?}"),
        }
        // Ohne Uhrzeit ist es kein vollständiger Termin.
        assert!(event("Neuer Termin morgen Zahnarzt").is_none());
    }

    #[test]
    fn explicit_title_keyword_sets_the_title() {
        let title = |t: &str| match event(t) {
            Some(Command::CalendarEvent { title, .. }) => title,
            other => panic!("{other:?}"),
        };
        assert_eq!(title("Neuer Termin morgen um 15 Uhr Titel Zahnarzt bei Müller"), "Zahnarzt bei Müller");
        assert_eq!(title("Neuer Termin Betreff ist Projektbesprechung morgen um 9 Uhr"), "Projektbesprechung");
        assert_eq!(title("Termin am Montag um 10 Uhr für eine Stunde Titel: Die Besprechung"), "Die Besprechung");
    }

    #[test]
    fn calendar_event_understands_more_clock_forms() {
        let at = |t: &str| match event(t) {
            Some(Command::CalendarEvent { hour, minute, .. }) => (hour, minute),
            other => panic!("{other:?}"),
        };
        assert_eq!(at("Termin morgen um Viertel nach drei"), (15, 15));
        assert_eq!(at("Termin morgen um Viertel vor acht abends"), (19, 45));
        assert_eq!(at("Termin morgen um zehn vor neun morgens"), (8, 50));
    }

    #[test]
    fn finish_commands_need_the_word_termin() {
        assert_eq!(cmds("Termin speichern"), vec![Command::CalendarSave]);
        assert_eq!(cmds("Speichere den Termin"), vec![Command::CalendarSave]);
        assert_eq!(cmds("Termin verwerfen"), vec![Command::CalendarCancel]);
        assert_eq!(cmds("Termin abbrechen"), vec![Command::CalendarCancel]);
        // Ohne „Termin“ bleibt es die Taste (Windows: Strg+S, Esc).
        assert!(matches!(cmds("speichern").as_slice(), [Command::Keys { .. }]));
        assert!(matches!(cmds("abbrechen").as_slice(), [Command::Keys { .. }]));
        assert!(matches!(cmds("verwerfen").as_slice(), [Command::Keys { .. }]));
    }

    #[test]
    fn calendar_event_from_to_and_start_duration() {
        let ev = |t: &str| match event(t) {
            Some(Command::CalendarEvent { title, date, hour, minute, duration_min, .. }) => {
                (title, date, hour, minute, duration_min)
            }
            other => panic!("{t}: {other:?}"),
        };
        assert_eq!(
            ev("Neuer Termin am 17. Dezember von 14:30 Uhr bis 15:45 Uhr Zahnarzt"),
            ("Zahnarzt".to_string(), DateSpec::Date { day: 17, month: 12 }, 14, 30, 75)
        );
        assert_eq!(
            ev("Neuer Termin morgen von 9 bis 11 Uhr Besprechung"),
            ("Besprechung".to_string(), DateSpec::Tomorrow, 9, 0, 120)
        );
        assert_eq!(
            ev("Stelle neuen Termin am 3.1. ein, Start 15:30 Uhr, Dauer 2 Stunden"),
            ("Termin".to_string(), DateSpec::Date { day: 3, month: 1 }, 15, 30, 120)
        );
        assert_eq!(
            ev("Termin am 17.12.2026 Start 8 Uhr Dauer 45 Minuten Titel Arzt"),
            ("Arzt".to_string(), DateSpec::Date { day: 17, month: 12 }, 8, 0, 45)
        );
        assert_eq!(ev("Termin heute von 22 bis 1 Uhr Nachtschicht").4, 180);
        let afternoon = ev("Termin morgen von 3 bis 5 Uhr");
        assert_eq!((afternoon.2, afternoon.4), (15, 120));
        assert_eq!(ev("Termin morgen um 9 Uhr Dauer eine halbe Stunde").4, 30);
        // Mit Jahr im Datum und Titel nach dem Stichwort.
        assert_eq!(
            ev("Neuer Termin am 20. März 2027 von 10 bis 12 Uhr Titel Projekt bis Freitag").0,
            "Projekt bis Freitag"
        );
    }

    fn cal_search(text: &str) -> (String, bool, Option<String>) {
        match cmds(text).as_slice() {
            [Command::CalendarSearch { query, read_aloud, app }] => (query.clone(), *read_aloud, app.clone()),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn calendar_search_shows_only() {
        let plain = |q: &str| (q.to_string(), false, None);
        assert_eq!(cal_search("Suche im Kalender nach Zahnarzt"), plain("Zahnarzt"));
        assert_eq!(cal_search("Suche im Kalender Zahnarzt"), plain("Zahnarzt"));
        assert_eq!(cal_search("Kalender durchsuchen nach Hans Müller"), plain("Hans Müller"));
        assert_eq!(cal_search("Durchsuche den Kalender nach Geburtstag"), plain("Geburtstag"));
        assert_eq!(cal_search("Suche Zahnarzt im Kalender"), plain("Zahnarzt"));
        assert_eq!(cal_search("Suche in A-Kalender nach Zahnarzt").2, Some("a kalender".into()));
        assert_eq!(cal_search("Öffne den Kalender und suche nach Zahnarzt"), plain("Zahnarzt"));
    }

    #[test]
    fn calendar_search_reads_aloud_on_request() {
        let read = |q: &str| (q.to_string(), true, None);
        assert_eq!(cal_search("Öffne den Kalender und suche nach Zahnarzt und nenne mir die Ergebnisse"), read("Zahnarzt"));
        assert_eq!(cal_search("Suche im Kalender nach Zahnarzt und lies sie vor"), read("Zahnarzt"));
        assert_eq!(cal_search("Suche im Kalender nach Zahnarzt und sag mir die Ergebnisse"), read("Zahnarzt"));
        assert_eq!(cal_search("Suche im Kalender nach Hans Müller nenne mir die Treffer"), read("Hans Müller"));
    }

    #[test]
    fn calendar_search_needs_calendar_and_query() {
        assert!(!matches!(cmds("Suche nach Zahnarzt").as_slice(), [Command::CalendarSearch { .. }]));
        assert!(!matches!(cmds("Suche im Kalender").as_slice(), [Command::CalendarSearch { .. }]));
        assert!(!matches!(cmds("Öffne Kalender").as_slice(), [Command::CalendarSearch { .. }]));
    }

    #[test]
    fn stop_speech_phrases() {
        for text in [
            "Sprachausgabe stoppen",
            "Stopp Sprachausgabe",
            "Vorlesen stoppen",
            "Hör auf zu lesen",
            "Hör auf vorzulesen",
            "Hör auf zu reden",
            "Sei still",
        ] {
            assert_eq!(cmds(text), vec![Command::StopSpeech], "{text}");
        }
        // Ohne das Wort für die Sprachausgabe bleibt „Stopp“ ein Medien-Befehl.
        assert_eq!(cmds("Stopp"), vec![Command::MusicPause]);
    }

    #[test]
    fn create_appointment_in_calendar_with_title() {
        match cmds("Erstelle einen Termin im Kalender am 24.12.2026 um 15:30 Uhr mit Titel Zahnarzt").as_slice() {
            [Command::CalendarEvent { title, date, hour, minute, .. }] => {
                assert_eq!(title, "Zahnarzt");
                assert_eq!(*date, DateSpec::Date { day: 24, month: 12 });
                assert_eq!((*hour, *minute), (15, 30));
            }
            other => panic!("{other:?}"),
        }
        match cmds("Erstelle einen Termin im Kalender morgen um 9:15 mit Titel Arzt Müller").as_slice() {
            [Command::CalendarEvent { title, date, hour, minute, .. }] => {
                assert_eq!(title, "Arzt Müller");
                assert_eq!(*date, DateSpec::Tomorrow);
                assert_eq!((*hour, *minute), (9, 15));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn calendar_day_questions() {
        let day = |t: &str| match cmds(t).as_slice() {
            [Command::CalendarDay { date }] => *date,
            other => panic!("{t}: {other:?}"),
        };
        assert_eq!(day("Welche Termine habe ich morgen im Kalender"), DateSpec::Tomorrow);
        assert_eq!(day("Welche Termine habe ich übermorgen"), DateSpec::DayAfterTomorrow);
        assert_eq!(day("Welche Termine habe ich heute"), DateSpec::Today);
        assert_eq!(day("Welche Termine habe ich am 24.12.2026 im Kalender"), DateSpec::Date { day: 24, month: 12 });
        assert_eq!(day("Welche Termine habe ich am 3. Januar"), DateSpec::Date { day: 3, month: 1 });
        assert_eq!(day("Was steht am Montag im Kalender"), DateSpec::Weekday(2));
        // Ein neuer Termin mit Uhrzeit bleibt ein neuer Termin.
        assert!(matches!(cmds("Neuer Termin morgen um 15 Uhr Zahnarzt").as_slice(), [Command::CalendarEvent { .. }]));
    }

    #[test]
    fn open_calendar_uses_the_default_app() {
        assert_eq!(cmds("Öffne Kalender"), vec![Command::CalendarOpen]);
        assert_eq!(cmds("Kalender öffnen"), vec![Command::CalendarOpen]);
        assert_eq!(cmds("Öffne A-Kalender"), vec![Command::OpenApp("a kalender".into())]);
    }

    #[test]
    fn call_commands() {
        let call = |t: &str| cmds(t);
        assert_eq!(call("Rufe Kontakt Anna Müller an"), vec![Command::Call("Anna Müller".into())]);
        assert_eq!(call("Rufe Anna an"), vec![Command::Call("Anna".into())]);
        assert_eq!(call("Ruf Papa an"), vec![Command::Call("Papa".into())]);
        assert_eq!(call("Anna anrufen"), vec![Command::Call("Anna".into())]);
        assert_eq!(call("Rufe den Kontakt Hans Meier an"), vec![Command::Call("Hans Meier".into())]);
        assert_eq!(call("Nummer 2"), vec![Command::CallChoice(2)]);
        assert_eq!(call("Nummer zwei anrufen"), vec![Command::CallChoice(2)]);
        assert_eq!(call("Die erste Nummer"), vec![Command::CallChoice(1)]);
        assert_eq!(call("Rufe die Nummer 1 an"), vec![Command::CallChoice(1)]);
    }
    use Command::*;

    fn cmds(text: &str) -> Vec<Command> {
        parse_commands(text).commands
    }

    fn key(text: &str) -> Option<(KeyCombo, String)> {
        match cmds(text).as_slice() {
            [Command::Keys { combo, label }] => Some((*combo, label.clone())),
            _ => None,
        }
    }

    #[test]
    fn fixed_key_phrases() {
        assert_eq!(key("Enter"), Some((KeyCombo::key(Key::Enter), "Enter".into())));
        assert_eq!(key("bestätigen").unwrap().0, KeyCombo::key(Key::Enter));
        assert_eq!(key("kopieren").unwrap().0, KeyCombo::ctrl(Key::Letter('c')));
        assert_eq!(key("einfügen").unwrap().0, KeyCombo::ctrl(Key::Letter('v')));
        assert_eq!(key("füge das ein").unwrap().0, KeyCombo::ctrl(Key::Letter('v')));
        assert_eq!(key("ausschneiden").unwrap().0, KeyCombo::ctrl(Key::Letter('x')));
        assert_eq!(key("alles markieren").unwrap().0, KeyCombo::ctrl(Key::Letter('a')));
        assert_eq!(key("markiere alles").unwrap().0, KeyCombo::ctrl(Key::Letter('a')));
        assert_eq!(key("rückgängig").unwrap().0, KeyCombo::ctrl(Key::Letter('z')));
        assert_eq!(key("speichern").unwrap().0, KeyCombo::ctrl(Key::Letter('s')));
        assert_eq!(key("Escape").unwrap().0, KeyCombo::key(Key::Escape));
        assert_eq!(key("abbrechen").unwrap().0, KeyCombo::key(Key::Escape));
        assert_eq!(key("Seite neu laden").unwrap().0, KeyCombo::key(Key::F(5)));
        assert_eq!(key("zur Adressleiste").unwrap().0, KeyCombo::ctrl(Key::Letter('l')));
    }

    #[test]
    fn tabs_and_arrows() {
        assert_eq!(key("nächster Tab").unwrap().0, KeyCombo::ctrl(Key::Tab));
        assert_eq!(key("nächster Reiter").unwrap().0, KeyCombo::ctrl(Key::Tab));
        assert_eq!(key("vorheriger Tab").unwrap().0, KeyCombo::new(true, true, false, Key::Tab));
        assert_eq!(key("Tab drei").unwrap().0, KeyCombo::ctrl(Key::Digit(3)));
        assert_eq!(key("Tab 5").unwrap().0, KeyCombo::ctrl(Key::Digit(5)));
        assert_eq!(key("neuer Tab").unwrap().0, KeyCombo::ctrl(Key::Letter('t')));
        assert_eq!(key("Tab schließen").unwrap().0, KeyCombo::ctrl(Key::Letter('w')));
        assert_eq!(key("Tab Taste").unwrap().0, KeyCombo::key(Key::Tab));
        assert_eq!(key("Pfeil runter").unwrap().0, KeyCombo::key(Key::Down));
        assert_eq!(key("Pfeil links").unwrap().0, KeyCombo::key(Key::Left));
        assert_eq!(key("Seite runter").unwrap().0, KeyCombo::key(Key::PageDown));
        assert_eq!(key("Seite hoch").unwrap().0, KeyCombo::key(Key::PageUp));
    }

    #[test]
    fn spoken_combinations_and_press_verb() {
        assert_eq!(key("Strg C"), Some((KeyCombo::ctrl(Key::Letter('c')), "Strg+C".into())));
        assert_eq!(key("Strg+V").unwrap().0, KeyCombo::ctrl(Key::Letter('v')));
        assert_eq!(key("Strg Umschalt T").unwrap().0, KeyCombo::new(true, true, false, Key::Letter('t')));
        assert_eq!(key("Alt Pfeil links").unwrap().0, KeyCombo::new(false, false, true, Key::Left));
        assert_eq!(key("drücke Enter").unwrap().0, KeyCombo::key(Key::Enter));
        assert_eq!(key("drücke F5").unwrap().0, KeyCombo::key(Key::F(5)));
        assert_eq!(cmds("drücke Equalizer"), vec![CustomKeys("equalizer".into())]);
    }

    #[test]
    fn existing_words_keep_their_meaning() {
        assert_eq!(cmds("nächstes Fenster"), vec![NextWindow]);
        assert_eq!(cmds("nächstes Lied"), vec![MusicNext]);
        assert_eq!(cmds("zurück"), vec![Back]);
        assert_eq!(cmds("Timer abbrechen"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("Firefox schließen"), vec![CloseApp(Some("firefox".into()))]);
        assert_eq!(cmds("öffne Rechner"), vec![OpenApp("rechner".into())]);
    }

    #[test]
    fn scrolling() {
        assert_eq!(cmds("scrolle nach unten"), vec![Scroll { down: true, amount: ScrollAmount::Normal }]);
        assert_eq!(cmds("scrolle nach oben"), vec![Scroll { down: false, amount: ScrollAmount::Normal }]);
        assert_eq!(cmds("scroll runter"), vec![Scroll { down: true, amount: ScrollAmount::Normal }]);
        assert_eq!(cmds("scrolle ganz nach oben"), vec![Scroll { down: false, amount: ScrollAmount::Edge }]);
        assert_eq!(cmds("scrolle etwas nach unten"), vec![Scroll { down: true, amount: ScrollAmount::Small }]);
        assert_eq!(cmds("scrolle weit nach unten"), vec![Scroll { down: true, amount: ScrollAmount::Large }]);
        assert_eq!(cmds("scrolle"), vec![Scroll { down: true, amount: ScrollAmount::Normal }]);
    }

    fn search(query: &str, browser: Option<&str>) -> Command {
        Search { query: query.into(), browser: browser.map(Into::into) }
    }

    #[test]
    fn searching() {
        assert_eq!(cmds("suche in Firefox nach Wetter in Berlin"), vec![search("Wetter in Berlin", Some("firefox"))]);
        assert_eq!(cmds("Suche nach Äpfeln und Birnen"), vec![search("Äpfeln und Birnen", None)]);
        assert_eq!(cmds("suche im Internet nach Katzen."), vec![search("Katzen", None)]);
        assert_eq!(cmds("suche bei Chrome nach Größe von Hunden"), vec![search("Größe von Hunden", Some("chrome"))]);
        assert_eq!(cmds("suche nach Katzen in Firefox"), vec![search("Katzen", Some("firefox"))]);
        assert_eq!(
            cmds("öffne Rechner und suche nach Katzen"),
            vec![OpenApp("rechner".into()), search("Katzen", None)]
        );
        assert!(cmds("suche in Firefox nach").is_empty(), "ohne Suchbegriff kein Befehl");
        assert_eq!(cmds("suche Wetter morgen"), vec![search("Wetter morgen", None)]);
    }

    fn auth_cfg(phrase: &str) -> RouteConfig {
        RouteConfig {
            commands_enabled: true,
            keyword_enabled: true,
            keywords: kw(&["Computer"]),
            devices: vec!["Stehlampe".to_string(), "Flur".to_string()],
            auth_phrase: (!phrase.is_empty()).then(|| phrase.to_string()),
        }
    }

    fn routed(text: &str, forced: bool, phrase: &str) -> Route {
        route(text, forced, &auth_cfg(phrase))
    }

    #[test]
    fn the_authorization_phrase_marks_light_commands_as_authorized() {
        let ok = vec![LightAuthorized { target: "stehlampe".into(), on: true }];
        assert_eq!(routed("Computer Sesam öffne dich Stehlampe an", false, "Sesam öffne dich"), Route::Commands(ok.clone()));
        assert_eq!(routed("Sesam öffne dich Stehlampe an", true, "Sesam öffne dich"), Route::Commands(ok.clone()));
        // Zehn als Wort oder Ziffer, Satzzeichen und Groß-/Kleinschreibung egal.
        assert_eq!(routed("Computer, Sesam, öffne dich. Stehlampe an", false, "Sesam öffne dich"), Route::Commands(ok.clone()));
        assert_eq!(routed("sesam öffne dich, dann Stehlampe an", true, "Sesam öffne dich"), Route::Commands(ok.clone()));
        // Die Phrase darf auch hinter dem Befehl stehen.
        assert_eq!(routed("Stehlampe an Sesam öffne dich", true, "Sesam öffne dich"), Route::Commands(ok.clone()));
        // Andere Befehle im selben Satz bleiben normal.
        assert_eq!(
            routed("Sesam öffne dich Stehlampe an und leiser", true, "Sesam öffne dich"),
            Route::Commands(vec![LightAuthorized { target: "stehlampe".into(), on: true }, VolumeDown])
        );
    }

    #[test]
    fn without_the_phrase_lights_stay_unauthorized() {
        let plain = vec![Light { target: "stehlampe".into(), on: true }];
        assert_eq!(routed("Computer Stehlampe an", false, "Sesam öffne dich"), Route::Commands(plain.clone()));
        assert_eq!(routed("Stehlampe an", true, "Sesam öffne dich"), Route::Commands(plain.clone()));
        // Falsche Zahl oder unvollständige Phrase gelten nicht.
        assert_eq!(routed("Sesam zu Stehlampe an", true, "Sesam öffne dich"), Route::Commands(vec![Light { target: "sesam zu stehlampe".into(), on: true }]));
        assert_eq!(routed("Stufe 7 Stehlampe an", true, "Sesam öffne dich"), Route::Commands(vec![Light { target: "stufe 7 stehlampe".into(), on: true }]));
        // Ohne eingestellte Phrase gibt es nie eine Freigabe, auch wenn jemand „Freigabe“ sagt.
        assert_eq!(routed("Hokus Pokus Stehlampe an", true, ""), Route::Commands(vec![Light { target: "hokus pokus stehlampe".into(), on: true }]));
    }

    #[test]
    fn the_phrase_alone_is_not_a_command_and_does_not_leak_into_dictation() {
        assert_eq!(routed("Sesam öffne dich", true, "Sesam öffne dich"), Route::NotUnderstood("Sesam öffne dich".into()));
        // Ohne Befehlsmodus und ohne Schlüsselwort bleibt alles Diktat.
        assert_eq!(routed("Sesam öffne dich Stehlampe an", false, "Sesam öffne dich"), Route::Dictation);
    }

    #[test]
    fn desktop_synonyms_mean_win_d() {
        for text in [
            "gehe zum Desktop",
            "gehe zum Startbildschirm",
            "Desktop aufrufen",
            "zeige den Desktop",
            "Desktop anzeigen",
            "öffne den Desktop",
            "zur Arbeitsfläche",
            "Startseite",
        ] {
            assert_eq!(cmds(text), vec![Home], "{text}");
        }
        assert_eq!(cmds("wechsle zu Home Assistant"), vec![SwitchWindow("home assistant".into())]);
        assert_eq!(cmds("wechsle zu Firefox"), vec![SwitchWindow("firefox".into())]);
    }

    #[test]
    fn start_menu_and_its_search() {
        assert_eq!(cmds("Startmenü"), vec![StartMenu]);
        assert_eq!(cmds("öffne das Startmenü"), vec![StartMenu]);
        assert_eq!(cmds("Start Menü öffnen"), vec![StartMenu]);
        assert_eq!(cmds("suche im Startmenü nach Rechner"), vec![StartSearch("Rechner".into())]);
        assert_eq!(cmds("Suche im Start Menü nach Äpfeln und Birnen"), vec![StartSearch("Äpfeln und Birnen".into())]);
        assert_eq!(cmds("suche im Startmenü Notepad"), vec![StartSearch("Notepad".into())]);
        assert_eq!(cmds("suche in Firefox nach Katzen"), vec![search("Katzen", Some("firefox"))]);
        assert!(!supported_on_android(&StartMenu));
        assert!(!supported_on_android(&StartSearch("x".into())));
        assert_eq!(StartSearch("Rechner".into()).describe(None), "Startmenü: Rechner");
    }

    #[test]
    fn music_jumps() {
        let skip = |forward, count| vec![MusicSkip { forward, count }];
        assert_eq!(cmds("springe 3 Lieder vor"), skip(true, 3));
        assert_eq!(cmds("springe drei Lieder zurück"), skip(false, 3));
        assert_eq!(cmds("gehe zwei Lieder vor"), skip(true, 2));
        assert_eq!(cmds("gehe 5 Lieder zurück"), skip(false, 5));
        assert_eq!(cmds("gehe ein Lied vor"), skip(true, 1));
        assert_eq!(cmds("springe 2 Titel weiter"), skip(true, 2));
        assert_eq!(cmds("gehe 4 Songs zurück"), skip(false, 4));
        let first = vec![MusicEdge { last: false }];
        let last = vec![MusicEdge { last: true }];
        for t in ["gehe zum ersten Lied", "gehe zum 1. Lied", "springe zum ersten Lied", "gehe zum Anfang der Playlist", "gehe zum Anfang der Wiedergabeliste", "springe zum Anfang der Playlist"] {
            assert_eq!(cmds(t), first, "{t}");
        }
        for t in ["gehe zum letzten Lied", "springe zum letzten Lied", "gehe zum Ende der Playlist", "springe zum Ende der Wiedergabeliste"] {
            assert_eq!(cmds(t), last, "{t}");
        }
        // Bestehende Befehle bleiben.
        assert_eq!(cmds("vorheriges Lied"), vec![MusicPrevious]);
        assert_eq!(cmds("nächstes Lied"), vec![MusicNext]);
        assert_eq!(cmds("scrolle zum Anfang"), vec![Scroll { down: false, amount: ScrollAmount::Edge }]);
        assert_eq!(cmds("scrolle zum Ende"), vec![Scroll { down: true, amount: ScrollAmount::Edge }]);
        assert_eq!(MusicSkip { forward: true, count: 3 }.describe(None), "3 Lieder vor");
        assert_eq!(MusicSkip { forward: false, count: 1 }.describe(None), "1 Lied zurück");
        assert_eq!(MusicEdge { last: false }.describe(None), "Erstes Lied");
        assert_eq!(MusicEdge { last: true }.describe(None), "Letztes Lied");
        assert!(supported_on_android(&MusicEdge { last: true }));
    }

    #[test]
    fn music_key_plan() {
        // So viele Tastendrücke wie Lieder, vorwärts wie zurück (AIMP geht sofort ein Lied zurück).
        assert_eq!(MusicSkip { forward: true, count: 3 }.music_plan(), Some((true, 3)));
        assert_eq!(MusicSkip { forward: false, count: 3 }.music_plan(), Some((false, 3)));
        // „Zum ersten/letzten Lied“ läuft über die Wiedergabeliste, nicht über Tasten.
        assert_eq!(MusicEdge { last: true }.music_plan(), None);
        assert_eq!(MusicNext.music_plan(), None);
    }

    #[test]
    fn scroll_to_edges_and_by_pages() {
        let up_edge = vec![Scroll { down: false, amount: ScrollAmount::Edge }];
        let down_edge = vec![Scroll { down: true, amount: ScrollAmount::Edge }];
        for t in ["scrolle zum Anfang", "scrolle an den Anfang", "scrolle zum Seitenanfang", "scrolle ganz nach oben", "scrolle zum Beginn"] {
            assert_eq!(cmds(t), up_edge, "{t}");
        }
        for t in ["scrolle zum Ende", "scrolle ans Ende", "scrolle zum Seitenende", "scrolle ganz nach unten", "scrolle bis zum Ende"] {
            assert_eq!(cmds(t), down_edge, "{t}");
        }
        let pages = |down, pages| vec![ScrollPages { down, pages }];
        assert_eq!(cmds("scrolle 3 Seiten nach unten"), pages(true, 3));
        assert_eq!(cmds("scrolle drei Seiten nach oben"), pages(false, 3));
        assert_eq!(cmds("scrolle eine Seite nach unten"), pages(true, 1));
        assert_eq!(cmds("scrolle 2 Seiten runter"), pages(true, 2));
        assert_eq!(cmds("scrolle zehn Seiten hoch"), pages(false, 10));
        assert_eq!(cmds("scrolle eine Seite zurück"), pages(false, 1));
        assert_eq!(cmds("scrolle nach unten"), vec![Scroll { down: true, amount: ScrollAmount::Normal }]);
        assert_eq!(ScrollPages { down: true, pages: 3 }.describe(None), "3 Seiten nach unten");
        assert_eq!(ScrollPages { down: false, pages: 1 }.describe(None), "1 Seite nach oben");
        assert!(supported_on_android(&ScrollPages { down: true, pages: 2 }));
    }

    #[test]
    fn volume_set_to_target() {
        for (t, p) in [("setze die Lautstärke auf 79%", 79), ("Lautstärke auf 50 Prozent", 50), ("stelle den Ton auf 30 Prozent", 30), ("Lautstärke auf 5%", 5), ("setze die Lautstärke auf neunundsiebzig Prozent", 79), ("Lautstärke 79 Prozent", 79), ("Ton 40%", 40), ("setze Lautstärke 65", 65), ("stelle die Lautstärke auf 12% ein", 12), ("Lautstärke einstellen auf 90 Prozent", 90), ("Lautstärke 99", 99), ("Lautstärke auf 1 Prozent", 1)] {
            assert_eq!(cmds(t), vec![VolumeSet { percent: p }], "{t}");
        }
        assert_eq!(cmds("Lautstärke auf 100 Prozent"), vec![VolumeMax]);
        assert_eq!(cmds("Lautstärke auf Null"), vec![Mute]);
        assert_eq!(cmds("Lautstärke auf 0 Prozent"), vec![Mute]);
        assert_eq!(cmds("Lautstärke um 10 Prozent erhöhen"), vec![VolumeBy { percent: 10 }]);
        assert_eq!(VolumeSet { percent: 79 }.describe(None), "Lautstärke 79 %");
    }

    #[test]
    fn volume_by_percent() {
        let by = |p| VolumeBy { percent: p };
        for t in ["Lautstärke um 10 Prozent erhöhen", "Lautstärke erhöhen um 10%", "Ton 10 Prozent lauter", "10% lauter", "Ton lauter um 10 Prozent", "Lautstärke um zehn Prozent erhöhen", "Lautstärke um 10% erhöhen", "Ton um 10% lauter stellen", "Ton um 10 Prozent lauter stellen"] {
            assert_eq!(cmds(t), vec![by(10)], "{t}");
        }
        for t in ["Lautstärke um 20 Prozent senken", "Lautstärke senken um 20%", "Ton 20 Prozent leiser", "20% leiser", "Lautstärke um 20 Prozent verringern", "Ton um 20% leiser stellen"] {
            assert_eq!(cmds(t), vec![by(-20)], "{t}");
        }
        for t in ["Lautstärke auf Maximum", "Lautstärke auf maximal", "Ton auf Maximum", "Lautstärke auf 100 Prozent", "Lautstärke auf voll", "Lautstärke maximal"] {
            assert_eq!(cmds(t), vec![VolumeMax], "{t}");
        }
        assert_eq!(VolumeMax.describe(None), "Lautstärke maximal");
        assert_eq!(cmds("lauter"), vec![VolumeUp]);
        assert_eq!(cmds("Lautstärke runter"), vec![VolumeDown]);
        assert_eq!(cmds("Lautstärke auf Null"), vec![Mute]);
        assert_eq!(VolumeBy { percent: 10 }.describe(None), "Lauter um 10 %");
        assert_eq!(VolumeBy { percent: -20 }.describe(None), "Leiser um 20 %");
    }

    #[test]
    fn mute_and_unmute() {
        for t in ["Lautstärke auf Null", "Lautstärke auf 0", "Ton stummschalten", "alles stumm schalten", "stumm", "Ton aus", "Ton ausschalten", "stummschalten"] {
            assert_eq!(cmds(t), vec![Mute], "{t}");
        }
        for t in ["Lautstärke auf vorherigen Wert", "Lautstärke wiederherstellen", "Ton einschalten", "Ton an", "Stummschaltung aufheben", "Stummschaltung aus", "Ton wieder einschalten"] {
            assert_eq!(cmds(t), vec![Unmute], "{t}");
        }
        assert_eq!(cmds("lauter"), vec![VolumeUp]);
        assert_eq!(cmds("Wecker aus"), vec![AlarmStop { delete: false }]);
        assert!(Mute.describe(None).contains("stumm"));
    }

    #[test]
    fn self_destruct_parsing_and_authorization() {
        let sd = |seconds, authorized| SelfDestruct { seconds, authorized };
        let phrase = "Sesam öffne dich";
        let go = |t: &str| routed(t, true, phrase);
        assert_eq!(cmds("Selbstzerstörungssequenz initiieren, Countdown 01:30:00"), vec![sd(5400, false)]);
        assert_eq!(cmds("Selbstzerstörungssequenz initiieren Countdown 00:00:15"), vec![sd(15, false)]);
        assert_eq!(cmds("Selbstzerstörungssequenz initiieren, Countdown 15 Sekunden"), vec![sd(15, false)]);
        assert_eq!(cmds("Selbstzerstörungssequenz initiieren Countdown 2 Minuten 30 Sekunden"), vec![sd(150, false)]);
        assert_eq!(cmds("Selbstzerstörungssequenz initiieren Countdown 01:30"), vec![sd(90, false)]);
        assert_eq!(cmds("Selbstzerstörungssequenz abbrechen"), vec![SelfDestructCancel { authorized: false }]);
        assert_eq!(cmds("Selbstzerstörung abbrechen"), vec![SelfDestructCancel { authorized: false }]);
        assert!(cmds("Selbstzerstörungssequenz initiieren").is_empty());
        assert_eq!(go("Sesam öffne dich Selbstzerstörungssequenz initiieren Countdown 15 Sekunden"), Route::Commands(vec![sd(15, true)]));
        assert_eq!(go("Selbstzerstörung abbrechen Sesam öffne dich"), Route::Commands(vec![SelfDestructCancel { authorized: true }]));
        assert_eq!(go("Selbstzerstörung abbrechen"), Route::Commands(vec![SelfDestructCancel { authorized: false }]));
        assert!(supported_on_android(&sd(15, true)));
    }

    #[test]
    fn switching_all_alarms_on_and_off() {
        let off = |t| AlarmSwitch { on: false, time: t, days: vec![] };
        let on = |t| AlarmSwitch { on: true, time: t, days: vec![] };
        assert_eq!(cmds("alle Wecker abschalten"), vec![off(None)]);
        assert_eq!(cmds("schalte alle Wecker aus"), vec![off(None)]);
        assert_eq!(cmds("alle Wecker deaktivieren"), vec![off(None)]);
        assert_eq!(cmds("deaktiviere alle Wecker"), vec![off(None)]);
        assert_eq!(cmds("alle Wecker ausschalten"), vec![off(None)]);
        assert_eq!(cmds("alle Wecker aktivieren"), vec![on(None)]);
        assert_eq!(cmds("aktiviere alle Wecker"), vec![on(None)]);
        assert_eq!(cmds("alle Wecker einschalten"), vec![on(None)]);
        assert_eq!(cmds("schalte alle Wecker ein"), vec![on(None)]);
        // Mit Uhrzeit.
        assert_eq!(cmds("alle Wecker um 7:30 deaktivieren"), vec![off(Some((7, 30)))]);
        assert_eq!(cmds("alle Wecker um 7 Uhr 30 ausschalten"), vec![off(Some((7, 30)))]);
        assert_eq!(cmds("alle Wecker um sechs Uhr aktivieren"), vec![on(Some((6, 0)))]);
        assert_eq!(cmds("alle Wecker um 6:15 einschalten"), vec![on(Some((6, 15)))]);
        assert_eq!(cmds("aktiviere alle Wecker um halb acht"), vec![on(Some((7, 30)))]);
        // Nichts davon löscht oder ändert bestehende Befehle.
        assert_eq!(cmds("alle Wecker löschen"), vec![AlarmDeleteAll]);
        assert_eq!(cmds("Wecker aus"), vec![AlarmStop { delete: false }]);
        assert_eq!(cmds("Wecker auf 7:30"), vec![Alarm { hour: 7, minute: 30 }]);
        assert!(supported_on_android(&off(None)));
        assert_eq!(off(Some((7, 30))).describe(None), "Alle Wecker um 07:30 ausgeschaltet");
        assert_eq!(on(None).describe(None), "Alle Wecker eingeschaltet");
    }

    #[test]
    fn deleting_all_timers_and_alarms() {
        assert_eq!(cmds("alle Wecker löschen"), vec![AlarmDeleteAll]);
        assert_eq!(cmds("lösche alle Wecker"), vec![AlarmDeleteAll]);
        assert_eq!(cmds("alle Timer löschen"), vec![TimerDeleteAll]);
        assert_eq!(cmds("alle Timer und alle Wecker löschen"), vec![ScheduleClear]);
        assert_eq!(cmds("lösche alle Timer und Wecker"), vec![ScheduleClear]);
        assert_eq!(cmds("alles Timer und Wecker löschen"), vec![ScheduleClear]);
        assert_eq!(cmds("Wecker löschen"), vec![AlarmStop { delete: true }]);
        assert!(!supported_on_android(&ScheduleClear));
    }

    #[test]
    fn text_editing_keys() {
        assert_eq!(cmds("Text löschen"), vec![ClearText]);
        assert_eq!(cmds("den ganzen Text löschen"), vec![ClearText]);
        assert_eq!(cmds("alles löschen"), vec![ClearText]);
        assert_eq!(key("Entf").unwrap().0, KeyCombo::key(Key::Delete));
        assert_eq!(key("Backspace").unwrap().0, KeyCombo::key(Key::Backspace));
        assert_eq!(key("Rücktaste").unwrap().0, KeyCombo::key(Key::Backspace));
        assert_eq!(key("Zeichen löschen").unwrap().0, KeyCombo::key(Key::Backspace));
        assert_eq!(cmds("Wort löschen"), vec![DeleteWords(1)]);
        assert_eq!(cmds("die letzten drei Wörter löschen"), vec![DeleteWords(3)]);
        assert_eq!(cmds("letzte 5 Wörter löschen"), vec![DeleteWords(5)]);
        assert_eq!(cmds("letztes Wort löschen"), vec![DeleteWords(1)]);
        assert_eq!(cmds("lösche die letzten zwei Wörter"), vec![DeleteWords(2)]);
        assert_eq!(cmds("letzte 500 Wörter löschen"), vec![DeleteWords(50)], "gedeckelt");
        assert_eq!(DeleteWords(3).describe(None), "3 Wörter gelöscht");
        assert_eq!(key("Leertaste").unwrap().0, KeyCombo::key(Key::Space));
        assert_eq!(key("neue Zeile").unwrap().0, KeyCombo::key(Key::Enter));
        // Bestehende Löschbefehle bleiben.
        assert_eq!(cmds("Timer löschen"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("alle Timer löschen"), vec![TimerDeleteAll]);
    }

    #[test]
    fn cursor_movement_commands() {
        assert_eq!(cmds("Cursor ans Ende"), vec![MoveCursor(TextNav::TextEnd)]);
        assert_eq!(cmds("Cursor an das Ende"), vec![MoveCursor(TextNav::TextEnd)]);
        assert_eq!(cmds("Cursor an den Anfang"), vec![MoveCursor(TextNav::TextStart)]);
        assert_eq!(cmds("Cursor zum Anfang"), vec![MoveCursor(TextNav::TextStart)]);
        assert_eq!(cmds("Zeilenende"), vec![MoveCursor(TextNav::LineEnd)]);
        assert_eq!(cmds("Cursor ans Zeilenende"), vec![MoveCursor(TextNav::LineEnd)]);
        assert_eq!(cmds("Zeilenanfang"), vec![MoveCursor(TextNav::LineStart)]);
        assert_eq!(cmds("Gehe Cursor drei Zeichen nach links"), vec![MoveCursor(TextNav::Chars(-3))]);
        assert_eq!(cmds("Cursor 5 Zeichen nach rechts"), vec![MoveCursor(TextNav::Chars(5))]);
        assert_eq!(cmds("gehe ein Zeichen nach links"), vec![MoveCursor(TextNav::Chars(-1))]);
        assert_eq!(cmds("Cursor nach rechts"), vec![MoveCursor(TextNav::Chars(1))]);
        assert_eq!(cmds("Cursor 1000 Zeichen nach links"), vec![MoveCursor(TextNav::Chars(-200))], "gedeckelt");
        assert_eq!(MoveCursor(TextNav::Chars(-3)).describe(None), "Cursor 3 links");
        assert_eq!(MoveCursor(TextNav::TextEnd).describe(None), "Cursor am Ende");
        // Nicht verwechseln:
        assert_eq!(cmds("zurück"), vec![Back]);
        assert_eq!(key("Pfeil links").unwrap().0, KeyCombo::key(Key::Left));
    }

    #[test]
    fn deleting_lines_and_the_next_words() {
        assert_eq!(cmds("lösche Zeile"), vec![DeleteLine]);
        assert_eq!(cmds("Zeile löschen"), vec![DeleteLine]);
        assert_eq!(cmds("die Zeile löschen"), vec![DeleteLine]);
        assert_eq!(cmds("lösche die nächsten zwei Wörter"), vec![DeleteNextWords(2)]);
        assert_eq!(cmds("nächstes Wort löschen"), vec![DeleteNextWords(1)]);
        assert_eq!(cmds("lösche die nächsten 4 Wörter"), vec![DeleteNextWords(4)]);
        assert_eq!(cmds("die nächsten drei Wörter löschen"), vec![DeleteNextWords(3)]);
        // Die letzten Wörter (links vom Cursor) bleiben wie sie waren.
        assert_eq!(cmds("die letzten drei Wörter löschen"), vec![DeleteWords(3)]);
        assert_eq!(cmds("neue Zeile"), vec![Keys { combo: KeyCombo::key(Key::Enter), label: "Neue Zeile".into() }]);
        assert_eq!(DeleteLine.describe(None), "Zeile gelöscht");
        assert_eq!(DeleteNextWords(2).describe(None), "Nächste 2 Wörter gelöscht");
        assert!(supported_on_android(&DeleteLine));
        assert!(supported_on_android(&MoveCursor(TextNav::TextEnd)));
        assert!(supported_on_android(&DeleteNextWords(1)));
    }

    #[test]
    fn switching_the_text_field() {
        assert_eq!(key("nächstes Feld").unwrap().0, KeyCombo::key(Key::Tab));
        assert_eq!(key("nächstes Textfeld").unwrap().0, KeyCombo::key(Key::Tab));
        assert_eq!(key("vorheriges Feld").unwrap().0, KeyCombo::new(false, true, false, Key::Tab));
        assert_eq!(key("voriges Textfeld").unwrap().0, KeyCombo::new(false, true, false, Key::Tab));
    }

    #[test]
    fn search_without_the_word_nach() {
        assert_eq!(cmds("suche in Firefox Shelly"), vec![search("Shelly", Some("firefox"))]);
        assert_eq!(cmds("Suche bei Chrome Wetter morgen."), vec![search("Wetter morgen", Some("chrome"))]);
        assert_eq!(cmds("suche in Berlin Wetter"), vec![search("in Berlin Wetter", None)]);
        assert_eq!(search("Shelly", Some("firefox")).describe(None), "Suche in Firefox: Shelly");
    }

    fn topic(text: &str) -> Option<&'static str> {
        match cmds(text).as_slice() {
            [SettingsTopic { uri, .. }] => Some(*uri),
            _ => None,
        }
    }

    #[test]
    fn settings_topic_pages() {
        assert_eq!(topic("öffne Windows Update"), Some("ms-settings:windowsupdate"));
        assert_eq!(topic("öffne Einstellungen Windows Update"), Some("ms-settings:windowsupdate"));
        assert_eq!(topic("Updates"), Some("ms-settings:windowsupdate"));
        assert_eq!(topic("Einstellungen Bildschirm"), Some("ms-settings:display"));
        assert_eq!(topic("öffne die Soundeinstellungen"), Some("ms-settings:sound"));
        assert_eq!(topic("Datenschutz Einstellungen"), Some("ms-settings:privacy"));
        assert_eq!(topic("öffne die Einstellungen für Apps"), Some("ms-settings:appsfeatures"));
        assert_eq!(topic("Energiespar Einstellungen"), None, "unbekannt bleibt allgemein");
        assert_eq!(cmds("öffne Einstellungen"), vec![OpenSettings(SettingsPage::General)]);
        assert_eq!(cmds("WLAN Einstellungen"), vec![OpenSettings(SettingsPage::Wifi)]);
        assert_eq!(cmds("Bluetooth-Einstellungen"), vec![OpenSettings(SettingsPage::Bluetooth)]);
        assert_eq!(cmds("öffne Rechner"), vec![OpenApp("rechner".into())]);
        assert!(supported_on_android(&SettingsTopic { uri: "ms-settings:display", label: "Anzeige" }), "auf Android öffnen sich die allgemeinen Einstellungen");
    }

    #[test]
    fn new_commands_are_windows_only() {
        assert!(supported_on_windows(&search("x", None)));
        // Auf Android gibt es Textbearbeitung, Scrollen und die Suche, aber keine Tastenkürzel.
        assert!(supported_on_android(&search("x", None)));
        assert!(supported_on_android(&Scroll { down: true, amount: ScrollAmount::Normal }));
        assert!(supported_on_android(&ClearText));
        assert!(supported_on_android(&DeleteWords(2)));
        assert!(supported_on_android(&Keys { combo: KeyCombo::ctrl(Key::Letter('c')), label: "Kopieren".into() }));
        assert!(supported_on_android(&Keys { combo: KeyCombo::key(Key::Enter), label: "Enter".into() }));
        assert!(!supported_on_android(&Keys { combo: KeyCombo::ctrl(Key::Tab), label: "Nächster Tab".into() }));
        assert!(!supported_on_android(&Keys { combo: KeyCombo::key(Key::Escape), label: "Esc".into() }));
        assert!(!supported_on_android(&CustomKeys("x".into())));
        assert_eq!(search("Katzen", None).describe(None), "Suche: Katzen");
    }

    fn kw(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    fn cfg() -> RouteConfig {
        RouteConfig {
            commands_enabled: true,
            keyword_enabled: true,
            keywords: kw(&["Computer"]),
            devices: Vec::new(),
            auth_phrase: None,
        }
    }

    // ---- Schlüsselwort ----

    #[test]
    fn keyword_is_removed_with_punctuation_and_case_ignored() {
        let k = kw(&["Computer"]);
        assert_eq!(strip_keyword("Computer, öffne Aimp", &k).as_deref(), Some("öffne Aimp"));
        assert_eq!(strip_keyword("computer: Taschenlampe an", &k).as_deref(), Some("Taschenlampe an"));
        assert_eq!(strip_keyword("COMPUTER öffne Chrome", &k).as_deref(), Some("öffne Chrome"));
    }

    #[test]
    fn keyword_must_be_the_first_word() {
        let k = kw(&["Computer"]);
        assert_eq!(strip_keyword("Ich brauche einen Computer", &k), None);
        assert_eq!(strip_keyword("Hallo Computer öffne Chrome", &k), None);
    }

    #[test]
    fn keyword_tolerates_small_misspellings() {
        let k = kw(&["Computer"]);
        assert!(strip_keyword("Kompjuter öffne Chrome", &k).is_some());
        assert!(strip_keyword("Computa öffne Chrome", &k).is_some());
        assert!(strip_keyword("Kommode öffne Chrome", &k).is_none());
    }

    #[test]
    fn keyword_can_have_several_words_and_alternatives() {
        let k = kw(&["Hey Murmel", "Computer"]);
        assert_eq!(strip_keyword("Hey Murmel, Taschenlampe an", &k).as_deref(), Some("Taschenlampe an"));
        assert_eq!(strip_keyword("Computer Taschenlampe an", &k).as_deref(), Some("Taschenlampe an"));
    }

    #[test]
    fn keyword_alone_leaves_an_empty_rest() {
        assert_eq!(strip_keyword("Computer", &kw(&["Computer"])).as_deref(), Some(""));
    }

    // ---- einzelne Befehle ----

    #[test]
    fn open_app() {
        assert_eq!(cmds("öffne Aimp"), vec![OpenApp("aimp".into())]);
        assert_eq!(cmds("Starte die App Blue Mail"), vec![OpenApp("blue mail".into())]);
        assert_eq!(cmds("Öffne App Aimp"), vec![OpenApp("aimp".into())]);
    }

    #[test]
    fn home_and_back() {
        assert_eq!(cmds("zur Startseite"), vec![Home]);
        assert_eq!(cmds("Startbildschirm"), vec![Home]);
        assert_eq!(cmds("zurück"), vec![Back]);
        assert_eq!(cmds("zurück zur Startseite"), vec![Home]);
    }

    #[test]
    fn lock_and_screenshot() {
        assert_eq!(cmds("Bildschirm sperren"), vec![LockScreen]);
        assert_eq!(cmds("mach einen Screenshot"), vec![Screenshot]);
    }

    #[test]
    fn torch() {
        assert_eq!(cmds("Taschenlampe an"), vec![Torch(Switch::On)]);
        assert_eq!(cmds("Schalte die Taschenlampe ein"), vec![Torch(Switch::On)]);
        assert_eq!(cmds("Taschenlampe aus"), vec![Torch(Switch::Off)]);
        assert_eq!(cmds("Taschenlampe ausschalten"), vec![Torch(Switch::Off)]);
        assert_eq!(cmds("Taschenlampe"), vec![Torch(Switch::Toggle)]);
    }

    #[test]
    fn music() {
        assert_eq!(cmds("spiele Musik"), vec![MusicPlay]);
        assert_eq!(cmds("Musik abspielen"), vec![MusicPlay]);
        assert_eq!(cmds("Pause"), vec![MusicPause]);
        assert_eq!(cmds("Musik stopp"), vec![MusicPause]);
        assert_eq!(cmds("nächstes Lied"), vec![MusicNext]);
        assert_eq!(cmds("vorheriges Lied"), vec![MusicPrevious]);
        assert_eq!(cmds("Lied zurück"), vec![MusicPrevious]);
    }

    #[test]
    fn volume() {
        assert_eq!(cmds("lauter"), vec![VolumeUp]);
        assert_eq!(cmds("Lautstärke erhöhen"), vec![VolumeUp]);
        assert_eq!(cmds("leiser"), vec![VolumeDown]);
        assert_eq!(cmds("Lautstärke runter"), vec![VolumeDown]);
    }

    #[test]
    fn timer_with_words_and_digits() {
        assert_eq!(cmds("Timer auf fünf Minuten"), vec![Timer { seconds: 300 }]);
        assert_eq!(cmds("stelle einen Timer auf 10 Minuten"), vec![Timer { seconds: 600 }]);
        assert_eq!(cmds("Timer 30 Sekunden"), vec![Timer { seconds: 30 }]);
        assert_eq!(cmds("Timer eine Stunde"), vec![Timer { seconds: 3600 }]);
        assert_eq!(cmds("Timer fünfundzwanzig Minuten"), vec![Timer { seconds: 1500 }]);
    }

    #[test]
    fn alarm() {
        assert_eq!(cmds("Wecker auf sieben Uhr dreißig"), vec![Alarm { hour: 7, minute: 30 }]);
        assert_eq!(cmds("Wecker auf 7:30"), vec![Alarm { hour: 7, minute: 30 }]);
        assert_eq!(cmds("Wecker auf 6 Uhr"), vec![Alarm { hour: 6, minute: 0 }]);
        assert_eq!(cmds("Wecker auf halb acht"), vec![Alarm { hour: 7, minute: 30 }]);
    }

    #[test]
    fn timer_without_a_number_is_unknown() {
        let p = parse_commands("Timer");
        assert!(p.commands.is_empty());
        assert_eq!(p.unknown.len(), 1);
    }

    #[test]
    fn power_menu_but_not_for_the_torch() {
        assert_eq!(cmds("Handy ausschalten"), vec![PowerMenu]);
        assert_eq!(cmds("Handy neu starten"), vec![PowerMenu]);
        assert_eq!(cmds("Telefon herunterfahren"), vec![PowerMenu]);
        assert_eq!(cmds("Taschenlampe ausschalten"), vec![Torch(Switch::Off)]);
    }

    #[test]
    fn settings_pages() {
        assert_eq!(cmds("Einstellungen öffnen"), vec![OpenSettings(SettingsPage::General)]);
        assert_eq!(cmds("öffne die Einstellungen"), vec![OpenSettings(SettingsPage::General)]);
        assert_eq!(cmds("WLAN Einstellungen"), vec![OpenSettings(SettingsPage::Wifi)]);
        assert_eq!(cmds("WLAN ausschalten"), vec![OpenSettings(SettingsPage::Wifi)]);
        assert_eq!(cmds("Bluetooth an"), vec![OpenSettings(SettingsPage::Bluetooth)]);
    }

    #[test]
    fn power_menu_with_schalte_aus() {
        assert_eq!(cmds("Schalte Handy aus"), vec![PowerMenu]);
        assert_eq!(cmds("schalte das Smartphone aus"), vec![PowerMenu]);
        assert_eq!(cmds("Schalte den Rechner aus"), vec![PowerMenu]);
        assert_eq!(cmds("PC ausschalten"), vec![PowerMenu]);
        assert_eq!(cmds("Rechner herunterfahren"), vec![PowerMenu]);
        assert_eq!(cmds("Schalte die Taschenlampe aus"), vec![Torch(Switch::Off)]);
    }

    #[test]
    fn close_app_with_and_without_name() {
        assert_eq!(cmds("App schließen"), vec![CloseApp(None)]);
        assert_eq!(cmds("schließe die App"), vec![CloseApp(None)]);
        assert_eq!(cmds("Aimp schließen"), vec![CloseApp(Some("aimp".into()))]);
        assert_eq!(cmds("schließe die App Aimp"), vec![CloseApp(Some("aimp".into()))]);
    }

    #[test]
    fn stop_and_delete_timers_and_alarms() {
        assert_eq!(cmds("Timer stoppen"), vec![TimerStop { delete: false }]);
        assert_eq!(cmds("Timer beenden"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("Timer löschen"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("lösche den Timer"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("Wecker ausschalten"), vec![AlarmStop { delete: false }]);
        assert_eq!(cmds("Wecker aus"), vec![AlarmStop { delete: false }]);
        assert_eq!(cmds("Wecker löschen"), vec![AlarmStop { delete: true }]);
        assert_eq!(cmds("Wecker auf 6 Uhr"), vec![Alarm { hour: 6, minute: 0 }]);
    }

    #[test]
    fn switch_window_commands() {
        assert_eq!(cmds("wechsle zu Firefox"), vec![SwitchWindow("firefox".into())]);
        assert_eq!(cmds("gehe zu Blue Mail"), vec![SwitchWindow("blue mail".into())]);
        assert_eq!(cmds("wechsle auf den Editor"), vec![SwitchWindow("editor".into())]);
        assert_eq!(cmds("wechsle zum Fenster Explorer"), vec![SwitchWindow("explorer".into())]);
        assert_eq!(cmds("nächstes Fenster"), vec![NextWindow]);
        assert_eq!(cmds("Fenster wechseln"), vec![NextWindow]);
        assert_eq!(cmds("nächstes Lied"), vec![MusicNext]);
        assert_eq!(cmds("öffne Aimp"), vec![OpenApp("aimp".into())]);
    }

    #[test]
    fn describe_window_commands() {
        assert_eq!(SwitchWindow("firefox".into()).describe(None), "Wechsle zu firefox");
        assert_eq!(NextWindow.describe(None), "Nächstes Fenster");
    }

    #[test]
    fn platform_support() {
        assert!(!supported_on_windows(&Torch(Switch::On)));
        assert!(supported_on_windows(&Home));
        assert!(supported_on_windows(&SwitchWindow("x".into())));
        assert!(supported_on_android(&Torch(Switch::On)));
        assert!(!supported_on_android(&NextWindow));
        assert!(!supported_on_android(&SwitchWindow("x".into())));
    }

    #[test]
    fn timer_pause_resume_and_delete_all() {
        assert_eq!(cmds("Timer pausieren"), vec![TimerStop { delete: false }]);
        assert_eq!(cmds("pausiere den Timer"), vec![TimerStop { delete: false }]);
        assert_eq!(cmds("Timer fortsetzen"), vec![TimerResume]);
        assert_eq!(cmds("Timer weiter"), vec![TimerResume]);
        assert_eq!(cmds("alle Timer löschen"), vec![TimerDeleteAll]);
        assert_eq!(cmds("lösche alle Timer"), vec![TimerDeleteAll]);
        assert_eq!(cmds("Timer abbrechen"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("Timer beenden"), vec![TimerStop { delete: true }]);
        assert_eq!(cmds("Timer stoppen"), vec![TimerStop { delete: false }]);
    }

    #[test]
    fn next_alarm_and_alarm_list() {
        assert_eq!(cmds("Wann klingelt der nächste Wecker"), vec![NextAlarm]);
        assert_eq!(cmds("Wann ist der nächste Wecker"), vec![NextAlarm]);
        assert_eq!(cmds("Welche Wecker habe ich"), vec![ShowAlarms]);
        assert_eq!(cmds("zeige meine Wecker"), vec![ShowAlarms]);
    }

    #[test]
    fn alarm_list_as_a_single_word() {
        assert_eq!(cmds("Weckerliste"), vec![ShowAlarms]);
        assert_eq!(cmds("Weckerliste öffnen"), vec![ShowAlarms]);
        assert_eq!(cmds("zeige die Timerliste"), vec![ShowAlarms]);
    }

    #[test]
    fn alarm_for_a_range_of_days() {
        let days = |h, m, d: &[u8]| vec![AlarmDays { hour: h, minute: m, days: d.to_vec() }];
        assert_eq!(cmds("erstelle einen Wecker 6 Uhr Montag bis Freitag"), days(6, 0, &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("Wecker um 6 Uhr von Montag bis Freitag"), days(6, 0, &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("stelle einen Wecker für 6 Uhr von Montag bis Freitag"), days(6, 0, &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("Wecker erstellen von Mo-Di um 7 Uhr"), days(7, 0, &[2, 3]));
        assert_eq!(cmds("Wecker Di-Fr 6 Uhr 30"), days(6, 30, &[3, 4, 5, 6]));
        assert_eq!(cmds("Wecker Mo bis Mi um 8 Uhr"), days(8, 0, &[2, 3, 4]));
        // Über das Wochenende.
        assert_eq!(cmds("Wecker 6 Uhr Freitag bis Montag"), days(6, 0, &[1, 2, 6, 7]));
        // Listen, Sammelwörter.
        assert_eq!(cmds("Wecker 8 Uhr Montag und Mittwoch"), days(8, 0, &[2, 4]));
        assert_eq!(cmds("Wecker 6 Uhr werktags"), days(6, 0, &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("Wecker 9 Uhr am Wochenende"), days(9, 0, &[1, 7]));
        assert_eq!(cmds("Wecker 7 Uhr täglich"), days(7, 0, &[1, 2, 3, 4, 5, 6, 7]));
        assert_eq!(cmds("Wecker 7 Uhr jeden Tag"), days(7, 0, &[1, 2, 3, 4, 5, 6, 7]));
        // Ein Tag bleibt ein Tag, ohne Tage ein einzelner Wecker.
        assert_eq!(cmds("Wecker 6 Uhr montags"), vec![AlarmDay { hour: 6, minute: 0, weekday: 2 }]);
        assert_eq!(cmds("Wecker auf 6 Uhr"), vec![Alarm { hour: 6, minute: 0 }]);
        assert_eq!(cmds("stelle einen Wecker auf 6 Uhr ein"), vec![Alarm { hour: 6, minute: 0 }]);
    }

    #[test]
    fn switching_one_alarm_by_time_and_days() {
        let sw = |on, t, d: &[u8]| vec![AlarmSwitch { on, time: t, days: d.to_vec() }];
        assert_eq!(cmds("Wecker 6 Uhr Montag bis Freitag ausschalten"), sw(false, Some((6, 0)), &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("schalte den Wecker um 6 Uhr Montag bis Freitag ein"), sw(true, Some((6, 0)), &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("Schalte den Wecker 6 Uhr Montag bis Freitag ein"), sw(true, Some((6, 0)), &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("Wecker um 6 Uhr ausschalten"), sw(false, Some((6, 0)), &[]));
        assert_eq!(cmds("Wecker Montag bis Freitag aus"), sw(false, None, &[2, 3, 4, 5, 6]));
        assert_eq!(cmds("aktiviere den Wecker um 7:30"), sw(true, Some((7, 30)), &[]));
        // Ohne Angabe bleibt „Wecker aus“ das Stoppen des klingelnden Weckers.
        assert_eq!(cmds("Wecker aus"), vec![AlarmStop { delete: false }]);
    }

    #[test]
    fn day_labels() {
        assert_eq!(days_label(&[2, 3, 4, 5, 6]), "Mo–Fr");
        assert_eq!(days_label(&[1, 7]), "Sa, So");
        assert_eq!(days_label(&[2, 4]), "Mo, Mi");
        assert_eq!(days_label(&[1, 2, 3, 4, 5, 6, 7]), "täglich");
        assert_eq!(days_label(&[6, 7, 1, 2]), "Fr–Mo");
    }

    #[test]
    fn alarm_with_weekday() {
        assert_eq!(
            cmds("Wecker am Mittwoch um sieben Uhr"),
            vec![AlarmDay { hour: 7, minute: 0, weekday: 4 }]
        );
        assert_eq!(
            cmds("Wecker auf Montag 6 Uhr 15"),
            vec![AlarmDay { hour: 6, minute: 15, weekday: 2 }]
        );
        assert_eq!(
            cmds("Wecker am Sonntag um 9:30"),
            vec![AlarmDay { hour: 9, minute: 30, weekday: 1 }]
        );
    }

    #[test]
    fn open_url_with_and_without_browser() {
        assert_eq!(
            cmds("öffne URL www.golem.de in Firefox"),
            vec![OpenUrl { url: "https://www.golem.de".into(), app: Some("firefox".into()) }]
        );
        assert_eq!(
            cmds("öffne golem punkt de"),
            vec![OpenUrl { url: "https://golem.de".into(), app: None }]
        );
        assert_eq!(
            cmds("öffne die Webseite heise.de im Browser"),
            vec![OpenUrl { url: "https://heise.de".into(), app: None }]
        );
        assert_eq!(cmds("öffne Aimp"), vec![OpenApp("aimp".into())]);
    }

    // ---- Lichter ----

    fn lights() -> Vec<String> {
        kw(&[
            "EG Flur",
            "Keller vorn",
            "Wohnzimmer Lampe",
            "Lichtschalter Keller hinten links Vorrat",
            "Gartenbeleuchtung",
        ])
    }

    #[test]
    fn light_commands_are_parsed() {
        assert_eq!(cmds("schalte Kellerlicht aus"), vec![Light { target: "kellerlicht".into(), on: false }]);
        assert_eq!(cmds("Wohnzimmer Lampe an"), vec![Light { target: "wohnzimmer lampe".into(), on: true }]);
        assert_eq!(cmds("mach das Licht im Flur an"), vec![Light { target: "licht flur".into(), on: true }]);
        assert_eq!(cmds("Taschenlampe an"), vec![Torch(Switch::On)]);
        assert_eq!(
            cmds("Flur an und Keller aus"),
            vec![Light { target: "flur".into(), on: true }, Light { target: "keller".into(), on: false }]
        );
    }

    fn sockets() -> Vec<String> {
        ["Gästezimmer TV", "TV", "Fernsehlampe", "Sideboard Büro", "Drucker Büro"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn tv_and_fernseher_are_synonyms_and_the_full_name_wins() {
        let l = sockets();
        assert_eq!(match_devices("tv", &l), vec![1], "„TV“ meint nur das Gerät TV");
        assert_eq!(match_devices("fernseher", &l), vec![1], "Fernseher = TV");
        assert_eq!(match_devices("gaestezimmer tv", &l), vec![0]);
        assert_eq!(match_devices("gaestezimmer fernseher", &l), vec![0]);
        assert_eq!(match_devices("fernsehlampe", &l), vec![2], "Fernsehlampe ist ein eigenes Gerät");
        assert_eq!(match_devices("buero", &l), vec![3, 4], "ein gemeinsames Wort trifft beide");
        assert_eq!(match_devices("sideboard", &l), vec![3]);
        assert_eq!(match_devices("drucker buero", &l), vec![4]);
        assert_eq!(match_devices("alle lichter", &l), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn spoken_tv_commands_reach_the_right_device() {
        let cfg = RouteConfig {
            commands_enabled: true,
            keyword_enabled: true,
            keywords: kw(&["Computer"]),
            devices: sockets(),
            auth_phrase: Some("Sesam öffne dich".into()),
        };
        let go = |text: &str| route(text, true, &cfg);
        assert_eq!(go("Fernseher aus"), Route::Commands(vec![Light { target: "fernseher".into(), on: false }]));
        assert_eq!(
            go("Sesam öffne dich Gästezimmer Fernseher an"),
            Route::Commands(vec![LightAuthorized { target: "gaestezimmer fernseher".into(), on: true }])
        );
    }

    #[test]
    fn device_matching_by_words() {
        let l = lights();
        assert_eq!(match_devices("kellerlicht", &l), vec![1, 3]);
        assert_eq!(match_devices("keller hinten links", &l), vec![3]);
        assert_eq!(match_devices("licht flur", &l), vec![0]);
        assert_eq!(match_devices("wohnzimmer lampe", &l), vec![2]);
        assert_eq!(match_devices("wohnzimmerlampe", &l), vec![2]);
        assert_eq!(match_devices("gartenlicht", &l), vec![4]);
        assert_eq!(match_devices("alle lichter", &l), vec![0, 1, 2, 3, 4]);
        assert!(match_devices("licht", &l).is_empty());
        assert!(match_devices("wand", &l).is_empty());
        assert!(match_devices("", &l).is_empty());
    }

    #[test]
    fn floor_abbreviations_match_either_way() {
        let long = kw(&["Erdgeschoss Flur", "Keller vorn"]);
        let short = kw(&["EG Flur", "Keller vorn"]);
        for label in [&long, &short] {
            assert_eq!(match_devices("eg flur", label), vec![0]);
            assert_eq!(match_devices("e g flur", label), vec![0]);
            assert_eq!(match_devices("erdgeschoss flur", label), vec![0]);
        }
    }

    #[test]
    fn partial_match_is_used_when_nothing_matches_fully() {
        let l = lights();
        // „Flur“ stimmt, „unten“ gibt es nicht: nur das eine passende Licht.
        assert_eq!(match_devices("flur unten", &l), vec![0]);
        assert!(match_devices("wand tisch", &l).is_empty());
    }

    #[test]
    fn route_light_needs_a_matching_device_unless_forced() {
        let mut c = cfg();
        c.devices = lights();
        assert!(matches!(route("Computer Flur an", false, &c), Route::Commands(_)));
        assert_eq!(route("Computer an der Wand", false, &c), Route::Dictation);
        assert!(matches!(route("Wand an", true, &c), Route::Commands(_)));
    }

    // ---- Verkettung ----

    #[test]
    fn chains_with_und_and_dann() {
        assert_eq!(cmds("öffne Aimp und spiele Musik"), vec![OpenApp("aimp".into()), MusicPlay]);
        assert_eq!(cmds("Taschenlampe an dann Taschenlampe aus"), vec![Torch(Switch::On), Torch(Switch::Off)]);
        assert_eq!(cmds("lauter und dann nächstes Lied"), vec![VolumeUp, MusicNext]);
    }

    #[test]
    fn compound_number_words_are_not_split_at_und() {
        assert_eq!(cmds("Timer fünfundzwanzig Minuten und Taschenlampe an"),
            vec![Timer { seconds: 1500 }, Torch(Switch::On)]);
    }

    #[test]
    fn unknown_parts_are_reported() {
        let p = parse_commands("öffne Aimp und tanze Samba");
        assert_eq!(p.commands, vec![OpenApp("aimp".into())]);
        assert_eq!(p.unknown, vec!["tanze samba".to_string()]);
    }

    // ---- App-Namen ----

    #[test]
    fn app_name_matching_is_fuzzy() {
        let apps = kw(&["Chrome", "BlueMail", "AIMP", "Kamera"]);
        assert_eq!(best_app_match("aimp", &apps), Some(2));
        assert_eq!(best_app_match("blue mail", &apps), Some(1));
        assert_eq!(best_app_match("chrom", &apps), Some(0));
        assert_eq!(best_app_match("kamera", &apps), Some(3));
    }

    #[test]
    fn app_name_without_a_good_match_is_none() {
        let apps = kw(&["Chrome", "BlueMail", "AIMP"]);
        assert_eq!(best_app_match("rechner", &apps), None);
        assert_eq!(best_app_match("", &apps), None);
    }

    // ---- Beschriftung ----

    #[test]
    fn describe_names_each_command() {
        assert_eq!(Home.describe(None), "Startseite");
        assert_eq!(Torch(Switch::On).describe(None), "Taschenlampe an");
        assert_eq!(Torch(Switch::Off).describe(None), "Taschenlampe aus");
        assert_eq!(MusicNext.describe(None), "Nächstes Lied");
        assert_eq!(OpenSettings(SettingsPage::Wifi).describe(None), "WLAN-Einstellungen");
        assert_eq!(PowerMenu.describe(None), "Ausschaltmenü");
    }

    #[test]
    fn describe_open_app_prefers_the_real_label() {
        assert_eq!(OpenApp("aimp".into()).describe(Some("AIMP")), "Öffne AIMP");
        assert_eq!(OpenApp("aimp".into()).describe(None), "Öffne aimp");
    }

    #[test]
    fn describe_timer_and_alarm() {
        assert_eq!(Timer { seconds: 30 }.describe(None), "Timer 30 Sek");
        assert_eq!(Timer { seconds: 300 }.describe(None), "Timer 5 Min");
        assert_eq!(Timer { seconds: 3600 }.describe(None), "Timer 1 Std");
        assert_eq!(Timer { seconds: 5400 }.describe(None), "Timer 1 Std 30 Min");
        assert_eq!(Alarm { hour: 7, minute: 5 }.describe(None), "Wecker 07:05");
    }

    // ---- Weiche ----

    #[test]
    fn route_is_dictation_when_commands_are_off() {
        let mut c = cfg();
        c.commands_enabled = false;
        assert_eq!(route("Computer öffne Aimp", false, &c), Route::Dictation);
        assert_eq!(route("öffne Aimp", true, &c), Route::Dictation);
    }

    #[test]
    fn route_runs_commands_after_the_keyword() {
        assert_eq!(route("Computer, Taschenlampe an", false, &cfg()), Route::Commands(vec![Torch(Switch::On)]));
    }

    #[test]
    fn route_keeps_ordinary_text_as_dictation() {
        assert_eq!(route("Heute ist ein schöner Tag", false, &cfg()), Route::Dictation);
    }

    #[test]
    fn route_keeps_dictation_that_starts_with_the_keyword() {
        assert_eq!(route("Computer sind nützlich", false, &cfg()), Route::Dictation);
        assert_eq!(route("Computer öffne Aimp und tanze Samba", false, &cfg()), Route::Dictation);
    }

    #[test]
    fn route_ignores_the_keyword_when_that_trigger_is_off() {
        let mut c = cfg();
        c.keyword_enabled = false;
        assert_eq!(route("Computer Taschenlampe an", false, &c), Route::Dictation);
    }

    #[test]
    fn route_forced_needs_no_keyword() {
        assert_eq!(route("Taschenlampe an", true, &cfg()), Route::Commands(vec![Torch(Switch::On)]));
        assert_eq!(route("Computer Taschenlampe an", true, &cfg()), Route::Commands(vec![Torch(Switch::On)]));
    }

    #[test]
    fn route_forced_without_a_command_asks_to_repeat() {
        assert_eq!(route("Heute ist ein schöner Tag", true, &cfg()), Route::NotUnderstood("Heute ist ein schöner Tag".into()));
        assert_eq!(route("", true, &cfg()), Route::NotUnderstood(String::new()));
    }

    #[test]
    fn route_forced_is_strict_about_unknown_parts() {
        assert!(matches!(route("öffne Aimp und tanze Samba", true, &cfg()), Route::NotUnderstood(_)));
    }
}
