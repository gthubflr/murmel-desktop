//! Reine Logik von Murmel, ohne Tauri und ohne Android: auf dem Host testbar.

mod backup;
mod calendar;
pub mod calendar_db;
#[cfg(feature = "sqlite")]
pub mod thunderbird_db;
mod commands;
mod feedback;
mod kasa;
mod tapo;
mod keycombo;
mod launch;
mod mode;
mod schedule;
mod shelly;
mod selftest;
mod silence;
mod textedit;
mod ocr;
mod translate;
mod windows;

pub use commands::{
    countdown_text, days_label, best_app_match, match_devices, parse_commands, supported_on_android, supported_on_windows, route, strip_keyword, Command, Parsed, Route, RouteConfig,
    ScrollAmount, SettingsPage, Switch, TextNav,
};
pub use calendar::DateSpec;
pub use silence::{frames_for_secs, SilenceTimer};
pub use selftest::{parse_request, BackupSpec, FeedbackSpec, KasaSpec, LinkSpec, RingSpec, ShellySpec, Request as SelftestRequest, TranscribeRequest};
pub use windows::{close_target, ready_for_power_dialog, is_minimize_only, is_shell_window, pick_window, CloseDecision, WindowInfo};
pub use launch::{search_url, browser_command, parse_start_apps, pick_launch, settings_uri, LaunchEntry};
pub use keycombo::{combo_from_words, is_modifier_word, key_from_word, parse_combo, Key, KeyCombo};
pub use kasa::{qualify_host, net_hosts as search_net_hosts, parse_search_net, directed_broadcast as kasa_directed_broadcast, is_search_address as kasa_is_search_address, decrypt as kasa_decrypt, encrypt as kasa_encrypt, normalize_mac, parse_sysinfo as kasa_parse_sysinfo, relay_ok as kasa_relay_ok, relay_request as kasa_relay_request, tcp_body_len as kasa_tcp_body_len, tcp_frame as kasa_tcp_frame, udp_frame as kasa_udp_frame, KasaInfo, PORT as KASA_PORT, SYSINFO_REQUEST as KASA_SYSINFO_REQUEST};
pub use mode::CommandMode;
pub use textedit::{edit_text, text_action, Edit, TextAction};
pub use feedback::{alarm_samples, pick_voice, VoiceCandidate, bubble_kind, chirp_samples, pick_phrase, spoken_text, wav_bytes, CHIRP_RATE};
pub use shelly::{info_id as shelly_info_id, digest_field, digest_header, parse_status, switch_path};
pub use schedule::{describe_alarm, seconds_until_alarm, Fired, Item, LocalTime, Schedule};
pub use backup::{decrypt as backup_decrypt, encrypt as backup_encrypt, missing_keys, MIN_PASSWORD_CHARS};
pub use tapo::{discovery_query as tapo_discovery_query, parse_discovery as tapo_parse_discovery, Found as TapoFound, DISCOVERY_PORTS as TAPO_DISCOVERY_PORTS, new_seed as tapo_new_seed, auth_hash as tapo_auth_hash, match_handshake1 as tapo_match_handshake1, parse_info as tapo_parse_info, response_ok as tapo_response_ok, switch_request as tapo_switch_request, Matched as TapoMatched, Session as TapoSession, INFO_REQUEST as TAPO_INFO_REQUEST, PORT as TAPO_PORT};
pub use ocr::{catalog as ocr_catalog, validate_model_id as ocr_validate_model_id, sha256_hex as ocr_sha256_hex, lines_from_texts as ocr_lines_from_texts, total_size as ocr_total_size, OcrEntry, OcrFile};
pub use translate::{split_sentences, conversation_turn, nllb_code, plan as translate_plan, plan_text as translate_plan_text, sanitize_pair, source_languages as translate_source_languages, target_languages as translate_target_languages, Plan as TranslatePlan, Reason as TranslateReason, SttCaps, TextCaps};
