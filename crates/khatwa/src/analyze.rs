//! A whole solution: the verdict of every line, the first wrong step, the lines that follow
//! correctly from it, whether the final answer solves the original problem, and an
//! engine-computed corrected line for the first wrong step.

use crate::check::{Ctx, Verdict, Warn, check_step, constant_value, holds_at, real_solutions};
use crate::line::{Line, classify, normalize};
use mathe::expr::{Arena, Id};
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
    /// The last line gives the answer (`x = 4`, `x = 2 or x = -2`, `S = {…}`): does it give
    /// exactly the solutions of the first equation?
    pub final_ok: Option<bool>,
    /// Details of that check, when the last line is an answer to a first equation.
    pub final_check: Option<FinalCheck>,
    /// Wrong lines after the first one that are wrong relative to the line just before them:
    /// independent mistakes, not consequences of the first.
    pub later_errors: Vec<usize>,
    /// What the first wrong line should have been, computed from the line before it.
    pub correction: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FinalCheck {
    /// Values given that solve the original equation.
    pub correct: Vec<String>,
    /// Solutions of the original equation the answer does not give.
    pub missing: Vec<String>,
    /// Values given that do not solve it.
    pub extra: Vec<String>,
}

/// The values of an answer line: `x = 2`, `x = 2 or x = -2` (also `ou`, `أو`), `x = ±2`,
/// `S = {2 ; -2}`, `S = ∅`. `None` when the line is not an answer.
pub fn answer_values(raw: &str) -> Option<Vec<String>> {
    let t = raw.trim();
    let set = t.strip_prefix('S').map(str::trim_start).and_then(|r| r.strip_prefix('=')).map(str::trim);
    if let Some(set) = set {
        if set == "∅" || set.replace(' ', "") == "{}" {
            return Some(vec![]);
        }
        let inner = set.strip_prefix('{')?.strip_suffix('}')?;
        // `;` separates values (a comma can be a decimal comma); `, ` with a space also does.
        let parts: Vec<String> = inner.split(';').flat_map(|p| p.split(", ")).map(normalize).filter(|p| !p.is_empty()).collect();
        return parts.iter().all(|p| constant_value(p).is_some()).then_some(parts);
    }
    let n = normalize(t);
    let mut out = vec![];
    for part in n.split("or").flat_map(|p| p.split("ou")).flat_map(|p| p.split("أو")) {
        let v = part.strip_prefix("x=")?;
        if let Some(m) = v.strip_prefix('±') {
            out.push(m.to_string());
            out.push(format!("-{m}"));
        } else {
            out.push(v.to_string());
        }
    }
    (!out.is_empty() && out.iter().all(|v| constant_value(v).is_some())).then_some(out)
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
    // Answers with several values (or a set) are not equations: they are checked by solutions.
    let answers: Vec<Option<Vec<String>>> =
        lines.iter().zip(&parsed).map(|(s, l)| if matches!(l, Line::Equation { .. }) { None } else { answer_values(s) }).collect();
    let mut reports = Vec::with_capacity(parsed.len());
    let mut ctx = Ctx::default();
    let mut prev: Option<usize> = None;
    let mut first_wrong = None;
    let mut ctx_at_wrong = Ctx::default();
    for (i, cur) in parsed.iter().enumerate() {
        let verdict = match (cur, prev) {
            (_, Some(p)) if answers[i].is_some() => match &parsed[p] {
                Line::Equation { lhs, rhs } => answer_verdict(lhs, rhs, answers[i].as_deref().unwrap_or(&[])),
                _ => Verdict::CantCheck,
            },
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
        let k = if answers[i].is_some() { "answer" } else { kind(cur) };
        reports.push(LineReport { kind: k, verdict, carried });
    }
    let correction = first_wrong.and_then(|w| {
        let p = (0..w).rev().find(|&j| !matches!(parsed[j], Line::Blank))?;
        correct_line(&parsed[p], &parsed[w], &ctx_at_wrong)
    });
    let later_errors = first_wrong
        .map(|w| reports.iter().enumerate().skip(w + 1).filter(|(_, r)| r.verdict == Verdict::Invalid).map(|(i, _)| i).collect())
        .unwrap_or_default();
    let final_check = final_check(lines, &parsed, &answers);
    let final_ok = final_check.as_ref().map(|f| f.missing.is_empty() && f.extra.is_empty());
    Analysis { final_ok, final_check, later_errors, lines: reports, first_wrong, correction }
}

/// An answer line against the equation just before it: the same solutions, or not.
fn answer_verdict(lhs: &str, rhs: &str, values: &[String]) -> Verdict {
    let Some(sols) = real_solutions(lhs, rhs) else { return Verdict::CantCheck };
    let given: Vec<f64> = values.iter().filter_map(|v| constant_value(v)).collect();
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + a.abs());
    let all_given_solve = given.iter().all(|&g| holds_at(lhs, rhs, g));
    let all_found = sols.iter().all(|(s, _)| given.iter().any(|&g| near(g, *s)));
    match (all_given_solve, all_found) {
        (true, true) => Verdict::Valid,
        (true, false) => Verdict::ValidWarning(Warn::LostSolutions),
        _ => Verdict::Invalid,
    }
}

