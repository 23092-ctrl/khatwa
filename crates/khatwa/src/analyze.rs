//! A whole solution: the verdict of every line, the first wrong step, the lines that follow
//! correctly from it, whether the final answer solves the original problem, and an
//! engine-computed corrected line for the first wrong step.

use crate::check::{Ctx, Verdict, check_step};
use crate::line::{Line, classify, normalize};
use mathe::expr::{Arena, C, Id};
use mathe::parse::parse;
use mathe::print::text;
use mathe::rat::Rat;
use mathe::solve::{Field, Roots, solve};

#[derive(Clone, Debug, PartialEq)]
pub struct LineReport {
    pub kind: &'static str,
    pub verdict: Verdict,
    /// After the first wrong step, this line follows correctly from the line before it.
    pub carried: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    pub lines: Vec<LineReport>,
    pub first_wrong: Option<usize>,
    /// The last line is `x = value`: does that value solve the first equation?
    pub final_ok: Option<bool>,
    /// What the first wrong line should have been, computed from the line before it.
    pub correction: Option<String>,
}

fn kind(l: &Line) -> &'static str {
    match l {
        Line::Equation { .. } => "equation",
        Line::Continue { .. } => "continue",
        Line::Expr { .. } => "expr",
        Line::Deriv { .. } => "deriv",
        Line::FunDef { .. } => "fundef",
        Line::Blank => "blank",
        Line::Unreadable { .. } => "unreadable",
    }
}

pub fn analyze(lines: &[&str]) -> Analysis {
    let parsed: Vec<Line> = lines.iter().map(|s| classify(s)).collect();
    let mut reports = Vec::with_capacity(parsed.len());
    let mut ctx = Ctx::default();
    let mut prev: Option<usize> = None;
    let mut first_wrong = None;
    let mut ctx_at_wrong = Ctx::default();
    for (i, cur) in parsed.iter().enumerate() {
        let verdict = match (cur, prev) {
            (Line::Blank, _) => Verdict::Start,
            (Line::Unreadable { .. }, _) => Verdict::CantCheck,
            (Line::Deriv { .. }, _) => check_step(&Line::Blank, cur, &ctx),
            (_, None) => Verdict::Start,
            (_, Some(p)) => check_step(&parsed[p], cur, &ctx),
        };
        let carried = first_wrong.is_some() && matches!(verdict, Verdict::Valid | Verdict::ValidWarning(_));
        if verdict == Verdict::Invalid && first_wrong.is_none() {
            first_wrong = Some(i);
            ctx_at_wrong = ctx.clone();
        }
        if let Line::FunDef { name, expr } = cur {
            ctx.fun = Some((*name, expr.clone()));
        }
        if !matches!(cur, Line::Blank) {
            prev = Some(i);
        }
        reports.push(LineReport { kind: kind(cur), verdict, carried });
    }
    let correction = first_wrong.and_then(|w| {
        let p = (0..w).rev().find(|&j| !matches!(parsed[j], Line::Blank))?;
        correct_line(&parsed[p], &parsed[w], &ctx_at_wrong)
    });
    Analysis { final_ok: final_ok(&parsed), lines: reports, first_wrong, correction }
}

fn final_ok(parsed: &[Line]) -> Option<bool> {
    let (ol, or) = parsed.iter().find_map(|l| match l {
        Line::Equation { lhs, rhs } => Some((lhs, rhs)),
        _ => None,
    })?;
    let (lhs, rhs) = parsed.iter().rev().find(|l| !matches!(l, Line::Blank)).and_then(|l| match l {
        Line::Equation { lhs, rhs } => Some((lhs, rhs)),
        _ => None,
    })?;
    if (lhs, rhs) == (ol, or) {
        return None;
    }
    let value = match (lhs.as_str(), rhs.as_str()) {
        ("x", v) | (v, "x") => v,
        _ => return None,
    };
    let mut a = Arena::new();
    let v = parse(&mut a, value).ok()?;
    if a.has_x(v) {
        return None;
    }
    let (l, r) = (parse(&mut a, ol).ok()?, parse(&mut a, or).ok()?);
    let z = a.eval(v, C::re(0.0));
    let (u, w) = (a.eval(l, z), a.eval(r, z));
    Some(u.sub(w).abs() <= 1e-9 * (1.0 + u.abs() + w.abs()))
}

fn print_eq(a: &Arena, l: Id, r: Id) -> String {
    format!("{} = {}", text(a, l), text(a, r))
}

