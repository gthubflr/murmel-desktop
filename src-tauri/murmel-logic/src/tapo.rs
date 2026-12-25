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


/// Anschlüsse, auf denen Tapo-Geräte auf die Suche antworten.
pub const DISCOVERY_PORTS: [u16; 2] = [20002, 20004];

/// Ein öffentlicher RSA-Schlüssel, den die Suchnachricht mitschickt (das Gerät verschlüsselt damit
/// Teile seiner Antwort; wir lesen nur die unverschlüsselten Felder). Den passenden privaten
/// Schlüssel gibt es nicht und wird nicht gebraucht.
const DISCOVERY_PEM: &str = "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAnogKuUqFpCHW9xsYrEU9\ncUleJnINSmXsf9UQiV1q3BsZM6rULVHe710sUkCCGXOohWnijb17WKjRjF3EtYfQ\netRm+9Uiaf2rctaYued7cxf9xdlM4MFNx3DGoA7fTQOOMgkwLtKQz1tWUYmHeCty\nxE9do0bmBjMLU2sIMDMwnkhcJ67DOOKG+K/ZjhU41yvNYGEd3StG06Ef2U7XUW64\noPYXI7S+VQMyAj2ST3HQO+gz0svQMMTW8aqbGy8UKR60/fIc2YGRafc1csoHQv6c\nHndcubnj7HEoWNBqcAIhcyjhU1WsyUfgBIZVqRdw+pQwEaozGjWUf/EPpIATqCL4\nAwIDAQAB\n-----END PUBLIC KEY-----\n";

/// CRC-32 (IEEE, wie zlib).
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Die Suchnachricht für Port 20002/20004: 16 Byte Kopf (Version 2, Abfrage, Länge, Kennung,
/// Prüfsumme) und ein JSON mit dem öffentlichen Schlüssel. `serial` ist eine beliebige Kennung.
pub fn discovery_query(serial: u32) -> Vec<u8> {
    let payload = serde_json::json!({ "params": { "rsa_key": DISCOVERY_PEM } }).to_string();
    let mut message = Vec::with_capacity(16 + payload.len());
    message.extend_from_slice(&[2, 0, 0, 1]);
    message.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    message.extend_from_slice(&[17, 0]);
    message.extend_from_slice(&serial.to_be_bytes());
    message.extend_from_slice(&0x5A6B_7C8Du32.to_be_bytes());
    message.extend_from_slice(payload.as_bytes());
    let crc = crc32(&message);
    message[12..16].copy_from_slice(&crc.to_be_bytes());
    message
}

/// Ein gefundenes Tapo-Gerät.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// MAC, normalisiert (12 Hex-Ziffern).
    pub mac: String,
    /// Modell, z. B. „P110(EU)“.
    pub model: String,
    /// Verschlüsselungsart laut Gerät: „KLAP“, „AES“ …
    pub encrypt_type: String,
    /// Spricht das Gerät nur HTTPS?
    pub https: bool,
}

/// Liest eine Antwort auf [`discovery_query`] (16 Byte Kopf, dann JSON).
pub fn parse_discovery(data: &[u8]) -> Option<Found> {
    let value: serde_json::Value = serde_json::from_slice(data.get(16..)?).ok()?;
    let result = value.get("result")?;
    let mac = crate::kasa::normalize_mac(result.get("mac").and_then(|v| v.as_str())?);
    if mac.len() != 12 {
        return None;
    }
    let scheme = result.get("mgt_encrypt_schm");
    let text = |key: &str| scheme.and_then(|s| s.get(key)).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    Some(Found {
        mac,
        model: result.get("device_model").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        encrypt_type: text("encrypt_type"),
        https: scheme.and_then(|s| s.get("is_support_https")).and_then(|v| v.as_bool()).unwrap_or(false),
    })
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

    #[test]
    fn discovery_query_matches_reference() {
        // Unabhängig mit Python erzeugt (struct, binascii.crc32, gleicher Schlüssel, Kennung 0x01020304).
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let query = discovery_query(0x0102_0304);
        let text: String = query.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(text, "0200000101e51100010203048d61ecc07b22706172616d73223a7b227273615f6b6579223a222d2d2d2d2d424547494e205055424c4943204b45592d2d2d2d2d5c6e4d494942496a414e42676b71686b6947397730424151454641414f43415138414d49494243674b43415145416e6f674b755571467043485739787359724555395c6e63556c654a6e494e536d587366395551695631713342735a4d3672554c56486537313073556b434347584f6f68576e696a623137574b6a526a463345745966515c6e6574526d2b3955696166327263746159756564376378663978646c4d344d464e783344476f41376654514f4f4d676b774c744b517a31745755596d48654374795c6e784539646f30626d426a4d4c553273494d444d776e6b68634a3637444f4f4b472b4b2f5a6a6855343179764e59474564335374473036456632553758555736345c6e6f5059584937532b56514d79416a3253543348514f2b677a307376514d4d545738617162477938554b5236302f664963325947526166633163736f48517636635c6e486e646375626e6a3748456f574e42716341496863796a68553157737955666742495a56715264772b70517745616f7a476a5755662f45507049415471434c345c6e41774944415141425c6e2d2d2d2d2d454e44205055424c4943204b45592d2d2d2d2d5c6e227d7d");
    }

    #[test]
    fn parses_discovery_reply() {
        let json = r#"{"error_code":0,"result":{"device_type":"SMART.TAPOPLUG","device_model":"P110(EU)","ip":"192.168.1.50","mac":"50-C7-BF-01-02-03","mgt_encrypt_schm":{"is_support_https":false,"encrypt_type":"KLAP","http_port":80,"lv":2}}}"#;
        let mut data = vec![2u8, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        data.extend_from_slice(json.as_bytes());
        let found = parse_discovery(&data).unwrap();
        assert_eq!(found.mac, "50C7BF010203");
        assert_eq!(found.model, "P110(EU)");
        assert_eq!(found.encrypt_type, "KLAP");
        assert!(!found.https);
        assert_eq!(parse_discovery(b"zu kurz"), None);
        assert_eq!(parse_discovery(&[0u8; 20]), None);
    }
}
