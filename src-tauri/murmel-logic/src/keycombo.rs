//! Tastenkombinationen: aus Text („strg+shift+t“, „Alt F4“) lesen und beschriften.
//! Die Logik kennt keine Windows-Tastencodes, das macht der Windows-Teil der App.

/// Eine einzelne Taste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Space,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    /// F1 bis F12.
    F(u8),
    /// Buchstabe a bis z (klein).
    Letter(char),
    /// Ziffer 0 bis 9.
    Digit(u8),
}

/// Taste mit Strg, Umschalt und Alt. Die Windows-Taste gibt es absichtlich nicht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl KeyCombo {
    pub const fn new(ctrl: bool, shift: bool, alt: bool, key: Key) -> Self {
        Self { ctrl, shift, alt, key }
    }

    /// Nur die Taste, ohne Zusatztasten.
    pub const fn key(key: Key) -> Self {
        Self::new(false, false, false, key)
    }

    /// Strg plus Taste.
    pub const fn ctrl(key: Key) -> Self {
        Self::new(true, false, false, key)
    }

    /// Lesbare Beschriftung, z. B. „Strg+Umschalt+T“.
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Strg".into());
        }
        if self.shift {
            parts.push("Umschalt".into());
        }
        if self.alt {
            parts.push("Alt".into());
        }
        parts.push(match self.key {
            Key::Enter => "Enter".into(),
            Key::Escape => "Esc".into(),
            Key::Tab => "Tab".into(),
            Key::Space => "Leertaste".into(),
            Key::Backspace => "Rücktaste".into(),
            Key::Delete => "Entf".into(),
            Key::Up => "Pfeil hoch".into(),
            Key::Down => "Pfeil runter".into(),
            Key::Left => "Pfeil links".into(),
            Key::Right => "Pfeil rechts".into(),
            Key::PageUp => "Bild hoch".into(),
            Key::PageDown => "Bild runter".into(),
            Key::Home => "Pos1".into(),
            Key::End => "Ende".into(),
            Key::F(n) => format!("F{n}"),
            Key::Letter(c) => c.to_ascii_uppercase().to_string(),
            Key::Digit(d) => d.to_string(),
        });
        parts.join("+")
    }

    /// Kombinationen, die Murmel nie sendet: Alt+F4 würde auch Desktop, Taskleiste oder Murmel
    /// selbst schließen und umgeht die Schutzregeln von „App schließen“.
    pub fn is_blocked(&self) -> bool {
        self.alt && self.key == Key::F(4)
    }
}

fn plain(word: &str) -> String {
    let mut out = String::new();
    for c in word.trim().chars() {
        for lower in c.to_lowercase() {
            match lower {
                'ä' => out.push_str("ae"),
                'ö' => out.push_str("oe"),
                'ü' => out.push_str("ue"),
                'ß' => out.push_str("ss"),
                other => out.push(other),
            }
        }
    }
    out
}

/// Ein Zusatztastenwort: `Some((strg, umschalt, alt))`.
fn modifier(word: &str) -> Option<(bool, bool, bool)> {
    match word {
        "strg" | "ctrl" | "control" | "steuerung" | "steuerungs" => Some((true, false, false)),
        "umschalt" | "shift" | "umschalttaste" | "grossschreibung" => Some((false, true, false)),
        "alt" | "alttaste" => Some((false, false, true)),
        _ => None,
    }
}

/// Ist das Wort eine Zusatztaste (Strg, Umschalt, Alt)?
pub fn is_modifier_word(word: &str) -> bool {
    modifier(&plain(word)).is_some()
}

