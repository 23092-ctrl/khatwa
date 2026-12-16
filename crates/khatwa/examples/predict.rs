//! `predict MODEL < rows.jsonl`: one "rule<TAB>model label<TAB>confidence" per row: the
//! verified replay's label (or "-") and the int8 model's guess, both through the shipped Rust code.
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
        let (b, a) = (field(&line, "before"), field(&line, "after"));
        let rule = khatwa::diagnose::diagnose(&b, &a).map(|x| x.0.code()).unwrap_or("-");
        let (l, p) = classify_mistake(&m, &b, &a);
        println!("{rule}\t{}\t{p:.4}", l.code());
    }
}