/// The last line as an answer to the first equation of the solution.
fn final_check(lines: &[&str], parsed: &[Line], answers: &[Option<Vec<String>>]) -> Option<FinalCheck> {
    let first = parsed.iter().position(|l| matches!(l, Line::Equation { .. }))?;
    let Line::Equation { lhs, rhs } = &parsed[first] else { return None };
    let last = (0..parsed.len()).rev().find(|&i| !matches!(parsed[i], Line::Blank))?;
    if last == first {
        return None;
    }
    let values = match (&answers[last], &parsed[last]) {
        (Some(v), _) => v.clone(),
        (None, Line::Equation { .. }) => answer_values(lines[last])?,
        _ => return None,
    };
    let given: Vec<(f64, String)> = values.iter().filter_map(|v| constant_value(v).map(|x| (x, v.clone()))).collect();
    let (correct, extra): (Vec<_>, Vec<_>) = given.iter().partition(|(x, _)| holds_at(lhs, rhs, *x));
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + a.abs());
    let missing = real_solutions(lhs, rhs)
        .unwrap_or_default()
        .into_iter()
        .filter(|(s, _)| !given.iter().any(|(g, _)| near(*g, *s)))
        .map(|(_, t)| t)
        .collect();
    Some(FinalCheck {
        correct: correct.into_iter().map(|(_, t)| t.clone()).collect(),
        missing,
        extra: extra.into_iter().map(|(_, t)| t.clone()).collect(),
    })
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
    fn analyze_final_answer_forms() {
        let r = analyze(&["x^2=4", "x=2"]);
        assert_eq!(r.final_ok, Some(false));
        assert_eq!(r.final_check.unwrap().missing, vec!["-2".to_string()]);
        let r = analyze(&["x^2=4", "x=2 or x=-2"]);
        assert_eq!((r.final_ok, r.lines[1].kind, r.lines[1].verdict), (Some(true), "answer", Verdict::Valid));
        assert_eq!(analyze(&["x^2=4", "x=±2"]).final_ok, Some(true));
        assert_eq!(analyze(&["x^2-5x+6=0", "S={2;3}"]).final_ok, Some(true));
        assert_eq!(analyze(&["x^2+1=0", "S=∅"]).final_ok, Some(true));
        let r = analyze(&["x^2=4", "x=2 ou x=3"]);
        assert_eq!((r.final_ok, r.lines[1].verdict), (Some(false), Verdict::Invalid));
        assert_eq!(r.final_check.unwrap().extra, vec!["3".to_string()]);
    }

    #[test]
    fn analyze_independent_later_mistakes() {
        let r = analyze(&["3x+1=7", "3x=6", "x=3", "x=4"]);
        assert_eq!((r.first_wrong, r.later_errors.clone()), (Some(2), vec![3]));
        // Two mistakes that cancel: right final answer, wrong reasoning.
        let r = analyze(&["2(x+1)=8", "2x+1=8", "2x=7", "x=3"]);
        assert_eq!((r.first_wrong, r.later_errors.clone(), r.final_ok), (Some(1), vec![3], Some(true)));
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
