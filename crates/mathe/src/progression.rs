//! Arithmetic and geometric sequences given by their common difference (or ratio) and a
//! first term: the general term and the asked term, in exact fractions.
//!
//! Command: `progression a 2 0 3 10`: arithmetic, u₀ = 2, r = 3, asked u₁₀
//! (`g` for geometric; the first term's index is 0 or 1).

use crate::steps::Lang;
use crate::{MathError, Worked};

#[derive(Clone, Copy, PartialEq)]
struct Q(i128, i128);

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

impl Q {
    fn new(n: i128, d: i128) -> Result<Q, MathError> {
        if d == 0 {
            return Err(MathError::DivZero);
        }
        let g = gcd(n, d).max(1) * d.signum();
        Ok(Q(n / g, d / g))
    }
    fn int(n: i128) -> Q {
        Q(n, 1)
    }
    fn add(self, o: Q) -> Result<Q, MathError> {
        let n = self.0.checked_mul(o.1).zip(o.0.checked_mul(self.1)).and_then(|(a, b)| a.checked_add(b)).ok_or(MathError::Unsupported)?;
        Q::new(n, self.1.checked_mul(o.1).ok_or(MathError::Unsupported)?)
    }
    fn mul(self, o: Q) -> Result<Q, MathError> {
        Q::new(self.0.checked_mul(o.0).ok_or(MathError::Unsupported)?, self.1.checked_mul(o.1).ok_or(MathError::Unsupported)?)
    }
    fn pow(self, e: i128) -> Result<Q, MathError> {
        let base = if e < 0 { Q::new(self.1, self.0)? } else { self };
        let mut r = Q::int(1);
        for _ in 0..e.abs() {
            r = r.mul(base)?;
        }
        Ok(r)
    }
    fn show(self, lang: Lang) -> String {
        let s = if self.1 == 1 { self.0.to_string() } else { format!("{}/{}", self.0, self.1) };
        if lang == Lang::En { s } else { s.replace('.', ",") }
    }
    /// In a product or after a sign: "(-2)", "(1/2)".
    fn factor(self, lang: Lang) -> String {
        if self.0 < 0 || self.1 != 1 { format!("({})", self.show(lang)) } else { self.show(lang) }
    }
}

/// "2", "-3", "1/2", "0,5" → exact.
fn parse_q(s: &str) -> Result<Q, MathError> {
    let s = s.trim().replace(',', ".");
    if let Some((n, d)) = s.split_once('/') {
        return Q::new(n.trim().parse().map_err(|_| MathError::Parse(0))?, d.trim().parse().map_err(|_| MathError::Parse(0))?);
    }
    if let Some((i, f)) = s.split_once('.') {
        let d = 10i128.checked_pow(f.len() as u32).ok_or(MathError::Parse(0))?;
        let neg = i.starts_with('-');
        let i: i128 = if i == "-" || i.is_empty() { 0 } else { i.parse().map_err(|_| MathError::Parse(0))? };
        let f: i128 = f.parse().map_err(|_| MathError::Parse(0))?;
        return Q::new(i * d + if neg { -f } else { f }, d);
    }
    Ok(Q::int(s.parse().map_err(|_| MathError::Parse(0))?))
}

fn sub(n: i128) -> String {
    n.to_string().chars().map(|c| if c == '-' { '₋' } else { char::from_u32(0x2080 + c.to_digit(10).unwrap_or(0)).unwrap_or(c) }).collect()
}

/// c + r·n, written as a student would: "2 + 3n", "5 - n", "3n".
fn linear(c: Q, r: Q, lang: Lang) -> String {
    let rn = match (r.0, r.1) {
        (1, 1) => "n".to_string(),
        (-1, 1) => "-n".to_string(),
        _ if r.1 == 1 => format!("{}n", r.0),
        _ => format!("{}n", r.factor(lang)),
    };
    if c.0 == 0 {
        return rn;
    }
    match rn.strip_prefix('-') {
        Some(pos) => format!("{} - {pos}", c.show(lang)),
        None => format!("{} + {rn}", c.show(lang)),
    }
}

