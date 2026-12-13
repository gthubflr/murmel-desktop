//! Verschlüsselung der Sicherungsdatei, kompatibel mit Android (`SettingsBackup.kt`).
//! Aufbau: `"MURMEL1"` + Salz (16) + IV (12) + AES-256-GCM-Daten mit angehängtem 16-Byte-Tag,
//! `"MURMEL1"` als zusätzlich authentifizierte Daten. Schlüssel: PBKDF2-HMAC-SHA256, 200 000 Runden.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};

const MAGIC: &[u8] = b"MURMEL1";
const SALT_LEN: usize = 16;
const IV_LEN: usize = 12;
const TAG_LEN: usize = 16;
const ROUNDS: u32 = 200_000;

fn key(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), salt, ROUNDS, &mut key);
    key
}

/// Kürzestes erlaubtes Passwort (Zeichen).
pub const MIN_PASSWORD_CHARS: usize = 6;

/// Verschlüsselt `plain` mit dem Passwort. Salz und IV sind zufällig.
pub fn encrypt(plain: &[u8], password: &str) -> Vec<u8> {
    let mut salt = [0u8; SALT_LEN];
    let mut iv = [0u8; IV_LEN];
    // Ohne Zufall wäre die Verschlüsselung wertlos: lieber abbrechen als schwach verschlüsseln.
    getrandom::getrandom(&mut salt).expect("Zufallszahlen nicht verfügbar");
    getrandom::getrandom(&mut iv).expect("Zufallszahlen nicht verfügbar");
    let cipher = Aes256Gcm::new_from_slice(&key(password, &salt)).expect("Schlüssellänge");
    let data = cipher
        .encrypt(Nonce::from_slice(&iv), Payload { msg: plain, aad: MAGIC })
        .expect("Verschlüsselung");
    [MAGIC, &salt, &iv, &data].concat()
}

/// Entschlüsselt eine Sicherung. `None` bei falschem Passwort, fremder oder beschädigter Datei.
pub fn decrypt(data: &[u8], password: &str) -> Option<Vec<u8>> {
    if data.len() < MAGIC.len() + SALT_LEN + IV_LEN + TAG_LEN || !data.starts_with(MAGIC) {
        return None;
    }
    let salt = &data[MAGIC.len()..MAGIC.len() + SALT_LEN];
    let iv = &data[MAGIC.len() + SALT_LEN..MAGIC.len() + SALT_LEN + IV_LEN];
    let body = &data[MAGIC.len() + SALT_LEN + IV_LEN..];
    let cipher = Aes256Gcm::new_from_slice(&key(password, salt)).ok()?;
    cipher
        .decrypt(Nonce::from_slice(iv), Payload { msg: body, aad: MAGIC })
        .ok()
}

/// Welche der `keys` fehlen im Abschnitt `section` der Sicherung (JSON)? Fehlt ein Feld, stammt die
/// Sicherung von einem System, das es nicht kennt (z. B. Android ohne Verknüpfungen): beim
/// Import bleibt dann der bisherige Wert erhalten, statt durch den Standard ersetzt zu werden.
pub fn missing_keys(json: &str, section: &str, keys: &[&str]) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    let object = value.get(section).and_then(|v| v.as_object());
    keys.iter()
        .filter(|key| object.is_none_or(|o| !o.contains_key(**key)))
        .map(|key| key.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANDROID_SAMPLE: &[u8] = include_bytes!("../tests/fixtures/android_backup_sample.bin");
    const ANDROID_UMLAUT: &[u8] = include_bytes!("../tests/fixtures/android_backup_umlaut.bin");

    #[test]
    fn missing_keys_are_reported() {
        let json = r#"{"format":1,"murmel":{"keyword":"Computer","shellys":[]},"model":""}"#;
        assert_eq!(
            missing_keys(json, "murmel", &["links", "keyword", "clock_app"]),
            vec!["links".to_string(), "clock_app".to_string()]
        );
        assert!(missing_keys(json, "murmel", &["keyword", "shellys"]).is_empty());
    }

    #[test]
    fn missing_keys_with_a_broken_section_or_json_reports_everything() {
        assert_eq!(missing_keys("{kaputt", "murmel", &["links"]), vec!["links".to_string()]);
        assert_eq!(missing_keys(r#"{"model":""}"#, "murmel", &["links"]), vec!["links".to_string()]);
    }

    #[test]
    fn round_trip() {
        let encrypted = encrypt(b"geheime Einstellungen", "passwort1");
        assert_eq!(decrypt(&encrypted, "passwort1").as_deref(), Some(&b"geheime Einstellungen"[..]));
    }

    #[test]
    fn file_starts_with_the_magic_and_has_the_expected_size() {
        let encrypted = encrypt(b"abc", "passwort1");
        assert_eq!(&encrypted[..7], b"MURMEL1");
        // Kopf 7 + Salz 16 + IV 12 + Daten 3 + Tag 16
        assert_eq!(encrypted.len(), 7 + 16 + 12 + 3 + 16);
    }

    #[test]
    fn wrong_password_is_rejected() {
        let encrypted = encrypt(b"abc", "passwort1");
        assert_eq!(decrypt(&encrypted, "passwort2"), None);
        assert_eq!(decrypt(&encrypted, ""), None);
    }

    #[test]
    fn foreign_truncated_and_changed_files_are_rejected() {
        assert_eq!(decrypt(b"hallo", "passwort1"), None);
        assert_eq!(decrypt(b"", "passwort1"), None);
        let encrypted = encrypt(b"abc", "passwort1");
        assert_eq!(decrypt(&encrypted[..encrypted.len() - 5], "passwort1"), None);
        let mut changed = encrypted.clone();
        let last = changed.len() - 1;
        changed[last] ^= 1;
        assert_eq!(decrypt(&changed, "passwort1"), None);
        let mut wrong_magic = encrypted;
        wrong_magic[0] = b'X';
        assert_eq!(decrypt(&wrong_magic, "passwort1"), None);
    }

    #[test]
    fn two_encryptions_of_the_same_text_differ() {
        assert_ne!(encrypt(b"abc", "passwort1"), encrypt(b"abc", "passwort1"));
    }

    #[test]
    fn reads_a_file_made_the_android_way() {
        let plain = decrypt(ANDROID_SAMPLE, "testpasswort").expect("Android-Datei lesbar");
        assert_eq!(
            String::from_utf8(plain).unwrap(),
            r#"{"format":1,"murmel":{"keyword":"Computer"},"model":""}"#
        );
        assert_eq!(decrypt(ANDROID_SAMPLE, "falsch"), None);
    }

    #[test]
    fn passwords_and_texts_with_umlauts_work_like_on_android() {
        let plain = decrypt(ANDROID_UMLAUT, "Käse-ß-Ü").expect("Umlaut-Passwort");
        assert_eq!(String::from_utf8(plain).unwrap(), "ünïcode ✓ Größe");
        let encrypted = encrypt("Größe ✓".as_bytes(), "Käse-ß-Ü");
        assert_eq!(
            String::from_utf8(decrypt(&encrypted, "Käse-ß-Ü").unwrap()).unwrap(),
            "Größe ✓"
        );
    }
}
