//! Tastendrücke per `SendInput`: Medien- und Lautstärketasten und die Kürzel für Desktop,
//! Zurück, Screenshot, Fensterwechsel.

use std::mem::size_of;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY, VK_D, VK_F4, VK_LEFT, VK_LWIN, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MENU, VK_S, VK_SHIFT, VK_TAB, VK_VOLUME_DOWN,
    VK_VOLUME_UP, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_HOME, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP,
};

fn key_input(key: VIRTUAL_KEY, up: bool) -> INPUT {
    // Pfeiltasten, Medien- und Lautstärketasten gelten als „erweitert“.
    let extended = matches!(
        key,
        VK_LEFT | VK_UP | VK_DOWN | VK_RIGHT | VK_PRIOR | VK_NEXT | VK_HOME | VK_END | VK_DELETE
            | VK_MEDIA_NEXT_TRACK | VK_MEDIA_PLAY_PAUSE | VK_MEDIA_PREV_TRACK | VK_VOLUME_UP
            | VK_VOLUME_DOWN
    );
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Drückt alle Tasten nacheinander herunter und lässt sie in umgekehrter Reihenfolge los.
pub fn press(keys: &[VIRTUAL_KEY]) -> Result<(), String> {
    let mut inputs: Vec<INPUT> = keys.iter().map(|&k| key_input(k, false)).collect();
    inputs.extend(keys.iter().rev().map(|&k| key_input(k, true)));
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows hat die Tasten nicht angenommen".to_string())
    }
}

pub fn media_play_pause() -> Result<(), String> {
    press(&[VK_MEDIA_PLAY_PAUSE])
}
pub fn media_next() -> Result<(), String> {
    press(&[VK_MEDIA_NEXT_TRACK])
}
pub fn media_previous() -> Result<(), String> {
    press(&[VK_MEDIA_PREV_TRACK])
}
pub fn volume_up() -> Result<(), String> {
    press(&[VK_VOLUME_UP])
}
pub fn volume_down() -> Result<(), String> {
    press(&[VK_VOLUME_DOWN])
}
/// Desktop zeigen (Win+D).
/// Tippt die Windows-Taste (öffnet das Startmenü).
pub fn win_tap() -> Result<(), String> {
    press(&[VK_LWIN])
}

pub fn win_d() -> Result<(), String> {
    press(&[VK_LWIN, VK_D])
}
/// Zurück (Alt+Links).
pub fn alt_left() -> Result<(), String> {
    press(&[VK_MENU, VK_LEFT])
}
/// Bildschirmausschnitt (Win+Umschalt+S).
pub fn win_shift_s() -> Result<(), String> {
    press(&[VK_LWIN, VK_SHIFT, VK_S])
}
/// Zum zuletzt benutzten Fenster (Alt+Tab).
pub fn alt_tab() -> Result<(), String> {
    press(&[VK_MENU, VK_TAB])
}
/// Alt+F4: auf dem Desktop öffnet das den Herunterfahren-Dialog.
pub fn alt_f4() -> Result<(), String> {
    press(&[VK_MENU, VK_F4])
}
/// Kurzer Alt-Druck: erlaubt danach `SetForegroundWindow` (Windows sperrt sonst Fenster,
/// die sich ungefragt nach vorn holen).
pub fn tap_alt() -> Result<(), String> {
    press(&[VK_MENU])
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows hat die Eingabe nicht angenommen".to_string())
    }
}

/// Windows-Tastencode einer Taste.
fn virtual_key(key: murmel_logic::Key) -> VIRTUAL_KEY {
    use murmel_logic::Key;
    VIRTUAL_KEY(match key {
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Tab => 0x09,
        Key::Space => 0x20,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::Up => 0x26,
        Key::Down => 0x28,
        Key::Left => 0x25,
        Key::Right => 0x27,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::F(n) => 0x6F + u16::from(n),
        Key::Letter(c) => u16::from(c.to_ascii_uppercase() as u8),
        Key::Digit(d) => 0x30 + u16::from(d),
    })
}

/// Sendet eine Taste oder Tastenkombination an das vordere Fenster.
pub fn send_combo(combo: &murmel_logic::KeyCombo) -> Result<(), String> {
    if combo.is_blocked() {
        return Err(format!("{} sendet Murmel nicht", combo.label()));
    }
    let mut keys: Vec<VIRTUAL_KEY> = Vec::new();
    if combo.ctrl {
        keys.push(VK_CONTROL);
    }
    if combo.shift {
        keys.push(VK_SHIFT);
    }
    if combo.alt {
        keys.push(VK_MENU);
    }
    keys.push(virtual_key(combo.key));
    press(&keys)
}

/// Tippt Text Zeichen für Zeichen (auch Umlaute) in das Fenster mit dem Fokus.
pub fn type_text(text: &str) -> Result<(), String> {
    let mut inputs: Vec<INPUT> = Vec::new();
    for unit in text.encode_utf16() {
        for up in [false, true] {
            let flags = if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE };
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                },
            });
        }
    }
    send(&inputs)
}

/// Dreht das Mausrad: das Fenster unter dem Mauszeiger scrollt. `notches` Rastungen (je 120).
pub fn scroll(down: bool, notches: i32) -> Result<(), String> {
    let delta: i32 = if down { -120 * notches } else { 120 * notches };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: delta as u32, dwFlags: MOUSEEVENTF_WHEEL, time: 0, dwExtraInfo: 0 },
        },
    };
    send(&[input])
}

/// Dreht das Mausrad über der Mitte des Vordergrundfensters. Windows liefert das Rad an das Fenster
/// unter dem Mauszeiger; läge der Zeiger woanders (z. B. auf der Folienleiste oder in einem anderen
/// Fenster), würde das Falsche scrollen. Der Zeiger kehrt danach an seinen Platz zurück.
pub fn scroll_foreground(down: bool, notches: i32) -> Result<(), String> {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, GetWindowRect, SetCursorPos};
    unsafe {
        let mut old = POINT::default();
        let have_old = GetCursorPos(&mut old).is_ok();
        let mut rect = RECT::default();
        if GetWindowRect(GetForegroundWindow(), &mut rect).is_ok() && rect.right > rect.left {
            let _ = SetCursorPos((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let result = scroll(down, notches);
        std::thread::sleep(std::time::Duration::from_millis(60));
        if have_old {
            let _ = SetCursorPos(old.x, old.y);
        }
        result
    }
}

/// Drückt „Bild hoch“ oder „Bild runter“ `times`-mal (Seite bzw. Folie weiter).
pub fn page(down: bool, times: u32, pause_ms: u64) -> Result<(), String> {
    let key = if down { VK_NEXT } else { VK_PRIOR };
    for _ in 0..times {
        press(&[key])?;
        if pause_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(pause_ms));
        }
    }
    Ok(())
}
