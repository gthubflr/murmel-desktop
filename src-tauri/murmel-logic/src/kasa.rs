//! Kasa-Steckdosen HS100/HS110 (TP-Link, älteres lokales Protokoll ohne Anmeldung).
//! Die Geräte hören auf TCP und UDP Port 9999. Nachrichten sind JSON, mit einem laufenden
//! Schlüssel (Start 171) verschlüsselt: jedes Byte wird mit dem vorigen verschlüsselten Byte
//! verknüpft. Über TCP steht die Länge (4 Byte, groß-endig) davor, über UDP nicht.

/// Anschluss der Geräte (TCP und UDP).
pub const PORT: u16 = 9999;

const START_KEY: u8 = 171;

/// Verschlüsselt eine Nachricht.
pub fn encrypt(plain: &[u8]) -> Vec<u8> {
    let mut key = START_KEY;
    plain
        .iter()
        .map(|&byte| {
            let cipher = byte ^ key;
            key = cipher;
            cipher
        })
        .collect()
}

/// Entschlüsselt eine Nachricht.
pub fn decrypt(cipher: &[u8]) -> Vec<u8> {
    let mut key = START_KEY;
    cipher
        .iter()
        .map(|&byte| {
            let plain = byte ^ key;
            key = byte;
            plain
        })
        .collect()
}

/// Nachricht für TCP: Länge davor, dann verschlüsselt.
pub fn tcp_frame(json: &str) -> Vec<u8> {
    let body = encrypt(json.as_bytes());
    let mut frame = (body.len() as u32).to_be_bytes().to_vec();
    frame.extend(body);
    frame
}

/// Nachricht für UDP (Suche im Netz): verschlüsselt, ohne Länge.
pub fn udp_frame(json: &str) -> Vec<u8> {
    encrypt(json.as_bytes())
}

/// Länge der folgenden TCP-Antwort aus den ersten vier Bytes. Absurd große Werte gelten als Fehler.
pub fn tcp_body_len(header: [u8; 4]) -> Option<usize> {
    let len = u32::from_be_bytes(header) as usize;
    (len > 0 && len <= 64 * 1024).then_some(len)
}

/// Anfrage nach den Gerätedaten (Name, Zustand, MAC-Adresse).
pub const SYSINFO_REQUEST: &str = r#"{"system":{"get_sysinfo":{}}}"#;

/// Befehl zum Ein- oder Ausschalten des Relais.
pub fn relay_request(on: bool) -> String {
    format!(r#"{{"system":{{"set_relay_state":{{"state":{}}}}}}}"#, u8::from(on))
}

/// Die MAC-Adresse auf ihre Hex-Ziffern in Großbuchstaben kürzen: „aa-bb:cc…“ -> „AABBCC…“.
pub fn normalize_mac(mac: &str) -> String {
    mac.chars().filter(char::is_ascii_hexdigit).map(|c| c.to_ascii_uppercase()).collect()
}

/// Gelesene Gerätedaten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KasaInfo {
    /// MAC-Adresse, normalisiert (12 Hex-Ziffern).
    pub mac: String,
    pub alias: String,
    pub model: String,
    pub relay_on: bool,
}

fn system(json: &str) -> Option<serde_json::Value> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value.get("system").cloned()
}

/// Liest die Antwort auf [`SYSINFO_REQUEST`]. `None`, wenn sie unlesbar ist oder keine MAC enthält.
pub fn parse_sysinfo(json: &str) -> Option<KasaInfo> {
    let info = system(json)?.get("get_sysinfo")?.clone();
    // Je nach Gerätetyp heißt das Feld „mac“ oder „mic_mac“.
    let mac = ["mac", "mic_mac"]
        .iter()
        .find_map(|key| info.get(*key).and_then(|v| v.as_str()))
        .map(normalize_mac)
        .filter(|mac| mac.len() == 12)?;
    Some(KasaInfo {
        mac,
        alias: info.get("alias").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        model: info.get("model").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        relay_on: info.get("relay_state").and_then(|v| v.as_i64()).unwrap_or(0) != 0,
    })
}

