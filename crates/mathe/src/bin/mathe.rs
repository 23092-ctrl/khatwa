//! `mathe derive "x^2 e^x" fr` · `mathe solve "z^2 + z + 1 = 0" ar --complex`
use mathe::{Lang, derive, solve};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `mathe batch [lang]`: one command per stdin line → "ok<TAB>answer" or "err<TAB>error".
    if args.first().map(String::as_str) == Some("batch") {
        use std::io::{BufRead, Write};
        let lang = args.get(1).and_then(|c| Lang::from_code(c)).unwrap_or(Lang::Fr);
        let out = std::io::stdout();
        let mut out = out.lock();
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap_or_default();
            let r = match mathe::run(&line, lang) {
                Ok(w) if w.verified => format!("ok\t{}", w.answer.replace('\n', " ")),
                Ok(_) => "err\tunverified".to_string(),
                Err(e) => format!("err\t{e:?}"),
            };
            writeln!(out, "{r}").ok();
        }
        return;
    }
    let (Some(cmd), Some(input)) = (args.first(), args.get(1)) else {
        eprintln!("usage: mathe derive|solve <expression> [ar|fr|en|mey] [--complex]");
        std::process::exit(2);
    };
    let lang = args.last().and_then(|c| Lang::from_code(c)).unwrap_or(Lang::Fr);
    let r = match cmd.as_str() {
        "derive" => derive(input, lang),
        "solve" => solve(input, lang, args.iter().any(|a| a == "--complex")),
        "study" => mathe::study(input, lang),
        "complex" => mathe::complex_forms(input, lang),
        "transform" => mathe::transformation(input, lang),
        "primitive" => mathe::primitive(input, lang),
        "integral" => {
            // mathe integral "<f>" <from> <to> [lang]
            let (lo, hi) = (args.get(2).cloned().unwrap_or_default(), args.get(3).cloned().unwrap_or_default());
            let lang = args.get(4).and_then(|c| Lang::from_code(c)).unwrap_or(Lang::Fr);
            mathe::integral(input, &lo, &hi, lang)
        }
        "limit" => {
            // mathe limit "<f>" "<point>" [lang]
            let at = args.get(2).cloned().unwrap_or_default();
            let lang = args.get(3).and_then(|c| Lang::from_code(c)).unwrap_or(Lang::Fr);
            mathe::limit(input, &at, lang)
        }
        // Anything else: one command line, e.g. `mathe run "gcd 84 36" fr`.
        "run" => mathe::run(input, lang),
        _ => mathe::run(&args[..args.len() - usize::from(Lang::from_code(args.last().unwrap()).is_some())].join(" "), lang),
    };
    match r {
        Ok(w) => {
            println!("{}", w.question);
            for (i, s) in w.steps.iter().enumerate() {
                println!("  {}. {}", i + 1, s.replace('\n', "\n     "));
            }
            let answer = w.answer.replace('\n', "\n  ");
            println!("→ {}{}", answer, if w.verified { "  ✓" } else { "  (not verified)" });
        }
        Err(e) => {
            eprintln!("error: {e:?}");
            std::process::exit(1);
        }
    }
}
