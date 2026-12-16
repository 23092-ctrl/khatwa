//! `tutor model.mbai "question"` → the engine command.
//! `tutor model.mbai --encode "text"` → token ids (to compare with Python).
//! `tutor model.mbai --logits "id id id"` → the first logits after feeding the ids.
use tutor::{Model, State};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&args[0]).expect("model file");
    let m = Model::load(&bytes).expect("valid model");
    let mut st = State::new(&m);
    match args.get(1).map(String::as_str) {
        // One question per stdin line → one command per line.
        // `--batch` (model only) or `--hybrid` (router + model).
        Some(mode @ ("--batch" | "--hybrid")) => {
            use std::io::BufRead;
            let router = tutor::Router::default();
            for line in std::io::stdin().lock().lines() {
                let q = line.unwrap_or_default();
                let c = if mode == "--hybrid" { m.answer(&mut st, &router, &q) } else { m.command(&mut st, &q) };
                println!("{c}");
            }
        }
        Some("--route") => println!("{:?}", tutor::Router::default().route(&args[2])),
        Some("--encode") => println!("{:?}", m.tokenizer.encode(&args[2])),
        Some("--logits") => {
            for t in args[2].split_whitespace() {
                m.step(&mut st, t.parse().unwrap());
            }
            let l = m.logits(&st);
            println!("{:?}", &l[..8]);
        }
        Some(q) => {
            let t = std::time::Instant::now();
            let c = m.command(&mut st, q);
            println!("{c}\t({:.1} ms)", t.elapsed().as_secs_f64() * 1000.0);
        }
        None => eprintln!("usage: tutor model.mbai <question>"),
    }
}
