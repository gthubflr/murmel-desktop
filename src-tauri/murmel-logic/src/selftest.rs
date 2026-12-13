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
}

/// Liest die Anfrage. Fehler bei ungültigem JSON oder wenn nichts zu tun ist.
pub fn parse_request(raw: &str) -> Result<Request, String> {
    let request: Request =
        serde_json::from_str(raw).map_err(|e| format!("Selbsttest-Datei ungültig: {e}"))?;
    if request.command.is_none() && request.transcribe.is_none() {
        return Err("Selbsttest-Datei ohne \"command\" oder \"transcribe\"".to_string());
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
    fn transcribe_request() {
        let r = parse_request(r#"{"transcribe":{"model_id":"a/b.gguf","wav":"C:\\x.wav","device":"cpu"}}"#)
            .unwrap();
        let t = r.transcribe.unwrap();
        assert_eq!(t.model_id, "a/b.gguf");
        assert_eq!(t.wav, "C:\\x.wav");
        assert_eq!(t.device.as_deref(), Some("cpu"));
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
