//! `datagen --seed S --count N --out data/train.jsonl [--heldout]`: engine-checked training samples.
use khatwa::datagen::{generate, to_json};
use std::collections::BTreeMap;
use std::io::{BufWriter, Write};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let seed = arg(&args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let count = arg(&args, "--count").and_then(|v| v.parse().ok()).unwrap_or(1000);
    let out = arg(&args, "--out").unwrap_or_else(|| "data/train.jsonl".into());
    let heldout = args.iter().any(|a| a == "--heldout");
    if let Some(dir) = std::path::Path::new(&out).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let samples = generate(seed, count, heldout);
    let mut w = BufWriter::new(std::fs::File::create(&out)?);
    let mut per: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &samples {
        writeln!(w, "{}", to_json(s))?;
        *per.entry(s.label.code()).or_default() += 1;
    }
    eprintln!("{} samples → {out}", samples.len());
    for (l, n) in per {
        eprintln!("  {l:16} {n}");
    }
    Ok(())
}
