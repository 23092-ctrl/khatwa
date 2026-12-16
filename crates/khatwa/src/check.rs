//! Is line k+1 a valid step from line k? Decided by the exact engine, never by the model.

use crate::line::Line;
use mathe::expr::{Arena, C, Id};
use mathe::parse::parse;
use mathe::rat::Rat;
use mathe::solve::{Field, Roots, solve};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Valid,
    ValidWarning(Warn),
    Invalid,
    CantCheck,
    /// A new starting point (a definition, or a line unrelated to the one before): nothing to check.
    Start,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warn {
    /// The step loses solutions (e.g. dividing by x).
    LostSolutions,
    /// The step adds solutions (e.g. squaring both sides).
    GainedSolutions,
}

/// What earlier lines established: the last function defined, for `f'(x) = …` lines.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub fun: Option<(char, String)>,
}

/// Real probe points; negative ones catch answers right only for x > 0.
const PROBES: [f64; 9] = [0.37, 1.3, 2.71, 4.2, 7.9, -0.63, -1.7, -3.3, -6.1];

/// The value at `x` when it is a finite real number.
fn real_at(a: &Arena, id: Id, x: f64) -> Option<f64> {
    let v = a.eval(id, C::re(x));
    (v.re.is_finite() && v.im.is_finite() && v.im.abs() <= 1e-9 * (1.0 + v.re.abs())).then_some(v.re)
}

fn close(u: f64, v: f64) -> bool {
    (u - v).abs() <= 1e-7 * (1.0 + u.abs().max(v.abs()))
}

/// The expression a line leaves for a following `= …` line to continue.
fn current_expr(l: &Line) -> Option<&str> {
    match l {
        Line::Expr { expr } | Line::Continue { expr } | Line::FunDef { expr, .. } | Line::Deriv { expr, .. } => {
            Some(expr)
        }
        _ => None,
    }
}

fn same_expr(p: &str, q: &str) -> Verdict {
    let mut a = Arena::new();
    let (Ok(e), Ok(f)) = (parse(&mut a, p), parse(&mut a, q)) else { return Verdict::CantCheck };
    if let (Some(u), Some(v)) = (a.to_poly(e), a.to_poly(f)) {
        let trim = |mut p: Vec<Rat>| {
            while p.last() == Some(&Rat::ZERO) {
                p.pop();
            }
            p
        };
        return if trim(u) == trim(v) { Verdict::Valid } else { Verdict::Invalid };
    }
    let mut tested = 0;
    for x in PROBES {
        let (Some(u), Some(v)) = (real_at(&a, e, x), real_at(&a, f, x)) else { continue };
        if !close(u, v) {
            return Verdict::Invalid;
        }
        tested += 1;
    }
    if tested >= 3 { Verdict::Valid } else { Verdict::CantCheck }
}

/// Real solutions of `lhs = rhs`: exact for polynomials, else found numerically on [-50, 50].
/// `None` when they cannot be determined.
enum Sols {
    All,
    Set(Vec<f64>),
}

fn solutions(lhs: &str, rhs: &str) -> Option<Sols> {
    let mut a = Arena::new();
    let (l, r) = (parse(&mut a, lhs).ok()?, parse(&mut a, rhs).ok()?);
    let d = a.sub(l, r);
    if a.to_poly(d).is_some() {
        return match solve(&mut a, l, r, Field::R, &mut Vec::new()).ok()? {
            Roots::All => Some(Sols::All),
            Roots::Some(rs) => {
                let mut v: Vec<f64> = rs.iter().filter_map(|&r| real_at(&a, r, 0.0)).collect();
                v.sort_by(f64::total_cmp);
                Some(Sols::Set(v))
            }
        };
    }
    numeric_roots(&a, d).map(Sols::Set)
}

