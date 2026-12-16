//! Hints in three levels: 1 names the rule, 2 asks a question with the student's own numbers,
//! 3 shows an example with different numbers. Texts live in `lang/*.txt`, one file per language.

use crate::labels::Label;
use crate::line::normalize;
use mathe::Lang;

fn table(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../lang/fr.txt"),
        Lang::Ar => include_str!("../lang/ar.txt"),
        // KHATWA has no Hassaniya texts.
        _ => include_str!("../lang/en.txt"),
    }
}

fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    table(lang).lines().find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
}

/// Numbers of a line with their sign, as the student wrote them: `3(x-2)=10` → 3, −2, 10.
fn numbers(line: &str) -> Vec<i64> {
    let cs: Vec<char> = normalize(line).chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() && (i == 0 || cs[i - 1] != '^') {
            let st = i;
            while i < cs.len() && cs[i].is_ascii_digit() {
                i += 1;
            }
            let v: i64 = cs[st..i].iter().collect::<String>().parse().unwrap_or(0);
            out.push(if st > 0 && cs[st - 1] == '-' { -v } else { v });
        } else {
            i += 1;
        }
    }
    out
}

fn show(n: i64) -> String {
    if n < 0 { format!("(−{})", -n) } else { n.to_string() }
}

/// The misconception's name, for the hint card's title.
pub fn name(label: Label, lang: Lang) -> &'static str {
    lookup(lang, &format!("name.{}", label.code())).unwrap_or("")
}

/// The hint at `level` (1–3). A level-2 text whose numbers the line does not have falls back to level 1.
pub fn hint(label: Label, level: u8, lang: Lang, before: &str) -> String {
    let level = level.clamp(1, 3);
    let text = lookup(lang, &format!("{}.{level}", label.code())).unwrap_or("");
    let ns = numbers(before);
    let mut out = text.to_string();
    for (k, slot) in [(0, "{n1}"), (1, "{n2}")] {
        if out.contains(slot) {
            match ns.get(k) {
                Some(&n) => out = out.replace(slot, &show(n)),
                None => return hint(label, 1, lang, before),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::ALL;

    #[test]
    fn hints_every_label_level_language_exists() {
        for lang in [Lang::En, Lang::Fr, Lang::Ar] {
            for l in ALL {
                assert!(!name(l, lang).is_empty(), "name {l:?} {lang:?}");
                for level in 1..=3 {
                    assert!(lookup(lang, &format!("{}.{level}", l.code())).is_some(), "{l:?}.{level} {lang:?}");
                }
            }
        }
    }

    #[test]
    fn hints_level2_uses_the_students_numbers() {
        let h = hint(Label::DistribFirst, 2, Lang::En, "3(x-2)=10");
        assert!(h.contains("3 by (−2)"), "{h}");
    }

    #[test]
    fn hints_level3_never_repeats_the_students_line() {
        for l in ALL {
            for lang in [Lang::En, Lang::Fr, Lang::Ar] {
                let h = hint(l, 3, lang, "3(x-2)=10");
                assert!(!h.contains("3(x-2)") && !h.contains("3(x − 2)"), "{l:?}: {h}");
            }
        }
    }

    #[test]
    fn hints_fall_back_when_numbers_are_missing() {
        assert_eq!(hint(Label::DistribFirst, 2, Lang::En, "x(x+y)"), hint(Label::DistribFirst, 1, Lang::En, ""));
    }
}
