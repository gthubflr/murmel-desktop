use anyhow::Result;
use ct2rs::tokenizers::sentencepiece::Tokenizer as Spm;
use ct2rs::{Config, TranslationOptions, Translator};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// NLLB: Quellsprache als erstes Token, `</s>` am Ende; beim Zurückwandeln fallen Sprachmarken weg.
struct Nllb {
    inner: Spm,
    src: Arc<Mutex<String>>,
}

fn is_lang_token(t: &str) -> bool {
    let b: Vec<&str> = t.split('_').collect();
    b.len() == 2 && b[0].len() == 3 && b[1].len() == 4 && b[0].chars().all(|c| c.is_ascii_lowercase())
}

impl ct2rs::Tokenizer for Nllb {
    fn encode(&self, input: &str) -> Result<Vec<String>> {
        let mut v = vec![self.src.lock().unwrap().clone()];
        v.extend(self.inner.encode(input)?);
        v.push("</s>".to_string());
        Ok(v)
    }
    fn decode(&self, tokens: Vec<String>) -> Result<String> {
        let t: Vec<String> = tokens.into_iter().filter(|t| t != "</s>" && !is_lang_token(t)).collect();
        self.inner.decode(t)
    }
}

fn opus(dir: &str) {
    let t0 = Instant::now();
    let tr = Translator::new(dir, &Config::default()).expect("Modell laden");
    println!("opus geladen in {:?}", t0.elapsed());
    for s in ["Bonjour, comment allez-vous aujourd'hui ?", "Je voudrais un café, s'il vous plaît."] {
        let t = Instant::now();
        let r = tr.translate_batch(&[s], &TranslationOptions::default(), None).expect("übersetzen");
        println!("{} -> {} ({:?})", s, r[0].0, t.elapsed());
    }
}

fn nllb(dir: &str) {
    let spm = format!("{dir}/sentencepiece.bpe.model");
    let srcsel = Arc::new(Mutex::new(String::from("fra_Latn")));
    let tok = Nllb { inner: Spm::from_file(&spm, &spm).expect("spm"), src: srcsel.clone() };
    let t0 = Instant::now();
    let tr = Translator::with_tokenizer(dir, tok, &Config::default()).expect("Modell laden");
    println!("nllb geladen in {:?}", t0.elapsed());
    let cases = [
        ("fra_Latn", "deu_Latn", "Bonjour, comment allez-vous aujourd'hui ?"),
        ("fra_Latn", "deu_Latn", "Je voudrais un café, s'il vous plaît."),
        ("deu_Latn", "pol_Latn", "Wo ist der nächste Bahnhof?"),
        ("pol_Latn", "fra_Latn", "Dziękuję bardzo za pomoc."),
    ];
    for (src, tgt, s) in cases {
        *srcsel.lock().unwrap() = src.to_string();
        let t = Instant::now();
        let r = tr
            .translate_batch_with_target_prefix(&[s], &vec![vec![tgt.to_string()]], &TranslationOptions::default(), None)
            .expect("übersetzen");
        println!("{src}->{tgt}: {} -> {} ({:?})", s, r[0].0, t.elapsed());
    }
}

fn main() {
    let mode = std::env::args().nth(1).expect("Modus");
    let dir = std::env::args().nth(2).expect("Modellordner fehlt");
    match mode.as_str() {
        "opus" => opus(&dir),
        _ => nllb(&dir),
    }
}
