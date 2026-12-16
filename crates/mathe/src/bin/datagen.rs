//! Writes the synthetic training set as JSON Lines.
//! `datagen --count 100000 --seed 1 --out ../data/mathe.jsonl`
//! Every exercise is written once per language, and only if the engine verified it.

use mathe::exercises::{TOPICS, Rng, exercise, json_line, languages, work};
use std::io::{BufWriter, Write};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let count: usize = arg(&args, "--count").and_then(|v| v.parse().ok()).unwrap_or(1000);
    let seed: u64 = arg(&args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let out = arg(&args, "--out").unwrap_or_else(|| "mathe.jsonl".into());
    if let Some(dir) = std::path::Path::new(&out).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut w = BufWriter::new(std::fs::File::create(&out)?);
    let langs = languages();
    let mut rng = Rng::new(seed);
    let (mut kept, mut rejected, mut unsupported) = (0usize, 0usize, 0usize);
    while kept < count {
        let topic = TOPICS[kept % TOPICS.len()];
        let (task, input) = exercise(&mut rng, topic);
        let mut lines = Vec::with_capacity(langs.len());
        let mut ok = true;
        for &lang in &langs {
            match work(task, &input, lang) {
                Ok(wk) if wk.verified => lines.push(json_line(&format!("{seed}-{kept}"), topic, lang, &input, &wk)),
                Ok(_) => {
                    rejected += 1;
                    ok = false;
                    break;
                }
                Err(_) => {
                    unsupported += 1;
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            for l in lines {
                writeln!(w, "{l}")?;
            }
            kept += 1;
        }
    }
    w.flush()?;
    let langs: Vec<&str> = langs.iter().map(|l| l.code()).collect();
    eprintln!(
        "{kept} exercises × {} languages ({}) → {out}; skipped {rejected} unverified, {unsupported} unsupported",
        langs.len(),
        langs.join(", ")
    );
    Ok(())
}
