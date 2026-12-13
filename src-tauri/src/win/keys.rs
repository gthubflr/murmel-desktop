//! Tastendrücke per `SendInput`: Medien- und Lautstärketasten und die Kürzel für Desktop,
//! Zurück, Screenshot, Fensterwechsel.

use std::mem::size_of;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_D, VK_F4, VK_LEFT, VK_LWIN, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MENU, VK_S, VK_SHIFT, VK_TAB, VK_VOLUME_DOWN,
    VK_VOLUME_UP,
};

fn key_input(key: VIRTUAL_KEY, up: bool) -> INPUT {
    // Pfeiltasten, Medien- und Lautstärketasten gelten als „erweitert“.
    let extended = matches!(
        key,
        VK_LEFT | VK_MEDIA_NEXT_TRACK | VK_MEDIA_PLAY_PAUSE | VK_MEDIA_PREV_TRACK | VK_VOLUME_UP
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