/// Hat das Gerät den Schaltbefehl angenommen (`err_code` 0)?
pub fn relay_ok(json: &str) -> bool {
    system(json)
        .and_then(|s| s.get("set_relay_state").and_then(|r| r.get("err_code")).and_then(|c| c.as_i64()))
        == Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn encryption_matches_the_known_get_sysinfo_stream() {
        // Bekannter Anfang der verschlüsselten get_sysinfo-Anfrage (Schlüssel 171, Autokey).
        let cipher = encrypt(SYSINFO_REQUEST.as_bytes());
        assert_eq!(cipher.len(), 29);
        assert!(hex(&cipher).starts_with("d0f281f88bff9af7d5ef94b6d1b4c09fec95e68fe187e8caf0"));
    }

    #[test]
    fn decrypt_reverses_encrypt_including_umlauts() {
        let text = r#"{"system":{"get_sysinfo":{"alias":"Wohnzimmer Lüfter ß"}}}"#;
        assert_eq!(decrypt(&encrypt(text.as_bytes())), text.as_bytes());
        assert_eq!(decrypt(&[]), Vec::<u8>::new());
    }

    #[test]
    fn tcp_frames_carry_the_length_udp_frames_do_not() {
        let frame = tcp_frame(SYSINFO_REQUEST);
        assert_eq!(&frame[..4], &[0, 0, 0, 29]);
        assert_eq!(&frame[4..], &udp_frame(SYSINFO_REQUEST)[..]);
        assert_eq!(tcp_body_len([0, 0, 0, 29]), Some(29));
        assert_eq!(tcp_body_len([0, 0, 0, 0]), None);
        assert_eq!(tcp_body_len([0xff, 0xff, 0xff, 0xff]), None, "unsinnig groß");
    }

    #[test]
    fn relay_requests() {
        assert_eq!(relay_request(true), r#"{"system":{"set_relay_state":{"state":1}}}"#);
        assert_eq!(relay_request(false), r#"{"system":{"set_relay_state":{"state":0}}}"#);
    }

    #[test]
    fn mac_addresses_are_compared_without_separators_or_case() {
        assert_eq!(normalize_mac("aa:bb:CC-dd ee:0f"), "AABBCCDDEE0F");
        assert_eq!(normalize_mac(""), "");
    }

    #[test]
    fn sysinfo_is_read_for_both_mac_field_names() {
        let a = r#"{"system":{"get_sysinfo":{"alias":"Flur","mac":"50:C7:BF:01:02:03","model":"HS110(EU)","relay_state":1,"err_code":0}}}"#;
        let info = parse_sysinfo(a).unwrap();
        assert_eq!(info, KasaInfo { mac: "50C7BF010203".into(), alias: "Flur".into(), model: "HS110(EU)".into(), relay_on: true });
        let b = r#"{"system":{"get_sysinfo":{"alias":"Keller","mic_mac":"50C7BF0A0B0C","relay_state":0}}}"#;
        let info = parse_sysinfo(b).unwrap();
        assert_eq!(info.mac, "50C7BF0A0B0C");
        assert!(!info.relay_on);
    }

    #[test]
    fn broken_or_foreign_answers_are_rejected() {
        assert_eq!(parse_sysinfo("kaputt"), None);
        assert_eq!(parse_sysinfo(r#"{"system":{"get_sysinfo":{"alias":"x"}}}"#), None, "ohne MAC");
        assert_eq!(parse_sysinfo(r#"{"system":{"get_sysinfo":{"mac":"zz"}}}"#), None, "MAC zu kurz");
        assert_eq!(parse_sysinfo(r#"{"other":1}"#), None);
    }

    #[test]
    fn relay_answer_must_report_error_code_zero() {
        assert!(relay_ok(r#"{"system":{"set_relay_state":{"err_code":0}}}"#));
        assert!(!relay_ok(r#"{"system":{"set_relay_state":{"err_code":-1}}}"#));
        assert!(!relay_ok(r#"{"system":{}}"#));
        assert!(!relay_ok("kaputt"));
    }
}
