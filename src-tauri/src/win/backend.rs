//! Befehlsausführung unter Windows 11. Gerüst: die Bausteine kommen in den folgenden Aufgaben.

use crate::murmel_settings::MurmelSettings;
use crate::voice_commands::CommandBackend;
use murmel_logic::{supported_on_windows, Command};
use tauri::AppHandle;

pub struct WindowsBackend;

impl CommandBackend for WindowsBackend {
    fn execute(
        &self,
        _app: &AppHandle,
        _settings: &MurmelSettings,
        command: &Command,
    ) -> Result<String, String> {
        if !supported_on_windows(command) {
            return Err("Das gibt es auf diesem Gerät nicht".to_string());
        }
        Err("Noch nicht umgesetzt".to_string())
    }

    fn take_command_flag(&self, _app: &AppHandle) -> bool {
        false
    }

    fn send_feedback(&self, _app: &AppHandle, _settings: &MurmelSettings, _kind: &str, _text: &str) {
        // Blase, Töne und Stimme folgen in Aufgabe 8.
    }
}
