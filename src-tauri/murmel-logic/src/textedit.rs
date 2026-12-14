//! Textbearbeitung im Feld mit Fokus (für Android, wo es keine Tastatur gibt): aus Feldtext und
//! Auswahl den neuen Text berechnen. Alle Positionen sind UTF-16-Einheiten, wie sie Android
//! meldet; Umlaute und Emojis bleiben dadurch heil.

use crate::commands::Command;
use crate::keycombo::{Key, KeyCombo};

/// Was mit dem Textfeld geschehen soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAction {
    SelectAll,
    Copy,
    Paste,
    Cut,
    /// Zeichen vor dem Cursor (oder die Auswahl) löschen.
    Backspace,
    /// Zeichen nach dem Cursor (oder die Auswahl) löschen.
    Delete,
    /// Die letzten `n` Wörter vor dem Cursor löschen.
    DeleteWords(u32),
    Space,
    /// Zeilenumbruch einfügen.
    NewLine,
    /// Enter-Taste (bestätigen, Suche abschicken).
    Enter,
    /// Den ganzen Text löschen.
    Clear,
}

/// Welche Textaktion ein Befehl auf Android ist. `None`, wenn er keine ist.
pub fn text_action(command: &Command) -> Option<TextAction> {
    match command {
        Command::ClearText => Some(TextAction::Clear),
        Command::DeleteWords(n) => Some(TextAction::DeleteWords(*n)),
        Command::Keys { combo, label } => {
            let KeyCombo { ctrl, shift, alt, key } = *combo;
            if shift || alt {
                return None;
            }
            match (ctrl, key) {
                (true, Key::Letter('a')) => Some(TextAction::SelectAll),
                (true, Key::Letter('c')) => Some(TextAction::Copy),
                (true, Key::Letter('v')) => Some(TextAction::Paste),
                (true, Key::Letter('x')) => Some(TextAction::Cut),
                (true, Key::Backspace) => Some(TextAction::DeleteWords(1)),
                (false, Key::Backspace) => Some(TextAction::Backspace),
                (false, Key::Delete) => Some(TextAction::Delete),
                (false, Key::Space) => Some(TextAction::Space),
                // „neue Zeile“ fügt einen Umbruch ein, „Enter“ bestätigt.
                (false, Key::Enter) if label == "Neue Zeile" => Some(TextAction::NewLine),
                (false, Key::Enter) => Some(TextAction::Enter),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Neuer Feldtext mit Auswahl (UTF-16-Einheiten).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

fn is_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

fn is_high(unit: u16) -> bool {
    (0xD800..0xDC00).contains(&unit)
}

fn is_low(unit: u16) -> bool {
    (0xDC00..0xE000).contains(&unit)
}

fn finish(units: Vec<u16>, cursor: usize) -> Edit {
    Edit { text: String::from_utf16_lossy(&units), start: cursor, end: cursor }
}

/// Berechnet den neuen Text. `start` und `end` sind die Auswahl (negativ = unbekannt: Cursor am
/// Ende). `None` für Aktionen, die kein Text ändern (Kopieren, Einfügen, Ausschneiden, Enter).
pub fn edit_text(action: TextAction, text: &str, start: i32, end: i32) -> Option<Edit> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let len = units.len();
    let at = |value: i32, fallback: usize| if value >= 0 { (value as usize).min(len) } else { fallback };
    let a = at(start, len);
    let b = at(end, a);
    let (from, to) = (a.min(b), a.max(b));

    let replace = |insert: &[u16]| {
        let mut out = units[..from].to_vec();
        out.extend_from_slice(insert);
        out.extend_from_slice(&units[to..]);
        finish(out, from + insert.len())
    };
    let cut = |from: usize, to: usize| {
        let mut out = units[..from].to_vec();
        out.extend_from_slice(&units[to..]);
        finish(out, from)
    };

    match action {
        TextAction::SelectAll => Some(Edit { text: text.to_string(), start: 0, end: len }),
        TextAction::Copy | TextAction::Paste | TextAction::Cut | TextAction::Enter => None,
        TextAction::Clear => Some(finish(Vec::new(), 0)),
        TextAction::Space => Some(replace(&[u16::from(b' ')])),
        TextAction::NewLine => Some(replace(&[u16::from(b'\n')])),
        TextAction::Backspace => {
            if from != to {
                return Some(cut(from, to));
            }
            if from == 0 {
                return Some(finish(units, 0));
            }
            let mut first = from - 1;
            if is_low(units[first]) && first > 0 && is_high(units[first - 1]) {
                first -= 1;
            }
            Some(cut(first, from))
        }
        TextAction::Delete => {
            if from != to {
                return Some(cut(from, to));
            }
            if from >= len {
                return Some(finish(units, from));
            }
            let mut last = from + 1;
            if is_high(units[from]) && last < len && is_low(units[last]) {
                last += 1;
            }
            Some(cut(from, last))
        }
        TextAction::DeleteWords(n) => {
            let mut words = n.max(1);
            // Eine Auswahl zählt als ein Wort: sie fällt weg, die Suche geht ab ihrem Anfang weiter.
            let mut pos = from;
            if from != to {
                words -= 1;
            }
            while words > 0 && pos > 0 {
                while pos > 0 && is_space(units[pos - 1]) {
                    pos -= 1;
                }
                while pos > 0 && !is_space(units[pos - 1]) {
                    pos -= 1;
                }
                words -= 1;
            }
            let mut out = units[..pos].to_vec();
            out.extend_from_slice(&units[to..]);
            Some(finish(out, pos))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::parse_commands;

    fn edit(action: TextAction, text: &str, start: i32, end: i32) -> (String, usize, usize) {
        let e = edit_text(action, text, start, end).expect("Textänderung");
        (e.text, e.start, e.end)
    }

    #[test]
    fn select_all_keeps_the_text() {
        assert_eq!(edit(TextAction::SelectAll, "Hallo Welt", 3, 3), ("Hallo Welt".into(), 0, 10));
        assert_eq!(edit(TextAction::SelectAll, "", -1, -1), ("".into(), 0, 0));
    }

    #[test]
    fn backspace_and_delete_work_at_the_cursor() {
        assert_eq!(edit(TextAction::Backspace, "Hallo", 5, 5), ("Hall".into(), 4, 4));
        assert_eq!(edit(TextAction::Backspace, "Hallo", -1, -1), ("Hall".into(), 4, 4), "unbekannter Cursor = Ende");
        assert_eq!(edit(TextAction::Backspace, "Hallo", 0, 0), ("Hallo".into(), 0, 0));
        assert_eq!(edit(TextAction::Delete, "Hallo", 0, 0), ("allo".into(), 0, 0));
        assert_eq!(edit(TextAction::Delete, "Hallo", 5, 5), ("Hallo".into(), 5, 5));
        assert_eq!(edit(TextAction::Backspace, "Hallo", 1, 3), ("Hlo".into(), 1, 1), "löscht die Auswahl");
        assert_eq!(edit(TextAction::Delete, "Hallo", 3, 1), ("Hlo".into(), 1, 1), "Auswahl auch rückwärts");
    }

    #[test]
    fn emojis_are_removed_whole() {
        assert_eq!(edit(TextAction::Backspace, "a😀", 3, 3), ("a".into(), 1, 1));
        assert_eq!(edit(TextAction::Delete, "😀b", 0, 0), ("b".into(), 0, 0));
        assert_eq!(edit(TextAction::Backspace, "Grüße", 5, 5), ("Grüß".into(), 4, 4), "Umlaute zählen eine Einheit");
    }

    #[test]
    fn space_and_new_line_replace_the_selection() {
        assert_eq!(edit(TextAction::Space, "ab", 1, 1), ("a b".into(), 2, 2));
        assert_eq!(edit(TextAction::NewLine, "abc", 1, 2), ("a\nc".into(), 2, 2));
        assert_eq!(edit(TextAction::Space, "", -1, -1), (" ".into(), 1, 1));
    }

    #[test]
    fn clear_empties_the_field() {
        assert_eq!(edit(TextAction::Clear, "viel Text", 2, 4), ("".into(), 0, 0));
    }

    #[test]
    fn last_words_are_deleted_before_the_cursor() {
        assert_eq!(edit(TextAction::DeleteWords(1), "eins zwei drei", 14, 14), ("eins zwei ".into(), 10, 10));
        assert_eq!(edit(TextAction::DeleteWords(2), "eins zwei drei", 14, 14), ("eins ".into(), 5, 5));
        assert_eq!(edit(TextAction::DeleteWords(3), "eins zwei drei", 14, 14), ("".into(), 0, 0));
        assert_eq!(edit(TextAction::DeleteWords(9), "eins zwei drei", 14, 14), ("".into(), 0, 0), "mehr als da sind");
        // Trailing space und Cursor in der Mitte.
        assert_eq!(edit(TextAction::DeleteWords(1), "eins zwei ", 10, 10), ("eins ".into(), 5, 5));
        assert_eq!(edit(TextAction::DeleteWords(1), "eins zwei drei", 9, 9), ("eins  drei".into(), 5, 5));
        assert_eq!(edit(TextAction::DeleteWords(1), "", 0, 0), ("".into(), 0, 0));
        assert_eq!(edit(TextAction::DeleteWords(2), "Äpfel und Größe", -1, -1), ("Äpfel ".into(), 6, 6));
    }

    #[test]
    fn a_selection_counts_as_one_word() {
        assert_eq!(edit(TextAction::DeleteWords(1), "eins zwei drei", 5, 9), ("eins  drei".into(), 5, 5));
        assert_eq!(edit(TextAction::DeleteWords(2), "eins zwei drei", 10, 14), ("eins ".into(), 5, 5), "Auswahl plus ein Wort davor");
    }

    #[test]
    fn clipboard_actions_do_not_change_text() {
        for action in [TextAction::Copy, TextAction::Paste, TextAction::Cut, TextAction::Enter] {
            assert_eq!(edit_text(action, "x", 0, 1), None);
        }
    }

    fn action(text: &str) -> Option<TextAction> {
        match parse_commands(text).commands.as_slice() {
            [command] => text_action(command),
            _ => None,
        }
    }

    #[test]
    fn spoken_commands_map_to_text_actions() {
        assert_eq!(action("alles markieren"), Some(TextAction::SelectAll));
        assert_eq!(action("kopieren"), Some(TextAction::Copy));
        assert_eq!(action("einfügen"), Some(TextAction::Paste));
        assert_eq!(action("ausschneiden"), Some(TextAction::Cut));
        assert_eq!(action("Backspace"), Some(TextAction::Backspace));
        assert_eq!(action("Entf"), Some(TextAction::Delete));
        assert_eq!(action("Leertaste"), Some(TextAction::Space));
        assert_eq!(action("neue Zeile"), Some(TextAction::NewLine));
        assert_eq!(action("Enter"), Some(TextAction::Enter));
        assert_eq!(action("Text löschen"), Some(TextAction::Clear));
        assert_eq!(action("Wort löschen"), Some(TextAction::DeleteWords(1)));
        assert_eq!(action("die letzten drei Wörter löschen"), Some(TextAction::DeleteWords(3)));
        assert_eq!(action("letzte 5 Wörter löschen"), Some(TextAction::DeleteWords(5)));
        assert_eq!(action("letztes Wort löschen"), Some(TextAction::DeleteWords(1)));
        // Nicht auf Android machbar:
        assert_eq!(action("nächster Tab"), None);
        assert_eq!(action("Strg Umschalt T"), None);
        assert_eq!(action("Escape"), None);
    }
}
