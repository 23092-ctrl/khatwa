//! One line of a student's solution: what kind it is, in a normalized form the engine reads.

use mathe::expr::Arena;
use mathe::parse::{parse, parse_equation};

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// `3(x-2)=10`
    Equation { lhs: String, rhs: String },
    /// `= 3x - 6`: continues the expression of the line before.
    Continue { expr: String },
    /// `x^2 + 2x + 1`
    Expr { expr: String },
    /// `f'(x) = 2x`
    Deriv { name: char, expr: String },
    /// `f(x) = x^2`
    FunDef { name: char, expr: String },
    Blank,
    Unreadable { raw: String },
}

/// ASCII, no spaces, decimal point: `3×(x−2) = 2,5x²` → `3*(x-2)=2.5x^2`.
pub fn normalize(s: &str) -> String {
    // A decimal comma touches digits on both sides as typed; `{1, 2}` keeps its comma.
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(cs.len());
    for (i, &c) in cs.iter().enumerate() {
        let digit = |j: Option<usize>| j.and_then(|j| cs.get(j)).is_some_and(|c| c.is_ascii_digit());
        match c {
            c if c.is_whitespace() => {}
            '−' | '–' => out.push('-'),
            '×' | '·' | '∙' => out.push('*'),
            '÷' | ':' => out.push('/'),
            '²' => out.push_str("^2"),
            '³' => out.push_str("^3"),
            ',' if digit(i.checked_sub(1)) && digit(Some(i + 1)) => out.push('.'),
            _ => out.push(c),
        }
    }
    out
}

fn reads_expr(s: &str) -> bool {
    !s.is_empty() && parse(&mut Arena::new(), s).is_ok()
}

/// `f(x)` or `f'(x)` at the start of a left side: the function's name and whether it is primed.
fn function_head(lhs: &str) -> Option<(char, bool)> {
    let mut cs = lhs.chars();
    let name = cs.next().filter(|c| c.is_ascii_alphabetic() && *c != 'x')?;
    let rest: String = cs.collect();
    match rest.as_str() {
        "(x)" => Some((name, false)),
        "'(x)" | "’(x)" => Some((name, true)),
        _ => None,
    }
}

pub fn classify(raw: &str) -> Line {
    let s = normalize(raw);
    if s.is_empty() {
        return Line::Blank;
    }
    let bad = || Line::Unreadable { raw: raw.trim().to_string() };
    if let Some(rest) = s.strip_prefix('=') {
        return if reads_expr(rest) { Line::Continue { expr: rest.to_string() } } else { bad() };
    }
    if let Some((lhs, rhs)) = s.split_once('=') {
        if rhs.contains('=') {
            return bad();
        }
        if let Some((name, primed)) = function_head(lhs) {
            if !reads_expr(rhs) {
                return bad();
            }
            let expr = rhs.to_string();
            return if primed { Line::Deriv { name, expr } } else { Line::FunDef { name, expr } };
        }
        return if parse_equation(&mut Arena::new(), &s).is_ok() {
            Line::Equation { lhs: lhs.to_string(), rhs: rhs.to_string() }
        } else {
            bad()
        };
    }
    if reads_expr(&s) { Line::Expr { expr: s } } else { bad() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_normalize() {
        assert_eq!(normalize("3×(x−2) = 2,5x²"), "3*(x-2)=2.5x^2");
        assert_eq!(normalize("6 ÷ 2 · x"), "6/2*x");
        assert_eq!(normalize("S = {1, 2}"), "S={1,2}");
    }

    #[test]
    fn line_classify() {
        assert_eq!(classify("3(x-2)=10"), Line::Equation { lhs: "3(x-2)".into(), rhs: "10".into() });
        assert_eq!(classify("10 = 3x − 6"), Line::Equation { lhs: "10".into(), rhs: "3x-6".into() });
        assert_eq!(classify("= 3x - 6"), Line::Continue { expr: "3x-6".into() });
        assert_eq!(classify("f'(x) = 2x"), Line::Deriv { name: 'f', expr: "2x".into() });
        assert_eq!(classify("f(x)=x^2"), Line::FunDef { name: 'f', expr: "x^2".into() });
        assert_eq!(classify("x² + 2x + 1"), Line::Expr { expr: "x^2+2x+1".into() });
        assert_eq!(classify("   "), Line::Blank);
        assert!(matches!(classify("3x +* = 2"), Line::Unreadable { .. }));
        assert!(matches!(classify("x = 2 = 3"), Line::Unreadable { .. }));
    }
}
