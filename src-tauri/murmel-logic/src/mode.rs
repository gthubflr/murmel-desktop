//! Merker „diese Aufnahme ist ein Befehl“: wird beim Start der Aufnahme (Tastenkürzel
//! Befehlsmodus) gesetzt und beim Auswerten des Satzes einmal gelesen und zurückgesetzt.

use std::sync::atomic::{AtomicBool, Ordering};

pub struct CommandMode {
    flag: AtomicBool,
}

impl CommandMode {
    pub const fn new() -> Self {
        Self { flag: AtomicBool::new(false) }
    }

    /// Setzt den Merker (`false` löscht ihn, z. B. beim Start einer normalen Aufnahme).
    pub fn set(&self, on: bool) {
        self.flag.store(on, Ordering::SeqCst);
    }

    /// Liest den Merker und setzt ihn zurück.
    pub fn take(&self) -> bool {
        self.flag.swap(false, Ordering::SeqCst)
    }
}

impl Default for CommandMode {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_cleared() {
        assert!(!CommandMode::new().take());
    }

    #[test]
    fn take_reads_once_and_clears() {
        let mode = CommandMode::new();
        mode.set(true);
        assert!(mode.take());
        assert!(!mode.take());
    }

    #[test]
    fn a_normal_recording_clears_a_stale_flag() {
        let mode = CommandMode::new();
        mode.set(true);
        mode.set(false);
        assert!(!mode.take());
    }
}
