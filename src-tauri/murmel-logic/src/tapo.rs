//! TP-Link Tapo-Steckdosen (P110, P115): lokales Protokoll „KLAP“ über HTTP, ohne Cloud.
//! Das Gerät verlangt eine Anmeldung. Der Schlüssel entsteht aus E-Mail und Passwort des
//! TP-Link-Kontos, mit dem die Steckdose eingerichtet wurde. Die Daten gibt jeder Nutzer selbst
//! in den Einstellungen ein, sie stehen nirgends im Programm.
//!
//! Ablauf: `POST /app/handshake1` (16 Byte „local_seed“) -> Antwort 48 Byte: „remote_seed“ und ein
//! Prüfwert, an dem sich zeigt, ob E-Mail und Passwort stimmen. `POST /app/handshake2` bestätigt.
//! Danach schickt `POST /app/request?seq=N` jede Nachricht AES-128-CBC-verschlüsselt mit Signatur.
//! Neuere Firmware benutzt „KLAP v2“ (SHA-1/SHA-256), ältere „v1“ (MD5). Beides wird erkannt.
//! Nur Netzwerkfreies hier; die Verbindung steckt in `src/tapo.rs`.

use aes::Aes128;
use cbc::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256};

/// Anschluss der Tapo-Steckdose (HTTP).
pub const PORT: u16 = 80;

/// 16 zufällige Byte für `handshake1`.
pub fn new_seed() -> [u8; 16] {
    let mut seed = [0u8; 16];
    // Fehlt der Zufall des Systems, bleibt der Wert fest; das Gerät lehnt dann nur den Handshake ab.
    let _ = getrandom::getrandom(&mut seed);
    seed
}

/// Welche Spielart von KLAP das Gerät spricht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    V1,
    V2,
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// Anmeldewert aus E-Mail und Passwort. v2: `sha256(sha1(e-mail) + sha1(passwort))`,
/// v1: `md5(md5(e-mail) + md5(passwort))`.
pub fn auth_hash(variant: Variant, email: &str, password: &str) -> Vec<u8> {
    match variant {
        Variant::V2 => {
            let mut hasher = Sha256::new();
            hasher.update(Sha1::digest(email.as_bytes()));
            hasher.update(Sha1::digest(password.as_bytes()));
            hasher.finalize().to_vec()
        }
        Variant::V1 => {
            let mut hasher = Md5::new();
            hasher.update(Md5::digest(email.as_bytes()));
            hasher.update(Md5::digest(password.as_bytes()));
            hasher.finalize().to_vec()
        }
    }
}

/// Der Prüfwert, den das Gerät in `handshake1` zurückschickt, wenn es dieselben Anmeldedaten kennt.
fn expected_server_hash(variant: Variant, local: &[u8; 16], remote: &[u8; 16], auth: &[u8]) -> [u8; 32] {
    match variant {
        Variant::V2 => sha256(&[local, remote, auth]),
        Variant::V1 => sha256(&[local, auth]),
    }
}

/// Inhalt von `handshake2`.
fn handshake2_payload(variant: Variant, local: &[u8; 16], remote: &[u8; 16], auth: &[u8]) -> [u8; 32] {
    match variant {
        Variant::V2 => sha256(&[remote, local, auth]),
        Variant::V1 => sha256(&[remote, auth]),
    }
}

/// Anmeldedaten, die zum Gerät passen (siehe [`match_handshake1`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    pub variant: Variant,
    pub auth: Vec<u8>,
    pub remote_seed: [u8; 16],
    /// Inhalt von `handshake2`.
    pub handshake2: [u8; 32],
}

/// E-Mail-Schreibweisen, die ausprobiert werden: wie eingegeben, sonst in Kleinbuchstaben.
fn email_candidates(email: &str) -> Vec<String> {
    let email = email.trim();
    let lower = email.to_lowercase();
    if lower == email {
        vec![email.to_string()]
    } else {
        vec![email.to_string(), lower]
    }
}

/// Prüft die Antwort auf `handshake1` (48 Byte) gegen alle Spielarten und E-Mail-Schreibweisen.
/// `None`: Anmeldedaten passen nicht oder die Antwort ist unlesbar.
pub fn match_handshake1(response: &[u8], local: &[u8; 16], email: &str, password: &str) -> Option<Matched> {
    if response.len() != 48 {
        return None;
    }
    let remote: [u8; 16] = response[..16].try_into().ok()?;
    let server_hash = &response[16..];
    for variant in [Variant::V2, Variant::V1] {
        for candidate in email_candidates(email) {
            let auth = auth_hash(variant, &candidate, password);
            if expected_server_hash(variant, local, &remote, &auth)[..] == *server_hash {
                let handshake2 = handshake2_payload(variant, local, &remote, &auth);
                return Some(Matched { variant, auth, remote_seed: remote, handshake2 });
            }
        }
    }
    None
}