/// Sign changes of a continuous real function, refined by bisection. A change across a pole
/// (|g| large at the bracket) is not a root.
fn numeric_roots(a: &Arena, g: Id) -> Option<Vec<f64>> {
    const N: usize = 20_000;
    let (lo, hi) = (-50.0, 50.0);
    let step = (hi - lo) / N as f64;
    let mut roots: Vec<f64> = Vec::new();
    let mut prev: Option<(f64, f64)> = None;
    let mut seen = 0;
    for i in 0..=N {
        let x = lo + i as f64 * step;
        let Some(y) = real_at(a, g, x) else {
            prev = None;
            continue;
        };
        seen += 1;
        if y == 0.0 {
            roots.push(x);
        } else if let Some((px, py)) = prev
            && py != 0.0
            && py.signum() != y.signum()
        {
            let (mut l, mut r, mut fl) = (px, x, py);
            for _ in 0..60 {
                let m = 0.5 * (l + r);
                let Some(fm) = real_at(a, g, m) else { break };
                if fm.signum() == fl.signum() {
                    l = m;
                    fl = fm;
                } else {
                    r = m;
                }
            }
            let m = 0.5 * (l + r);
            if real_at(a, g, m).is_some_and(|v| v.abs() < 1e-6) {
                roots.push(m);
            }
        }
        prev = Some((x, y));
    }
    if seen < N / 100 {
        return None;
    }
    roots.dedup_by(|u, v| close(*u, *v) || (*u - *v).abs() < 1e-6);
    Some(roots)
}

fn subset(p: &[f64], q: &[f64]) -> bool {
    p.iter().all(|u| q.iter().any(|v| (u - v).abs() <= 1e-6 * (1.0 + u.abs())))
}

/// (L₁ − R₁) / (L₂ − R₂) is a non-zero constant: the same equation multiplied through.
fn proportional(p: (&str, &str), q: (&str, &str)) -> bool {
    let mut a = Arena::new();
    let parsed = (|| Some((parse(&mut a, p.0).ok()?, parse(&mut a, p.1).ok()?, parse(&mut a, q.0).ok()?, parse(&mut a, q.1).ok()?)))();
    let Some((l1, r1, l2, r2)) = parsed else { return false };
    let (g, h) = (a.sub(l1, r1), a.sub(l2, r2));
    let mut ratio: Option<f64> = None;
    let mut tested = 0;
    for x in PROBES {
        let (Some(u), Some(v)) = (real_at(&a, g, x), real_at(&a, h, x)) else { continue };
        if v.abs() < 1e-12 {
            continue;
        }
        let k = u / v;
        if k.abs() < 1e-12 || ratio.is_some_and(|r| !close(r, k)) {
            return false;
        }
        ratio = Some(k);
        tested += 1;
    }
    tested >= 3
}

fn same_equation(p: (&str, &str), q: (&str, &str)) -> Verdict {
    if proportional(p, q) {
        return Verdict::Valid;
    }
    let (Some(s), Some(t)) = (solutions(p.0, p.1), solutions(q.0, q.1)) else { return Verdict::CantCheck };
    match (s, t) {
        (Sols::All, Sols::All) => Verdict::Valid,
        (Sols::All, Sols::Set(_)) => Verdict::ValidWarning(Warn::LostSolutions),
        (Sols::Set(_), Sols::All) => Verdict::ValidWarning(Warn::GainedSolutions),
        (Sols::Set(s), Sols::Set(t)) => match (subset(&s, &t), subset(&t, &s)) {
            (true, true) => Verdict::Valid,
            (false, true) => Verdict::ValidWarning(Warn::LostSolutions),
            (true, false) => Verdict::ValidWarning(Warn::GainedSolutions),
            (false, false) => Verdict::Invalid,
        },
    }
}

fn derivative_ok(f: &str, d: &str) -> Verdict {
    let mut a = Arena::new();
    let (Ok(f), Ok(d)) = (parse(&mut a, f), parse(&mut a, d)) else { return Verdict::CantCheck };
    // Central differences at every probe where f and d are real; the extra probes reach
    // functions defined only far from 0, such as ln(x - 5).
    let h = 1e-6;
    let mut tested = 0;
    for x in PROBES.into_iter().chain([5.5, 6.3, 9.1, 12.7, 20.3]) {
        let (Some(fp), Some(fm), Some(dx)) = (real_at(&a, f, x + h), real_at(&a, f, x - h), real_at(&a, d, x)) else {
            continue;
        };
        let num = (fp - fm) / (2.0 * h);
        if (num - dx).abs() > 1e-4 * (1.0 + dx.abs()) {
            return Verdict::Invalid;
        }
        tested += 1;
    }
    if tested >= 2 { Verdict::Valid } else { Verdict::CantCheck }
}

