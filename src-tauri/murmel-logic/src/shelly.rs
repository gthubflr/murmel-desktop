//! Shelly-Lichter (Gen2 und neuer): Anfrage-Pfad, HTTP-Antwort lesen und die Digest-Anmeldung
//! (Benutzer `admin`, SHA-256). Gleiche Formel wie `ShellyControl.kt` auf Android.

/// Pfad zum Schalten von Ausgang 0.
pub fn switch_path(on: bool) -> String {
    format!("/rpc/Switch.Set?id=0&on={on}")
}

/// Statuscode aus dem Kopf einer HTTP-Antwort (`HTTP/1.1 200 OK`); 0, wenn nicht lesbar.
pub fn parse_status(head: &str) -> u16 {
    head.lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap_or(0)
}

/// Wert eines Feldes aus dem `WWW-Authenticate`-Kopf, z. B. `realm` oder `nonce`.
pub fn digest_field(www_authenticate: &str, name: &str) -> Option<String> {
    // name="wert" oder name=wert, durch Komma oder Leerzeichen getrennt; Groß-/Kleinschreibung egal.
    let lower = www_authenticate.to_lowercase();
    let needle = format!("{}=", name.to_lowercase());
    let mut search_from = 0;
    while let Some(found) = lower[search_from..].find(&needle) {
        let start = search_from + found;
        // Muss am Wortanfang stehen (nicht in „cnonce=“, wenn „nonce“ gesucht wird).
        let at_word_start = start == 0
            || !lower[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric());
        if at_word_start {
            let value = &www_authenticate[start + needle.len()..];
            let value = value.trim_start_matches('"');
            let end = value.find(['"', ',', ' ', '\r', '\n']).unwrap_or(value.len());
            return Some(value[..end].to_string());
        }
        search_from = start + needle.len();
    }
    None
}

/// `Authorization`-Wert für die Digest-Anmeldung. `None`, wenn Realm oder Nonce fehlen.
pub fn digest_header(
    www_authenticate: &str,
    path: &str,
    password: &str,
    cnonce: &str,
) -> Option<String> {
    let realm = digest_field(www_authenticate, "realm")?;
    let nonce = digest_field(www_authenticate, "nonce")?;
    let nc = "00000001";
    let ha1 = sha256_hex(&format!("admin:{realm}:{password}"));
    let ha2 = sha256_hex(&format!("GET:{path}"));
    let response = sha256_hex(&format!("{ha1}:{nonce}:{nc}:{cnonce}:auth:{ha2}"));
    Some(format!(
        "Digest username=\"admin\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{path}\", \
         cnonce=\"{cnonce}\", nc={nc}, qop=auth, response=\"{response}\", algorithm=SHA-256"
    ))
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Liest die Gerätekennung aus der Antwort von `GET /shelly` (Gen2 und neuer), klein geschrieben.
/// Die HTTP-Antwort darf mit Kopfzeilen kommen: es zählt der JSON-Teil.
pub fn info_id(response: &str) -> Option<String> {
    let start = response.find('{')?;
    let value: serde_json::Value = serde_json::from_str(response[start..].trim()).ok()?;
    let id = value.get("id")?.as_str()?.trim();
    if id.is_empty() { None } else { Some(id.to_lowercase()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kennung_aus_der_shelly_antwort() {
        assert_eq!(
            info_id("{\"id\":\"shellyplus1-A8032ABE1234\",\"mac\":\"A8032ABE1234\",\"gen\":2}"),
            Some("shellyplus1-a8032abe1234".to_string())
        );
        assert_eq!(
            info_id("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"id\":\"shelly1pmg3-ABC\"}"),
            Some("shelly1pmg3-abc".to_string())
        );
        assert_eq!(info_id("{\"name\":\"x\"}"), None);
        assert_eq!(info_id("<html></html>"), None);
        assert_eq!(info_id("{\"id\":\"\"}"), None);
    }

    const CHALLENGE: &str = "WWW-Authenticate: Digest qop=\"auth\", realm=\"shellyplus1-aabbccddeeff\", nonce=\"1234567890\", algorithm=SHA-256";

    #[test]
    fn switch_paths() {
        assert_eq!(switch_path(true), "/rpc/Switch.Set?id=0&on=true");
        assert_eq!(switch_path(false), "/rpc/Switch.Set?id=0&on=false");
    }

    #[test]
    fn status_line_is_parsed() {
        assert_eq!(parse_status("HTTP/1.1 200 OK\r\nContent-Length: 0"), 200);
        assert_eq!(parse_status("HTTP/1.1 401 Unauthorized\r\n"), 401);
        assert_eq!(parse_status("Mist"), 0);
        assert_eq!(parse_status(""), 0);
    }

    #[test]
    fn digest_fields_are_read_with_and_without_quotes() {
        assert_eq!(digest_field(CHALLENGE, "realm").as_deref(), Some("shellyplus1-aabbccddeeff"));
        assert_eq!(digest_field(CHALLENGE, "nonce").as_deref(), Some("1234567890"));
        assert_eq!(digest_field(CHALLENGE, "algorithm").as_deref(), Some("SHA-256"));
        assert_eq!(digest_field(CHALLENGE, "opaque"), None);
    }

    #[test]
    fn digest_response_matches_the_android_formula() {
        let header = digest_header(
            CHALLENGE,
            "/rpc/Switch.Set?id=0&on=true",
            "geheim",
            "abcdef0123456789",
        )
        .unwrap();
        assert!(header.starts_with("Digest username=\"admin\""));
        assert!(header.contains("realm=\"shellyplus1-aabbccddeeff\""));
        assert!(header.contains("nonce=\"1234567890\""));
        assert!(header.contains("cnonce=\"abcdef0123456789\""));
        assert!(header.contains("nc=00000001"));
        assert!(header.contains("qop=auth"));
        assert!(header.contains("algorithm=SHA-256"));
        // Referenzwert aus der Formel von ShellyControl.kt (unabhängig berechnet)
        assert!(header.contains(
            "response=\"922f51ae905de267a69f9fe0576262fe4e444f4a284a99c8af05fd1c58e6aa22\""
        ));
    }

    #[test]
    fn digest_without_nonce_or_realm_is_none() {
        assert_eq!(digest_header("Digest qop=\"auth\"", "/x", "pw", "c"), None);
        assert_eq!(digest_header("", "/x", "pw", "c"), None);
    }
}
