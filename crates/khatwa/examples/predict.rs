//! `predict MODEL < rows.jsonl`: one "label<TAB>confidence" per row, from the int8 model in Rust.
use khatwa::mistake::classify_mistake;
use std::io::BufRead;

fn field(line: &str, k: &str) -> String {
    let key = format!("\"{k}\":\"");
    let s = &line[line.find(&key).map(|i| i + key.len()).unwrap_or(0)..];
    s[..s.find('"').unwrap_or(0)].replace("\\\"", "\"").replace("\\\\", "\\")
}

fn main() {
    let path = std::env::args().nth(1).expect("model path");
    let m = tutor::Model::load(&std::fs::read(path).unwrap()).unwrap();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (l, p) = classify_mistake(&m, &field(&line, "before"), &field(&line, "after"));
        println!("{}\t{p:.4}", l.code());
    }
}
