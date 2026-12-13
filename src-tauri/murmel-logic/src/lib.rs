//! Reine Logik von Murmel, ohne Tauri und ohne Android: auf dem Host testbar.

mod backup;
mod commands;
mod feedback;
mod launch;
mod mode;
mod schedule;
mod shelly;
mod selftest;
mod silence;
mod windows;

pub use commands::{
    best_app_match, match_devices, parse_commands, supported_on_android, supported_on_windows, route, strip_keyword, Command, Parsed, Route, RouteConfig,
    SettingsPage, Switch,
};
pub use silence::{frames_for_secs, SilenceTimer};
pub use selftest::{parse_request, BackupSpec, FeedbackSpec, LinkSpec, ShellySpec, Request as SelftestRequest, TranscribeRequest};
pub use windows::{close_target, ready_for_power_dialog, is_minimize_only, is_shell_window, pick_window, CloseDecision, WindowInfo};
pub use launch::{browser_command, parse_start_apps, pick_launch, settings_uri, LaunchEntry};
pub use mode::CommandMode;
pub use feedback::{pick_voice, VoiceCandidate, bubble_kind, chirp_samples, pick_phrase, spoken_text, wav_bytes, CHIRP_RATE};
pub use shelly::{digest_field, digest_header, parse_status, switch_path};
pub use schedule::{describe_alarm, seconds_until_alarm, Fired, Item, LocalTime, Schedule};
pub use backup::{decrypt as backup_decrypt, encrypt as backup_encrypt, missing_keys, MIN_PASSWORD_CHARS};