/// Verschlüsselte Sitzung nach dem Handshake.
#[derive(Debug, Clone)]
pub struct Session {
    key: [u8; 16],
    iv: [u8; 12],
    signature_key: [u8; 28],
    seq: i32,
}

impl Session {
    pub fn new(local: &[u8; 16], matched: &Matched) -> Self {
        let derive = |label: &[u8]| sha256(&[label, local, &matched.remote_seed, &matched.auth]);
        let key: [u8; 16] = derive(b"lsk")[..16].try_into().unwrap_or_default();
        let iv_full = derive(b"iv");
        let iv: [u8; 12] = iv_full[..12].try_into().unwrap_or_default();
        let seq = i32::from_be_bytes(iv_full[28..].try_into().unwrap_or_default());
        let signature_key: [u8; 28] = derive(b"ldk")[..28].try_into().unwrap_or_default();
        Self { key, iv, signature_key, seq }
    }

    fn iv_for(&self, seq: i32) -> [u8; 16] {
        let mut iv = [0u8; 16];
        iv[..12].copy_from_slice(&self.iv);
        iv[12..].copy_from_slice(&seq.to_be_bytes());
        iv
    }

    /// Verschlüsselt eine Nachricht. Liefert die laufende Nummer (für `?seq=`) und den Rumpf
    /// (Signatur + Daten).
    pub fn encrypt(&mut self, plain: &[u8]) -> (i32, Vec<u8>) {
        self.seq = self.seq.wrapping_add(1);
        let seq = self.seq;
        let cipher = cbc::Encryptor::<Aes128>::new(&self.key.into(), &self.iv_for(seq).into())
            .encrypt_padded_vec_mut::<Pkcs7>(plain);
        let signature = sha256(&[&self.signature_key, &seq.to_be_bytes(), &cipher]);
        let mut body = signature.to_vec();
        body.extend_from_slice(&cipher);
        (seq, body)
    }

    /// Entschlüsselt die Antwort auf die Nachricht mit der laufenden Nummer `seq`.
    pub fn decrypt(&self, seq: i32, body: &[u8]) -> Option<Vec<u8>> {
        if body.len() < 32 + 16 {
            return None;
        }
        cbc::Decryptor::<Aes128>::new(&self.key.into(), &self.iv_for(seq).into())
            .decrypt_padded_vec_mut::<Pkcs7>(&body[32..])
            .ok()
    }
}

/// Befehl zum Ein- oder Ausschalten.
pub fn switch_request(on: bool) -> String {
    format!(r#"{{"method":"set_device_info","params":{{"device_on":{on}}},"requestTimeMils":0}}"#)
}

/// Anfrage nach den Gerätedaten (Name, Zustand, MAC).
pub const INFO_REQUEST: &str = r#"{"method":"get_device_info","requestTimeMils":0}"#;

/// Hat das Gerät den Befehl angenommen (`error_code` 0)?
pub fn response_ok(json: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v.get("error_code").and_then(|c| c.as_i64()))
        == Some(0)
}

