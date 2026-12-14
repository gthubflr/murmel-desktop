//! Timer und Wecker für die Oberfläche (Windows): Liste, Löschen, Klingeln stoppen, Ton probieren.
//! Auf anderen Systemen gibt es nichts zu zeigen.

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;

/// Ein Timer oder Wecker in der Liste.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ScheduleEntry {
    pub id: u32,
    /// `timer` oder `alarm`.
    pub kind: String,
    /// Beschriftung, z. B. „Wecker Mittwoch, 07:00 Uhr, jede Woche“.
    pub label: String,
    /// Sekunden bis zum Klingeln (bei pausierten Timern der Rest).
    pub remaining_secs: u32,
    pub paused: bool,
}

#[tauri::command]
#[specta::specta]
pub fn list_schedule() -> Vec<ScheduleEntry> {
    #[cfg(windows)]
    {
        crate::timers::entries()
            .into_iter()
            .map(|e| ScheduleEntry {
                id: e.id,
                kind: if e.is_timer { "timer" } else { "alarm" }.to_string(),
                label: e.label,
                remaining_secs: e.remaining_secs,
                paused: e.paused,
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[tauri::command]
#[specta::specta]
pub fn delete_schedule_item(id: u32) -> bool {
    #[cfg(windows)]
    {
        crate::timers::delete_item(id)
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        false
    }
}

#[tauri::command]
#[specta::specta]
pub fn clear_schedule() -> u32 {
    #[cfg(windows)]
    {
        crate::timers::clear_all() as u32
    }
    #[cfg(not(windows))]
    {
        0
    }
}

#[tauri::command]
#[specta::specta]
pub fn stop_ringing() -> bool {
    #[cfg(windows)]
    {
        crate::timers::stop_ringing()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[tauri::command]
#[specta::specta]
pub fn test_ring(app: AppHandle) {
    #[cfg(windows)]
    {
        crate::timers::test_ring(&app);
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}