pub fn check_step(prev: &Line, cur: &Line, ctx: &Ctx) -> Verdict {
    match cur {
        Line::Blank => Verdict::Start,
        Line::Unreadable { .. } => Verdict::CantCheck,
        Line::FunDef { .. } => Verdict::Start,
        Line::Deriv { name, expr } => match &ctx.fun {
            Some((n, f)) if n == name => derivative_ok(f, expr),
            _ => Verdict::CantCheck,
        },
        Line::Continue { expr } => match current_expr(prev) {
            Some(p) => same_expr(p, expr),
            None => Verdict::CantCheck,
        },
        Line::Equation { lhs, rhs } => match prev {
            Line::Equation { lhs: pl, rhs: pr } => same_equation((pl, pr), (lhs, rhs)),
            _ => Verdict::Start,
        },
        Line::Expr { .. } => Verdict::Start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::classify;

    fn step(p: &str, q: &str) -> Verdict {
        check_step(&classify(p), &classify(q), &Ctx::default())
    }

    #[test]
    fn check_equations() {
        assert_eq!(step("3(x-2)=10", "3x-6=10"), Verdict::Valid);
        assert_eq!(step("3(x-2)=10", "3x-2=10"), Verdict::Invalid);
        assert_eq!(step("3x-6=10", "10=3x-6"), Verdict::Valid);
        assert_eq!(step("3x-6=10", "3x-6=10"), Verdict::Valid);
        assert_eq!(step("3x=16", "x=16/3"), Verdict::Valid);
        assert_eq!(step("3x=12", "x=4"), Verdict::Valid);
        assert_eq!(step("x^2=4x", "x=4"), Verdict::ValidWarning(Warn::LostSolutions));
        assert_eq!(step("x=3", "x^2=9"), Verdict::ValidWarning(Warn::GainedSolutions));
        assert_eq!(step("x^2-5x+6=0", "(x-2)(x-3)=0"), Verdict::Valid);
        assert_eq!(step("x^2-5x+6=0", "(x+2)(x-3)=0"), Verdict::Invalid);
    }

    #[test]
    fn check_non_polynomial_equations() {
        assert_eq!(step("ln(x)=1", "x=e"), Verdict::Valid);
        assert_eq!(step("e^(2x)=e", "2x=1"), Verdict::Valid);
        assert_eq!(step("e^(2x)=e", "2x=0"), Verdict::Invalid);
    }

    #[test]
    fn check_expressions() {
        assert_eq!(step("x^2+2x+1", "= (x+1)^2"), Verdict::Valid);
        assert_eq!(step("x^2+2x+1", "= (x+2)^2"), Verdict::Invalid);
        assert_eq!(step("ln(x^2)", "= 2ln(x)"), Verdict::Valid);
        assert_eq!(step("(x+3)^2", "= x^2+9"), Verdict::Invalid);
        assert_eq!(step("f(x)=(x+1)^2", "= x^2+2x+1"), Verdict::Valid);
    }

    #[test]
    fn check_derivatives() {
        let ctx = Ctx { fun: Some(('f', "ln(x-5)".into())) };
        let d = |s: &str| check_step(&classify("f(x)=ln(x-5)"), &classify(s), &ctx);
        assert_eq!(d("f'(x)=1/x"), Verdict::Invalid);
        assert_eq!(d("f'(x)=1/(x-5)"), Verdict::Valid);
        assert_eq!(d("g'(x)=1/(x-5)"), Verdict::CantCheck);
    }

    #[test]
    fn check_unreadable_and_starts() {
        assert_eq!(step("3x=12", "3x +* 2"), Verdict::CantCheck);
        assert_eq!(step("x^2+1", "f(x)=x^2"), Verdict::Start);
        assert_eq!(step("x^2+1", "x=2"), Verdict::Start);
    }
}