/// Eine Taste anhand ihres Namens (normalisiert: klein, ae/oe/ue/ss).
pub fn key_from_word(word: &str) -> Option<Key> {
    let word = plain(word);
    let key = match word.as_str() {
        "enter" | "return" | "eingabe" | "eingabetaste" => Key::Enter,
        "esc" | "escape" | "escapetaste" => Key::Escape,
        "tab" | "tabulator" => Key::Tab,
        "space" | "leertaste" | "leerzeichen" => Key::Space,
        "backspace" | "rueck" | "rucktaste" | "ruecktaste" => Key::Backspace,
        "entf" | "delete" | "del" | "entfernen" => Key::Delete,
        "hoch" | "rauf" | "up" | "pfeilhoch" => Key::Up,
        "runter" | "down" | "pfeilrunter" => Key::Down,
        "links" | "left" | "pfeillinks" => Key::Left,
        "rechts" | "right" | "pfeilrechts" => Key::Right,
        "pageup" | "bildauf" | "bildhoch" => Key::PageUp,
        "pagedown" | "bildab" | "bildrunter" => Key::PageDown,
        "home" | "pos1" | "anfang" => Key::Home,
        "end" | "ende" => Key::End,
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_lowercase() => Key::Letter(c),
                (Some(c), None) if c.is_ascii_digit() => Key::Digit(c as u8 - b'0'),
                (Some('f'), Some(_)) => {
                    let n: u8 = other[1..].parse().ok()?;
                    if (1..=12).contains(&n) {
                        Key::F(n)
                    } else {
                        return None;
                    }
                }
                _ => return None,
            }
        }
    };
    Some(key)
}

/// Liest eine Kombination aus Wörtern: Zusatztasten, dann genau eine Taste (z. B. `strg`, `c`).
pub fn combo_from_words(words: &[&str]) -> Option<KeyCombo> {
    let (mut ctrl, mut shift, mut alt) = (false, false, false);
    let mut key = None;
    for word in words {
        let word = plain(word);
        if word.is_empty() {
            continue;
        }
        if let Some((c, s, a)) = modifier(&word) {
            ctrl |= c;
            shift |= s;
            alt |= a;
        } else if key.is_none() {
            key = Some(key_from_word(&word)?);
        } else {
            return None;
        }
    }
    Some(KeyCombo::new(ctrl, shift, alt, key?))
}

/// Liest eine eingetippte Kombination wie „Strg+Umschalt+T“, „ctrl+e“, „F5“.
pub fn parse_combo(text: &str) -> Option<KeyCombo> {
    let parts: Vec<&str> = text.split(['+', ' ']).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    combo_from_words(&parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_combos_are_read() {
        assert_eq!(parse_combo("ctrl+shift+t"), Some(KeyCombo::new(true, true, false, Key::Letter('t'))));
        assert_eq!(parse_combo("Strg + C"), Some(KeyCombo::ctrl(Key::Letter('c'))));
        assert_eq!(parse_combo("Alt+Pfeilhoch"), Some(KeyCombo::new(false, false, true, Key::Up)));
        assert_eq!(parse_combo("F5"), Some(KeyCombo::key(Key::F(5))));
        assert_eq!(parse_combo("enter"), Some(KeyCombo::key(Key::Enter)));
        assert_eq!(parse_combo("ctrl+3"), Some(KeyCombo::ctrl(Key::Digit(3))));
    }

    #[test]
    fn garbage_is_rejected() {
        assert_eq!(parse_combo(""), None);
        assert_eq!(parse_combo("strg"), None, "nur Zusatztaste");
        assert_eq!(parse_combo("strg+a+b"), None, "zwei Tasten");
        assert_eq!(parse_combo("strg+f13"), None);
        assert_eq!(parse_combo("strg+blubb"), None);
        assert_eq!(parse_combo("win+d"), None, "die Windows-Taste gibt es nicht");
    }

    #[test]
    fn labels_are_readable() {
        assert_eq!(KeyCombo::new(true, true, false, Key::Letter('t')).label(), "Strg+Umschalt+T");
        assert_eq!(KeyCombo::key(Key::Enter).label(), "Enter");
        assert_eq!(KeyCombo::key(Key::F(5)).label(), "F5");
        assert_eq!(KeyCombo::ctrl(Key::Digit(3)).label(), "Strg+3");
    }

    #[test]
    fn alt_f4_is_blocked_everything_else_is_not() {
        assert!(parse_combo("alt+f4").unwrap().is_blocked());
        assert!(!parse_combo("ctrl+f4").unwrap().is_blocked());
        assert!(!parse_combo("alt+tab").unwrap().is_blocked());
        assert!(!KeyCombo::ctrl(Key::Letter('w')).is_blocked());
    }

    #[test]
    fn words_with_umlauts_are_understood() {
        assert_eq!(key_from_word("Rücktaste"), Some(Key::Backspace));
        assert_eq!(key_from_word("Bild-ab"), None);
        assert!(is_modifier_word("Strg"));
        assert!(is_modifier_word("Umschalt"));
        assert!(!is_modifier_word("enter"));
    }
}
