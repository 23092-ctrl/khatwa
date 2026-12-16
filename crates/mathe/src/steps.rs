//! Steps are language-neutral (a key plus arguments). Sentences come from one
//! template file per language in `lang/`, so a teacher can fix or add a language
//! without touching the code.

use crate::expr::{Arena, Id};
use crate::print;
use crate::rat::Rat;

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    E(Id),
    R(Rat),
    /// Printed as `a ; b ; c` (a solution set).
    List(Vec<Id>),
    /// Fixed text: `+∞`, a form like `0/0`.
    T(&'static str),
    /// A one-sided point: `2⁺`, `0⁻`.
    Side(Id, char),
    /// An expression in parentheses when it is a sum: `lim (x - 1)`.
    P(Id),
    /// Text already formatted (an interval, a table).
    S(String),
    /// An interval between two printed ends, formatted per language before rendering.
    Interval(Box<Arg>, Box<Arg>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub key: &'static str,
    pub args: Vec<Arg>,
}

impl Step {
    pub fn new(key: &'static str, args: Vec<Arg>) -> Step {
        Step { key, args }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Fr,
    /// Modern Standard Arabic.
    Ar,
    /// Hassaniya (ISO 639-3 `mey`). Falls back to Arabic for missing sentences.
    Mey,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::Ar, Lang::Fr, Lang::En, Lang::Mey];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
            Lang::Ar => "ar",
            Lang::Mey => "mey",
        }
    }

    pub fn from_code(c: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == c)
    }

    fn table(self) -> &'static str {
        match self {
            Lang::En => include_str!("../lang/en.txt"),
            Lang::Fr => include_str!("../lang/fr.txt"),
            Lang::Ar => include_str!("../lang/ar.txt"),
            Lang::Mey => include_str!("../lang/mey.txt"),
        }
    }

    fn fallback(self) -> Option<Lang> {
        match self {
            Lang::Mey => Some(Lang::Ar),
            Lang::Ar | Lang::Fr => Some(Lang::En),
            Lang::En => None,
        }
    }

    /// The template for `key`, from this language or its fallback.
    pub fn template(self, key: &str) -> Option<&'static str> {
        let found = self.table().lines().find_map(|l| {
            let (k, v) = l.split_once(" = ")?;
            (k.trim() == key && !l.starts_with('#')).then(|| v.trim())
        });
        found.or_else(|| self.fallback()?.template(key))
    }

    pub fn has_own(self, key: &str) -> bool {
        self.table().lines().any(|l| l.split_once(" = ").is_some_and(|(k, _)| k.trim() == key))
    }
}

/// Fills `{0}`, `{1}`… with the printed arguments. In Arabic, each formula is wrapped in
/// Unicode isolates (LRI … PDI) so it stays left to right inside the right-to-left sentence.
pub fn render(a: &Arena, lang: Lang, key: &str, args: &[Arg]) -> String {
    let s = render_raw(a, lang, key, args);
    if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s }
}

/// Wraps every run of non-Arabic text that contains math in LRI … PDI.
pub(crate) fn isolate_math(s: &str) -> String {
    let arabic = |c: char| ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{0750}'..='\u{077F}').contains(&c);
    let mut out = String::with_capacity(s.len() + 16);
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        // Prose punctuation at the edges ("«…» : T0 = …") stays in the Arabic flow.
        let prose = |c: char| c.is_whitespace() || "«»:،؛.,!".contains(c);
        let core = run.trim_matches(prose);
        if core.chars().any(|c| c.is_ascii_alphanumeric() || "=+-*/^√∞πℝℂ'(){}[]|≡".contains(c)) {
            let lead = &run[..run.len() - run.trim_start_matches(prose).len()];
            let tail = &run[run.trim_end_matches(prose).len()..];
            out.push_str(lead);
            out.push('\u{2066}');
            out.push_str(core);
            out.push('\u{2069}');
            out.push_str(tail);
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in s.chars() {
        if arabic(c) || c == '،' || c == '؟' {
            flush(&mut run, &mut out);
            out.push(c);
        } else {
            run.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

fn render_raw(a: &Arena, lang: Lang, key: &str, args: &[Arg]) -> String {
    let t = lang.template(key).unwrap_or_else(|| panic!("mathe: no template for {key}"));
    let mut out = String::with_capacity(t.len() + 32);
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let close = after.find('}');
        match close.and_then(|c| after[..c].parse::<usize>().ok().map(|n| (c, n))) {
            Some((c, n)) => {
                match args.get(n) {
                    Some(Arg::E(id)) => out.push_str(&print::text(a, *id)),
                    Some(Arg::R(r)) => out.push_str(&r.to_string()),
                    Some(Arg::List(ids)) => {
                        let parts: Vec<String> = ids.iter().map(|&i| print::text(a, i)).collect();
                        out.push_str(&parts.join(" ; "));
                    }
                    Some(Arg::T(t)) => out.push_str(t),
                    Some(Arg::S(t)) => out.push_str(t),
                    Some(Arg::Interval(..)) => panic!("mathe: interval not formatted for {key}"),
                    Some(Arg::P(id)) => {
                        let t = print::text(a, *id);
                        if matches!(a.node(*id), crate::expr::Node::Add(..)) {
                            out.push('(');
                            out.push_str(&t);
                            out.push(')');
                        } else {
                            out.push_str(&t);
                        }
                    }
                    Some(Arg::Side(id, sd)) => {
                        out.push_str(&print::text(a, *id));
                        out.push(if *sd == '+' { '⁺' } else { '⁻' });
                    }
                    None => panic!("mathe: template {key} uses {{{n}}} but has {} args", args.len()),
                }
                rest = &after[c + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