/// Liest „model“ und „mac“ aus der Antwort auf [`INFO_REQUEST`].
pub fn parse_info(json: &str) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let result = value.get("result")?;
    let model = result.get("model").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let mac = crate::kasa::normalize_mac(result.get("mac").and_then(|v| v.as_str())?);
    (mac.len() == 12).then_some((model, mac))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
    }

    fn seed(start: u8) -> [u8; 16] {
        std::array::from_fn(|i| start + i as u8)
    }

    // Vergleichswerte aus einer unabhängigen Python-Umsetzung (hashlib, cryptography) mit
    // E-Mail „user@example.com“, Passwort „geheim123“, local_seed 0..15, remote_seed 100..115.
    const EMAIL: &str = "user@example.com";
    const PASSWORD: &str = "geheim123";

    #[test]
    fn auth_hashes_match_reference() {
        assert_eq!(auth_hash(Variant::V2, EMAIL, PASSWORD), hex("ef914097708137ad89fe49d55f9d794baa6c82d00f7a4c16fb8dd8b9e893b3cc"));
        assert_eq!(auth_hash(Variant::V1, EMAIL, PASSWORD), hex("51c2be35df0d90a0abeb98362a958608"));
    }

    fn response(variant: Variant, email: &str) -> Vec<u8> {
        let auth = auth_hash(variant, email, PASSWORD);
        let mut out = seed(100).to_vec();
        out.extend_from_slice(&expected_server_hash(variant, &seed(0), &seed(100), &auth));
        out
    }

    #[test]
    fn handshake_values_match_reference() {
        let hs1_v2 = hex("23a9d593b734ef226e6230e91a13d410b8e97ab1a0f5a5b070644008873b11eb");
        assert_eq!(response(Variant::V2, EMAIL)[16..], hs1_v2[..]);
        let hs1_v1 = hex("a695106bcdba02a1af70ce0c4944983503b75a2cc771ba0d3cf005dbf3825fa6");
        assert_eq!(response(Variant::V1, EMAIL)[16..], hs1_v1[..]);
        let m2 = match_handshake1(&response(Variant::V2, EMAIL), &seed(0), EMAIL, PASSWORD).unwrap();
        assert_eq!(m2.variant, Variant::V2);
        assert_eq!(m2.handshake2[..], hex("c151bd5150d6c3ee08d1bd9f59a907e9a59a74192b2f4bf405130068177a2a39")[..]);
        let m1 = match_handshake1(&response(Variant::V1, EMAIL), &seed(0), EMAIL, PASSWORD).unwrap();
        assert_eq!(m1.variant, Variant::V1);
        assert_eq!(m1.handshake2[..], hex("810ddd94a43a079d5cc62852ac6e9c5aeea34a50a15cd9960811e33fd9bcdee4")[..]);
    }

    #[test]
    fn wrong_credentials_or_garbage_do_not_match() {
        assert!(match_handshake1(&response(Variant::V2, EMAIL), &seed(0), EMAIL, "falsch").is_none());
        assert!(match_handshake1(&response(Variant::V2, EMAIL), &seed(0), "andere@example.com", PASSWORD).is_none());
        assert!(match_handshake1(&[0u8; 10], &seed(0), EMAIL, PASSWORD).is_none());
    }

    #[test]
    fn email_case_is_tried_both_ways() {
        // Das Gerät kennt die Kleinschreibung, der Nutzer tippt Großbuchstaben.
        let found = match_handshake1(&response(Variant::V2, "user@example.com"), &seed(0), "User@Example.com", PASSWORD);
        assert!(found.is_some());
    }

    #[test]
    fn encrypted_request_matches_reference() {
        let matched = match_handshake1(&response(Variant::V2, EMAIL), &seed(0), EMAIL, PASSWORD).unwrap();
        let mut session = Session::new(&seed(0), &matched);
        let (seq, body) = session.encrypt(br#"{"method":"set_device_info","params":{"device_on":true}}"#);
        assert_eq!(seq, 365755636);
        assert_eq!(body, hex("dc0200f6498a5cf14bd5a5facb2d28d1dfd7e89a4300283cce57727ad25b4ced4f23ed4e7ebb2d902b7ea2ff297cd8cceb9882d4a5a93d57c0157b983457389b77a2ce1a926400b893c873e4bcc9beba8ae1f6028b03f786b9ca24079972486c"));
        // Antwort entschlüsseln (das Gerät benutzt dieselbe Nummer).
        assert_eq!(session.decrypt(seq, &body).unwrap(), br#"{"method":"set_device_info","params":{"device_on":true}}"#);
        // Nächste Nachricht: nächste Nummer.
        assert_eq!(session.encrypt(b"x").0, 365755637);
    }

    #[test]
    fn requests_and_replies() {
        assert_eq!(switch_request(true), r#"{"method":"set_device_info","params":{"device_on":true},"requestTimeMils":0}"#);
        assert!(switch_request(false).contains("\"device_on\":false"));
        assert!(response_ok(r#"{"error_code":0,"result":{}}"#));
        assert!(!response_ok(r#"{"error_code":-1012}"#));
        assert!(!response_ok("kaputt"));
        let info = r#"{"error_code":0,"result":{"model":"P110","mac":"50-C7-BF-01-02-03"}}"#;
        assert_eq!(parse_info(info), Some(("P110".to_string(), "50C7BF010203".to_string())));
        assert_eq!(parse_info(r#"{"result":{"model":"P110"}}"#), None);
    }
}
