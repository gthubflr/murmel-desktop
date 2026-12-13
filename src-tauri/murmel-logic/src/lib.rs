//! Reine Logik von Murmel, ohne Tauri und ohne Android: auf dem Host testbar.

mod commands;
mod selftest;
mod silence;

pub use commands::{
    best_app_match, match_devices, parse_commands, supported_on_android, supported_on_windows, route, strip_keyword, Command, Parsed, Route, RouteConfig,
    SettingsPage, Switch,
};
pub use silence::{frames_for_secs, SilenceTimer};
pub use selftest::{parse_request, Request as SelftestRequest, TranscribeRequest};
