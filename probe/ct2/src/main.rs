use ct2rs::{Config, TranslationOptions, Translator};
use std::time::Instant;

fn main() {
    let dir = std::env::args().nth(1).expect("Modellordner fehlt");
    let t0 = Instant::now();
    let tr = Translator::new(&dir, &Config::default()).expect("Modell laden");
    println!("geladen in {:?}", t0.elapsed());
    for s in ["Bonjour, comment allez-vous aujourd'hui ?", "Je voudrais un café, s'il vous plaît."] {
        let t = Instant::now();
        let r = tr
            .translate_batch(&[s], &TranslationOptions::default(), None)
            .expect("übersetzen");
        println!("{} -> {} ({:?})", s, r[0].0, t.elapsed());
    }
}