/// Correct next lines the engine can produce from `prev`.
fn candidates(prev: &Line, ctx: &Ctx, cur: &Line) -> Vec<String> {
    let mut a = Arena::new();
    let mut out = Vec::new();
    match (prev, cur) {
        (_, Line::Deriv { name, .. }) => {
            if let Some((n, f)) = &ctx.fun
                && n == name
                && let Ok(f) = parse(&mut a, f)
                && let Ok(d) = mathe::diff::derive(&mut a, f, &mut Vec::new())
            {
                let d = mathe::diff::simplest(&mut a, d);
                out.push(format!("{name}'(x) = {}", text(&a, d)));
            }
        }
        (Line::Equation { lhs, rhs }, _) => {
            let (Ok(l), Ok(r)) = (parse(&mut a, lhs), parse(&mut a, rhs)) else { return out };
            let (el, er) = (a.expand(l), a.expand(r));
            out.push(print_eq(&a, el, er));
            let d = a.sub(l, r);
            if let Some(p) = a.to_poly(d) {
                let deg = p.iter().rposition(|c| *c != Rat::ZERO).unwrap_or(0);
                if deg >= 1 {
                    // a·xⁿ + … = −c: unknowns on the left, the constant on the right.
                    let mut q = p.clone();
                    let c = q[0];
                    q[0] = Rat::ZERO;
                    let left = a.from_poly(&q);
                    let right = a.num(Rat::ZERO - c);
                    out.push(print_eq(&a, left, right));
                    let zero = a.num(Rat::ZERO);
                    let whole = a.from_poly(&p);
                    out.push(print_eq(&a, whole, zero));
                }
                if let Ok(Roots::Some(rs)) = solve(&mut a, l, r, Field::R, &mut Vec::new())
                    && rs.len() == 1
                {
                    out.push(format!("x = {}", text(&a, rs[0])));
                }
            }
        }
        (p, Line::Continue { .. }) => {
            let e = match p {
                Line::Expr { expr } | Line::Continue { expr } | Line::FunDef { expr, .. } | Line::Deriv { expr, .. } => expr,
                _ => return out,
            };
            if let Ok(e) = parse(&mut a, e) {
                let x = a.expand(e);
                out.push(format!("= {}", text(&a, x)));
            }
        }
        _ => {}
    }
    out
}

fn distance(s: &str, t: &str) -> usize {
    let (s, t): (Vec<char>, Vec<char>) = (s.chars().collect(), t.chars().collect());
    let mut row: Vec<usize> = (0..=t.len()).collect();
    for i in 1..=s.len() {
        let mut diag = row[0];
        row[0] = i;
        for j in 1..=t.len() {
            let up = row[j];
            row[j] = (diag + (s[i - 1] != t[j - 1]) as usize).min(row[j - 1] + 1).min(up + 1);
            diag = up;
        }
    }
    row[t.len()]
}

fn line_text(l: &Line) -> String {
    match l {
        Line::Equation { lhs, rhs } => format!("{lhs}={rhs}"),
        Line::Continue { expr } => format!("={expr}"),
        Line::Expr { expr } => expr.clone(),
        Line::Deriv { name, expr } => format!("{name}'(x)={expr}"),
        Line::FunDef { name, expr } => format!("{name}(x)={expr}"),
        Line::Blank => String::new(),
        Line::Unreadable { raw } => raw.clone(),
    }
}

/// The correct line closest to what the student wrote: what they were most likely trying to do.
fn correct_line(prev: &Line, cur: &Line, ctx: &Ctx) -> Option<String> {
    let typed = line_text(cur);
    let before = normalize(&line_text(prev));
    candidates(prev, ctx, cur)
        .into_iter()
        .filter(|c| normalize(c) != before)
        .min_by_key(|c| distance(&normalize(c), &typed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyze_wrong_distribution() {
        let r = analyze(&["3(x-2)=10", "3x-2=10", "3x=12", "x=4"]);
        assert_eq!(r.first_wrong, Some(1));
        assert!(!r.lines[1].carried);
        assert!(r.lines[2].carried && r.lines[3].carried);
        assert_eq!(r.final_ok, Some(false));
        assert_eq!(r.correction.as_deref(), Some("3x - 6 = 10"));
    }

    #[test]
    fn analyze_correct_solution() {
        let r = analyze(&["3(x-2)=10", "3x-6=10", "3x=16", "x=16/3"]);
        assert_eq!(r.first_wrong, None);
        assert_eq!(r.final_ok, Some(true));
        assert!(r.lines.iter().all(|l| !l.carried));
        assert_eq!(r.correction, None);
    }

    #[test]
    fn analyze_sign_error_correction_is_closest() {
        let r = analyze(&["3x-6=10", "3x=10-6"]);
        assert_eq!(r.first_wrong, Some(1));
        assert_eq!(r.correction.as_deref(), Some("3x = 16"));
    }

    #[test]
    fn analyze_derivative_correction() {
        let r = analyze(&["f(x)=ln(x-5)", "f'(x)=1/x"]);
        assert_eq!(r.first_wrong, Some(1));
        let c = r.correction.unwrap();
        assert!(c.starts_with("f'(x) = "), "{c}");
    }

    #[test]
    fn analyze_degenerate_inputs() {
        let r = analyze(&["3(x-2)=10"]);
        assert_eq!((r.lines.len(), r.first_wrong, r.final_ok), (1, None, None));
        let r = analyze(&["3x=12", "", "x=4"]);
        assert_eq!(r.lines[1].kind, "blank");
        assert_eq!((r.first_wrong, r.final_ok), (None, Some(true)));
        assert_eq!(analyze(&[]).lines.len(), 0);
    }
}
