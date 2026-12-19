//! Merkt sich, ob Murmel gerade etwas Langes vorgelesen hat (Kalender-Treffer). Ein bloßes „Stopp“
//! kurz danach meint das Vorlesen und soll nicht die Musik umschalten.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// So lange nach dem Vorlesen gilt ein bloßes „Stopp“ dem Vorlesen.
const RECENT_SECONDS: u64 = 90;

static LONG_SPEECH_AT: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Murmel liest jetzt etwas Langes vor.
pub fn mark_long_speech() {
    LONG_SPEECH_AT.store(now(), Ordering::SeqCst);
}

/// Wurde in den letzten 90 Sekunden etwas Langes vorgelesen?
pub fn long_speech_recent() -> bool {
    let at = LONG_SPEECH_AT.load(Ordering::SeqCst);
    at != 0 && now().saturating_sub(at) < RECENT_SECONDS
}

/// Das „Stopp“ hat sein Ziel getroffen: ab jetzt wieder normal.
pub fn clear() {
    LONG_SPEECH_AT.store(0, Ordering::SeqCst);
}
