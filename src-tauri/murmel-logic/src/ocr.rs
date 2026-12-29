//! Offline OCR (PP-OCRv6) pure logic: catalog parsing, model-id validation, sha256, line extraction.
//! No Tauri/Android dependencies.

use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
struct CatalogFile {
    models: Vec<OcrEntry>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct OcrFile {
    pub name: String,
    pub size: u64,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct OcrEntry {
    pub id: String,
    pub name: String,
    pub repository: String,
    pub revision: String,
    pub license: String,
    pub files: Vec<OcrFile>,
}

static CATALOG: std::sync::OnceLock<Vec<OcrEntry>> = std::sync::OnceLock::new();

pub fn catalog() -> &'static [OcrEntry] {
    CATALOG.get_or_init(|| {
        serde_json::from_str::<CatalogFile>(include_str!("ocr_catalog.json"))
            .map(|c| c.models)
            .unwrap_or_default()
    })
}

pub fn validate_model_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err("ungültige Modell-ID".into());
    }
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn lines_from_texts(texts: Vec<String>) -> Vec<String> {
    texts.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

pub fn total_size(entry: &OcrEntry) -> u64 {
    entry.files.iter().map(|f| f.size).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_model_id_rejects_path_separators_and_dots() {
        assert!(validate_model_id("../evil").is_err());
        assert!(validate_model_id("a/b").is_err());
        assert!(validate_model_id("a.b").is_err());
        assert!(validate_model_id("").is_err());
        assert!(validate_model_id("ppocrv6-tiny").is_ok());
    }

    #[test]
    fn catalog_has_two_fp32_models_with_sha256() {
        let cat = catalog();
        assert_eq!(cat.len(), 3);
        for e in cat {
            assert!(!e.id.is_empty());
            for f in &e.files { assert!(f.sha256.is_some(), "{} missing sha256", f.name); }
        }
        assert!(cat.iter().any(|e| e.id == "ppocrv6-tiny"));
        assert!(cat.iter().any(|e| e.id == "ppocrv6-small"));
        assert!(cat.iter().any(|e| e.id == "ppocrv6-medium"));
    }

    #[test]
    fn lines_from_texts_trims_and_drops_empty() {
        assert_eq!(lines_from_texts(vec!["  hallo ".into(), "".into(), "   ".into(), "welt".into()]), vec!["hallo", "welt"]);
    }

    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn total_size_sums_files() {
        let e = &catalog()[0];
        assert!(total_size(e) > 0);
    }
}
