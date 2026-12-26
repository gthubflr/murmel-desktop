//! CTranslate2-Anbindung (nur mit dem Cargo-Schalter `translate-text`).

use super::Entry;
use anyhow::Result as AResult;
use ct2rs::tokenizers::sentencepiece::Tokenizer as Spm;
use ct2rs::{Config, TranslationOptions, Translator};
use murmel_logic::nllb_code;
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// NLLB: Quellsprache als erstes Token, `</s>` am Ende; beim Zurückwandeln fallen Sprachmarken weg.
struct NllbTokenizer {
    inner: Spm,
    src: Arc<Mutex<String>>,
}

fn is_lang_token(t: &str) -> bool {
    let b: Vec<&str> = t.split('_').collect();
    b.len() == 2 && b[0].len() == 3 && b[1].len() == 4 && b[0].chars().all(|c| c.is_ascii_lowercase())
}

impl ct2rs::Tokenizer for NllbTokenizer {
    fn encode(&self, input: &str) -> AResult<Vec<String>> {
        let mut v = vec![self.src.lock().unwrap().clone()];
        v.extend(self.inner.encode(input)?);
        v.push("</s>".to_string());
        Ok(v)
    }
    fn decode(&self, tokens: Vec<String>) -> AResult<String> {
        let t: Vec<String> = tokens.into_iter().filter(|t| t != "</s>" && !is_lang_token(t)).collect();
        self.inner.decode(t)
    }
}

enum Engine {
    Opus(Translator<ct2rs::tokenizers::auto::Tokenizer>),
    Nllb { tr: Translator<NllbTokenizer>, src: Arc<Mutex<String>> },
}

static ENGINES: Lazy<Mutex<HashMap<String, Arc<Engine>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub fn unload(id: &str) {
    if let Ok(mut m) = ENGINES.lock() {
        m.remove(id);
    }
}

pub fn unload_all() {
    if let Ok(mut m) = ENGINES.lock() {
        m.clear();
    }
}

fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4)
}

fn load(entry: &Entry, dir: &Path) -> Result<Engine, String> {
    let mut cfg = Config::default();
    cfg.num_threads_per_replica = threads();
    if entry.kind == "nllb" {
        let spm = dir.join("sentencepiece.bpe.model");
        let inner = Spm::from_file(&spm, &spm).map_err(|e| e.to_string())?;
        let src = Arc::new(Mutex::new(String::from("eng_Latn")));
        let tr = Translator::with_tokenizer(dir, NllbTokenizer { inner, src: src.clone() }, &cfg).map_err(|e| e.to_string())?;
        Ok(Engine::Nllb { tr, src })
    } else {
        Ok(Engine::Opus(Translator::new(dir, &cfg).map_err(|e| e.to_string())?))
    }
}

pub fn translate(entry: &Entry, dir: &Path, text: &str, src: &str, tgt: &str) -> Result<String, String> {
    let engine = {
        let mut m = ENGINES.lock().map_err(|_| "Speicher gesperrt")?;
        if let Some(e) = m.get(&entry.id) {
            e.clone()
        } else {
            let e = Arc::new(load(entry, dir)?);
            m.insert(entry.id.clone(), e.clone());
            e
        }
    };
    // Satzweise übersetzen, damit lange Texte nicht abgeschnitten werden.
    let mut out = Vec::new();
    for part in murmel_logic::split_sentences(text, 400) {
        out.push(run(&engine, &part, src, tgt)?);
    }
    Ok(out.join(" "))
}

fn run(engine: &Engine, text: &str, src: &str, tgt: &str) -> Result<String, String> {
    match engine {
        Engine::Opus(tr) => {
            let r = tr.translate_batch(&[text], &TranslationOptions::<String, String>::default(), None).map_err(|e| e.to_string())?;
            Ok(r.into_iter().next().map(|x| x.0).unwrap_or_default())
        }
        Engine::Nllb { tr, src: sel } => {
            let s = nllb_code(src).ok_or("Quellsprache wird von NLLB nicht unterstützt")?;
            let t = nllb_code(tgt).ok_or("Zielsprache wird von NLLB nicht unterstützt")?;
            *sel.lock().unwrap() = s.to_string();
            // Eine Hypothese statt zwei: deutlich schneller auf dem Handy, kaum schlechter.
            let opts = TranslationOptions::<String, String> { beam_size: 1, ..Default::default() };
            let r = tr
                .translate_batch_with_target_prefix(&[text], &vec![vec![t.to_string()]], &opts, None)
                .map_err(|e| e.to_string())?;
            Ok(r.into_iter().next().map(|x| x.0).unwrap_or_default())
        }
    }
}
