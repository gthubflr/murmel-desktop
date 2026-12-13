//! Protokoll für den Selbsttest: solange er nicht eingeschaltet ist, passiert nichts.
//! Die Zeilen gehen an eine Datei und an stderr, damit ein Skript sie lesen kann.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static TARGET: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Testhaken über Umgebungsvariablen (`MURMEL_*`): nur in Test-Builds (`--features selftest`)
/// wirksam, im fertigen Paket immer `None`.
pub fn test_env(name: &str) -> Option<String> {
    if cfg!(feature = "selftest") {
        std::env::var(name).ok()
    } else {
        None
    }
}

/// Schaltet das Protokoll ein und legt die Datei neu an.
pub fn enable(path: PathBuf) {
    let _ = std::fs::write(&path, b"");
    if let Ok(mut target) = TARGET.lock() {
        *target = Some(path);
    }
}

/// Eine Zeile `selftest: …` ins Protokoll (nur wenn eingeschaltet).
pub fn line(text: &str) {
    let Ok(target) = TARGET.lock() else { return };
    let Some(path) = target.as_ref() else { return };
    eprintln!("selftest: {text}");
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
        let _ = writeln!(file, "selftest: {text}");
    }
}
