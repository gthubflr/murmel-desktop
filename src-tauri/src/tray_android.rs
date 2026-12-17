//! Android: es gibt keinen Tray. Dieselbe Schnittstelle wie `tray.rs`, aber
//! ohne Menü. Gemerkt wird nur der Aufnahmezustand (für `dictation_in_progress`).

use crate::settings;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIconState {
    Idle,
    Recording,
    Transcribing,
}

#[derive(Default)]
pub struct TrayState(Mutex<TrayIconState>);

impl Default for TrayIconState {
    fn default() -> Self {
        TrayIconState::Idle
    }
}

impl TrayState {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppTheme {
    Dark,
    Light,
    Colored,
}

pub fn get_current_theme(_app: &AppHandle) -> AppTheme {
    AppTheme::Dark
}

pub fn get_icon_path(_theme: AppTheme, _state: TrayIconState, _badge: bool) -> &'static str {
    ""
}

pub fn set_tray_state(app: &AppHandle, state: TrayIconState) {
    if let Some(s) = app.try_state::<TrayState>() {
        *s.0.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }
    // Der schwebende Knopf zeigt denselben Zustand wie sonst das Tray-Symbol.
    crate::android_bridge::set_state(
        app,
        match state {
            TrayIconState::Idle => "idle",
            TrayIconState::Recording => "recording",
            TrayIconState::Transcribing => "transcribing",
        },
    );
}

pub fn dictation_in_progress(app: &AppHandle) -> bool {
    app.try_state::<TrayState>()
        .is_some_and(|s| *s.0.lock().unwrap_or_else(|e| e.into_inner()) != TrayIconState::Idle)
}

pub fn refresh_tray_icon(_app: &AppHandle) {}
pub fn update_tray_menu(_app: &AppHandle) {}
pub fn rebuild_tray_menu(_app: &AppHandle) {}
pub fn set_tray_visibility(_app: &AppHandle, _visible: bool) {}
pub fn copy_last_transcript(_app: &AppHandle) {}

pub fn tray_tooltip(_app: &AppHandle) -> String {
    "Murmel".to_string()
}

pub fn tray_enabled(_settings: &settings::AppSettings, _cli: &crate::cli::CliArgs) -> bool {
    false
}

pub fn tray_enabled_for(_app: &AppHandle) -> bool {
    false
}

/// Auf Android startet die App nie "versteckt".
pub fn starts_hidden(_settings: &settings::AppSettings, _cli: &crate::cli::CliArgs) -> bool {
    false
}
