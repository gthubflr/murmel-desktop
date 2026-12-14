//! Anfrage-Datei für den Selbsttest (ohne Mikrofon): `{"command": "...", "forced": false,
//! "delay_ms": 0}` führt einen Satz durch die Befehlsweiche, `{"transcribe": {"model_id":
//! "...", "wav": "...", "device": "cpu"}}` erkennt eine WAV-Datei.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TranscribeRequest {
    pub model_id: String,
    pub wav: String,
    /// `None` = automatisch, sonst z. B. `"cpu"`.
    #[serde(default)]
    pub device: Option<String>,
    /// So oft erkennen (der erste Lauf lädt das Modell und kompiliert ggf. Shader, spätere sind „warm“).
    #[serde(default = "one")]
    pub repeat: u32,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Request {
    /// Gesprochener Satz, der durch die Befehlsweiche läuft.
    #[serde(default)]
    pub command: Option<String>,
    /// Befehlsmodus (wie beim Tastenkürzel), das Schlüsselwort ist dann nicht nötig.
    #[serde(default)]
    pub forced: bool,
    /// Wartezeit vor der Ausführung (Zeit, um z. B. ein Fenster anzuwählen).
    #[serde(default)]
    pub delay_ms: u64,
    #[serde(default)]
    pub transcribe: Option<TranscribeRequest>,
    /// Eigene Verknüpfungen nur für diesen Test (werden nicht gespeichert).
    #[serde(default)]
    pub links: Vec<LinkSpec>,
    /// Kasa-Steckdosen nur für diesen Test (werden nicht gespeichert).
    #[serde(default)]
    pub kasas: Vec<KasaSpec>,
    /// Autorisierungswort für Steckdosen nur für diesen Test.
    #[serde(default)]
    pub kasa_auth: Option<String>,
    /// Klingeln nur für diesen Test (Wiederholungen und Pause), damit Tests schnell bleiben.
    #[serde(default)]
    pub ring: Option<RingSpec>,
    /// Eigene Tastenkürzel nur für diesen Test (werden nicht gespeichert).
    #[serde(default)]
    pub key_links: Vec<LinkSpec>,
    /// Rückmeldung (Blase, Ton, Stimme) direkt auslösen.
    #[serde(default)]
    pub feedback: Option<FeedbackSpec>,
    /// Lichter nur für diesen Test (werden nicht gespeichert).
    #[serde(default)]
    pub shellys: Vec<ShellySpec>,
    /// Nach dem Befehl so lange weiterlaufen (z. B. bis ein Timer abgelaufen ist).
    #[serde(default)]
    pub wait_ms: u64,
    /// Sicherung auslösen (ohne Dateidialog; der Pfad kommt aus `MURMEL_TEST_FILE`).
    #[serde(default)]
    pub backup: Option<BackupSpec>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BackupSpec {
    /// `export`, `import`, `export_model` oder `import_model`.
    pub op: String,
    #[serde(default)]
    pub password: String,
    /// Für `export_model`: die Modell-Kennung.
    #[serde(default)]
    pub model_id: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ShellySpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FeedbackSpec {
    /// `ok`, `info`, `repeat` oder `fail`.
    pub kind: String,
    pub text: String,
    /// `off`, `tones` oder `voice`.
    #[serde(default)]
    pub mode: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct KasaSpec {
    pub name: String,
    pub mac: String,
    #[serde(default)]
    pub ip: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RingSpec {
    pub repeats: u32,
    pub gap_secs: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LinkSpec {
    pub name: String,
    pub target: String,
}

/// Liest die Anfrage. Fehler bei ungültigem JSON oder wenn nichts zu tun ist.
pub fn parse_request(raw: &str) -> Result<Request, String> {
    let request: Request =
        serde_json::from_str(raw).map_err(|e| format!("Selbsttest-Datei ungültig: {e}"))?;
    if request.command.is_none()
        && request.transcribe.is_none()
        && request.feedback.is_none()
        && request.backup.is_none()
    {
        return Err(
            "Selbsttest-Datei ohne \"command\", \"transcribe\", \"feedback\" oder \"backup\""
                .to_string(),
        );
    }
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_request_with_defaults() {
        let r = parse_request(r#"{"command":"Computer, Taschenlampe an"}"#).unwrap();
        assert_eq!(r.command.as_deref(), Some("Computer, Taschenlampe an"));
        assert!(!r.forced);
        assert_eq!(r.delay_ms, 0);
        assert!(r.transcribe.is_none());
    }

    #[test]
    fn command_request_with_all_fields() {
        let r = parse_request(r#"{"command":"lauter","forced":true,"delay_ms":1500}"#).unwrap();
        assert!(r.forced);
        assert_eq!(r.delay_ms, 1500);
    }

    #[test]
    fn transcribe_can_be_repeated_for_warm_timings() {
        let r = parse_request(r#"{"transcribe":{"model_id":"a/b.gguf","wav":"x.wav","repeat":3}}"#)
            .unwrap();
        assert_eq!(r.transcribe.unwrap().repeat, 3);
        let r = parse_request(r#"{"transcribe":{"model_id":"a/b.gguf","wav":"x.wav"}}"#).unwrap();
        assert_eq!(r.transcribe.unwrap().repeat, 1);
    }

    #[test]
    fn transcribe_request() {
        let r = parse_request(r#"{"transcribe":{"model_id":"a/b.gguf","wav":"C:\\x.wav","device":"cpu"}}"#)
            .unwrap();
        let t = r.transcribe.unwrap();
        assert_eq!(t.model_id, "a/b.gguf");
        assert_eq!(t.wav, "C:\\x.wav");
        assert_eq!(t.device.as_deref(), Some("cpu"));
    }

    #[test]
    fn kasas_can_be_given_for_the_test() {
        let r = parse_request(r#"{"command":"Lampe an","kasas":[{"name":"Lampe","mac":"AA:BB:CC:DD:EE:FF"},{"name":"Fest","mac":"11:22:33:44:55:66","ip":"192.168.0.9"}]}"#).unwrap();
        assert_eq!(r.kasas.len(), 2);
        assert_eq!(r.kasas[0].ip, "");
        assert_eq!(r.kasas[1].ip, "192.168.0.9");
    }

    #[test]
    fn the_socket_authorization_phrase_can_be_given_for_the_test() {
        let r = parse_request(r#"{"command":"x","kasa_auth":"Ebene 10 Autorisation"}"#).unwrap();
        assert_eq!(r.kasa_auth.as_deref(), Some("Ebene 10 Autorisation"));
        assert_eq!(parse_request(r#"{"command":"x"}"#).unwrap().kasa_auth, None);
    }

    #[test]
    fn ring_can_be_shortened_for_the_test() {
        let r = parse_request(r#"{"command":"Timer 2 Sekunden","ring":{"repeats":2,"gap_secs":1}}"#).unwrap();
        assert_eq!(r.ring, Some(RingSpec { repeats: 2, gap_secs: 1 }));
        assert_eq!(parse_request(r#"{"command":"x"}"#).unwrap().ring, None);
    }

    #[test]
    fn key_links_can_be_given_for_the_test() {
        let r = parse_request(r#"{"command":"drücke Equalizer","key_links":[{"name":"Equalizer","target":"Strg+E"}]}"#)
            .unwrap();
        assert_eq!(r.key_links[0].target, "Strg+E");
        assert!(parse_request(r#"{"command":"x"}"#).unwrap().key_links.is_empty());
    }

    #[test]
    fn links_can_be_given_for_the_test() {
        let r = parse_request(
            r#"{"command":"öffne Arbeit","links":[{"name":"Arbeit","target":"C:\\a.lnk"}]}"#,
        )
        .unwrap();
        assert_eq!(r.links.len(), 1);
        assert_eq!(r.links[0].name, "Arbeit");
        assert_eq!(r.links[0].target, "C:\\a.lnk");
        assert!(parse_request(r#"{"command":"x"}"#).unwrap().links.is_empty());
    }

    #[test]
    fn feedback_request_alone_is_valid() {
        let r = parse_request(r#"{"feedback":{"kind":"ok","text":"Test","mode":"voice"}}"#).unwrap();
        let f = r.feedback.unwrap();
        assert_eq!(f.kind, "ok");
        assert_eq!(f.text, "Test");
        assert_eq!(f.mode, "voice");
        assert!(parse_request(r#"{"command":"x"}"#).unwrap().feedback.is_none());
    }

    #[test]
    fn shellys_can_be_given_for_the_test() {
        let r = parse_request(
            r#"{"command":"Flur an","shellys":[{"id":"shellyplus1-aabb","name":"EG Flur","password":"geheim"},{"id":"x","name":"Keller"}]}"#,
        )
        .unwrap();
        assert_eq!(r.shellys.len(), 2);
        assert_eq!(r.shellys[0].id, "shellyplus1-aabb");
        assert_eq!(r.shellys[0].name, "EG Flur");
        assert_eq!(r.shellys[0].password, "geheim");
        assert_eq!(r.shellys[1].password, "");
    }

    #[test]
    fn backup_requests() {
        let r = parse_request(r#"{"backup":{"op":"export","password":"passwort1"}}"#).unwrap();
        let b = r.backup.unwrap();
        assert_eq!(b.op, "export");
        assert_eq!(b.password, "passwort1");
        let r = parse_request(r#"{"backup":{"op":"import_model"}}"#).unwrap();
        assert_eq!(r.backup.unwrap().password, "");
    }

    #[test]
    fn wait_after_the_command_can_be_requested() {
        let r = parse_request(r#"{"command":"Timer 3 Sekunden","wait_ms":5000}"#).unwrap();
        assert_eq!(r.wait_ms, 5000);
        assert_eq!(parse_request(r#"{"command":"x"}"#).unwrap().wait_ms, 0);
    }

    #[test]
    fn broken_json_is_an_error() {
        assert!(parse_request("{kaputt").is_err());
    }

    #[test]
    fn empty_request_is_an_error() {
        assert!(parse_request("{}").is_err());
    }
}