pub fn progression(rest: &str, lang: Lang) -> Result<Worked, MathError> {
    let w: Vec<&str> = rest.split_whitespace().collect();
    let [kind, first, p, r, k] = w[..] else { return Err(MathError::Parse(0)) };
    let geo = match kind {
        "a" => false,
        "g" => true,
        _ => return Err(MathError::Parse(0)),
    };
    let (a, r) = (parse_q(first)?, parse_q(r)?);
    let p: i128 = p.parse().map_err(|_| MathError::Parse(0))?;
    let k: i128 = k.parse().map_err(|_| MathError::Parse(0))?;
    if !(0..=1).contains(&p) || !(0..=10_000).contains(&k) || (geo && r.0 == 0) {
        return Err(MathError::Unsupported);
    }
    let (up, uk) = (format!("u{}", sub(p)), format!("u{}", sub(k)));
    let (sa, sr) = (a.show(lang), r.show(lang));
    let (general, value, calc) = if geo {
        let e = if p == 0 { "n".to_string() } else { format!("n-{p}") };
        let v = a.mul(r.pow(k - p)?)?;
        (format!("uₙ = {up} × q^({e}) = {} × {}^({e})", sa, r.factor(lang)), v, format!("{uk} = {} × {}^{} = {}", sa, r.factor(lang), k - p, v.show(lang)))
    } else {
        let c = a.add(r.mul(Q::int(-p))?)?;
        let v = a.add(r.mul(Q::int(k - p))?)?;
        let lin = linear(c, r, lang);
        let term = if p == 0 { format!("uₙ = {up} + n·r = {lin}") } else { format!("uₙ = {up} + (n - 1)·r = {lin}") };
        (term, v, format!("{uk} = {} + {} × {} = {}", sa, r.factor(lang), k - p, v.show(lang)))
    };
    let (rl, name) = if geo { ("q", ["géométrique", "هندسية", "geometric"]) } else { ("r", ["arithmétique", "حسابية", "arithmetic"]) };
    let (question, given, gen_label) = match lang {
        Lang::Ar | Lang::Mey => (
            format!("احسب {uk} لمتتالية {} أساسها {rl} = {sr} وحدها الأول {up} = {sa}.", name[1]),
            format!("(uₙ) متتالية {} أساسها {rl} = {sr} وحدها الأول {up} = {sa}.", name[1]),
            "الحد العام:",
        ),
        Lang::En => (
            format!("Compute {uk} for the {} sequence with {} {rl} = {sr} and first term {up} = {sa}.", name[2], if geo { "ratio" } else { "common difference" }),
            format!("(uₙ) is {} with {} {rl} = {sr} and first term {up} = {sa}.", name[2], if geo { "ratio" } else { "common difference" }),
            "General term:",
        ),
        Lang::Fr => (
            format!("Calculer {uk} pour la suite {} de raison {rl} = {sr} et de premier terme {up} = {sa}.", name[0]),
            format!("(uₙ) est {} de raison {rl} = {sr} et de premier terme {up} = {sa}.", name[0]),
            "Terme général :",
        ),
    };
    Ok(Worked { question, steps: vec![given, format!("{gen_label} {general}"), calc], answer: format!("{uk} = {}", value.show(lang)), verified: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms() {
        let w = progression("a 2 0 3 10", Lang::Fr).unwrap();
        assert_eq!(w.answer, "u₁₀ = 32");
        assert!(w.steps[1].ends_with("= 2 + 3n"), "{}", w.steps[1]);
        assert_eq!(progression("a 5 1 -1/2 3", Lang::Fr).unwrap().answer, "u₃ = 4");
        assert_eq!(progression("g 3 0 2 5", Lang::Fr).unwrap().answer, "u₅ = 96");
        assert_eq!(progression("g 8 1 1/2 4", Lang::Ar).unwrap().answer, "u₄ = 1");
        assert_eq!(progression("a 0,5 0 1,5 2", Lang::Fr).unwrap().answer, "u₂ = 7/2");
    }
}
