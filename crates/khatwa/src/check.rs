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
    /// Complex roots as (re, im); numeric roots are real.
    Set(Vec<(f64, f64)>),
}

fn solutions(lhs: &str, rhs: &str) -> Option<Sols> {
    let mut a = Arena::new();
    let (l, r) = (parse(&mut a, lhs).ok()?, parse(&mut a, rhs).ok()?);
    let d = a.sub(l, r);
    if a.to_poly(d).is_some() {
        // Over ℂ: `x² + 1 = −3` and `x² + 2x + 4 = −3` both have no real root, yet one is not
        // a correct rewriting of the other.
        return match solve(&mut a, l, r, Field::C, &mut Vec::new()).ok()? {
            Roots::All => Some(Sols::All),
            Roots::Some(rs) => {
                let v: Option<Vec<(f64, f64)>> = rs
                    .iter()
                    .map(|&r| {
                        let z = a.eval(r, C::re(0.0));
                        (z.re.is_finite() && z.im.is_finite()).then_some((z.re, z.im))
                    })
                    .collect();
                Some(Sols::Set(v?))
            }
        };
    }
    numeric_roots(&a, d).map(|v| Sols::Set(v.into_iter().map(|x| (x, 0.0)).collect()))
}

/// Sample points: dense on [-50, 50], then geometric out to ±10⁴, where bac answers can land.
fn grid() -> Vec<f64> {
    let mut g: Vec<f64> = (0..=20_000).map(|i| -50.0 + i as f64 * 0.005).collect();
    let mut x = 50.0;
    while x < 1e4 {
        x *= 1.002;
        g.push(x);
        g.push(-x);
    }
    g.sort_by(f64::total_cmp);
    g
}

/// Sign changes of a continuous real function, refined by bisection. A change across a pole
/// is rejected because the value at the refined point is not near zero.
fn numeric_roots(a: &Arena, g: Id) -> Option<Vec<f64>> {
    let pts = grid();
    let mut roots: Vec<f64> = Vec::new();
    let mut prev: Option<(f64, f64)> = None;
    let mut seen = 0;
    for &x in &pts {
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
            for _ in 0..80 {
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
            if real_at(a, g, m).is_some_and(|v| v.abs() < 1e-6 * (1.0 + m.abs())) {
                roots.push(m);
            }
        }
        prev = Some((x, y));
    }
    if seen < pts.len() / 100 {
        return None;
    }
    roots.dedup_by(|u, v| (*u - *v).abs() < 1e-6 * (1.0 + u.abs()));
    Some(roots)
}

fn subset(p: &[(f64, f64)], q: &[(f64, f64)]) -> bool {
    let near = |u: (f64, f64), v: (f64, f64)| {
        let m = 1.0 + u.0.abs() + u.1.abs();
        (u.0 - v.0).abs() <= 1e-6 * m && (u.1 - v.1).abs() <= 1e-6 * m
    };
    p.iter().all(|&u| q.iter().any(|&v| near(u, v)))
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

/// `lhs = rhs` holds at the real number z (complex roots are not checked this way).
fn satisfies(eq: (&str, &str), z: (f64, f64)) -> bool {
    if z.1.abs() > 1e-9 {
        return false;
    }
    let mut a = Arena::new();
    let (Ok(l), Ok(r)) = (parse(&mut a, eq.0), parse(&mut a, eq.1)) else { return false };
    let (Some(u), Some(v)) = (real_at(&a, l, z.0), real_at(&a, r, z.0)) else { return false };
    (u - v).abs() <= 1e-7 * (1.0 + u.abs() + v.abs())
}

/// `p / q` for polynomials (coefficients from x⁰ up) when it divides exactly with a
/// non-constant quotient: the step multiplied or divided the equation by an expression in x.
fn divides_by_nonconstant(p: &[Rat], q: &[Rat]) -> bool {
    let deg = |v: &[Rat]| v.iter().rposition(|c| !c.is_zero());
    let (Some(dp), Some(dq)) = (deg(p), deg(q)) else { return false };
    // A constant q would mean the equation became `k = 0`: never a legitimate step.
    if dp <= dq || dq == 0 {
        return false;
    }
    let mut r: Vec<Rat> = p[..=dp].to_vec();
    let lead = q[dq];
    for k in (0..=dp - dq).rev() {
        let c = r[k + dq] / lead;
        for j in 0..=dq {
            r[k + j] = r[k + j] - c * q[j];
        }
    }
    r.iter().all(|c| c.is_zero())
}

/// Both equations are polynomial: (L − R) for each, as coefficient lists.
fn polys(p: (&str, &str), q: (&str, &str)) -> Option<(Vec<Rat>, Vec<Rat>)> {
    let mut a = Arena::new();
    let (l1, r1, l2, r2) = (parse(&mut a, p.0).ok()?, parse(&mut a, p.1).ok()?, parse(&mut a, q.0).ok()?, parse(&mut a, q.1).ok()?);
    let (d1, d2) = (a.sub(l1, r1), a.sub(l2, r2));
    Some((a.to_poly(d1)?, a.to_poly(d2)?))
}

fn same_solutions(p: (&str, &str), q: (&str, &str)) -> Verdict {
    if proportional(p, q) {
        return Verdict::Valid;
    }
    let (Some(mut s), Some(mut t)) = (solutions(p.0, p.1), solutions(q.0, q.1)) else { return Verdict::CantCheck };
    // The numeric scan only covers [-50, 50]: a root one side found is added to the other
    // side when it satisfies it too.
    if let (Sols::Set(u), Sols::Set(v)) = (&mut s, &mut t) {
        let (u0, v0) = (u.clone(), v.clone());
        u.extend(v0.into_iter().filter(|&z| satisfies(p, z)));
        v.extend(u0.into_iter().filter(|&z| satisfies(q, z)));
    }
    match (s, t) {
        (Sols::All, Sols::All) => Verdict::Valid,
        (Sols::All, Sols::Set(_)) => Verdict::ValidWarning(Warn::LostSolutions),
        (Sols::Set(_), Sols::All) => Verdict::ValidWarning(Warn::GainedSolutions),
        (Sols::Set(s), Sols::Set(t)) => match (subset(&s, &t), subset(&t, &s)) {
            (true, true) => Verdict::Valid,
            // For polynomial equations, a change of solutions is legitimate only when the
            // step divided (or multiplied) by an expression in x: (x−4)² = 0 → x² − 16 = 0
            // gains −4 but is an algebra mistake, not a squaring.
            (false, true) => match polys(p, q) {
                Some((u, v)) if !divides_by_nonconstant(&u, &v) => Verdict::Invalid,
                _ => Verdict::ValidWarning(Warn::LostSolutions),
            },
            (true, false) => match polys(p, q) {
                Some((u, v)) if !divides_by_nonconstant(&v, &u) => Verdict::Invalid,
                _ => Verdict::ValidWarning(Warn::GainedSolutions),
            },
            (false, false) => Verdict::Invalid,
        },
    }
}

/// Real solutions of `q` where `p` is undefined: (x² − 1)/(x − 1) = 2 → x + 1 = 2 lets x = 1 in.
fn outside_domain(p: (&str, &str), q: (&str, &str)) -> bool {
    let Some(Sols::Set(roots)) = solutions(q.0, q.1) else { return false };
    let mut a = Arena::new();
    let (Ok(l), Ok(r)) = (parse(&mut a, p.0), parse(&mut a, p.1)) else { return false };
    roots.iter().filter(|z| z.1.abs() <= 1e-9).any(|&(x, _)| real_at(&a, l, x).is_none() || real_at(&a, r, x).is_none())
}

/// Same solutions, and no solution of the new line outside the old line's domain.
fn same_equation(p: (&str, &str), q: (&str, &str)) -> Verdict {
    match same_solutions(p, q) {
        Verdict::Valid if outside_domain(p, q) => Verdict::ValidWarning(Warn::GainedSolutions),
        v => v,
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

/// Real solutions of `lhs = rhs`, each with its exact text when the engine solves it
/// (`16/3`, `-2`), else a decimal. `None` when every number is a solution or they are unknown.
pub fn real_solutions(lhs: &str, rhs: &str) -> Option<Vec<(f64, String)>> {
    let mut a = Arena::new();
    let (l, r) = (parse(&mut a, lhs).ok()?, parse(&mut a, rhs).ok()?);
    let d = a.sub(l, r);
    if a.to_poly(d).is_some() {
        return match solve(&mut a, l, r, Field::R, &mut Vec::new()).ok()? {
            Roots::All => None,
            Roots::Some(rs) => Some(rs.iter().filter_map(|&z| real_at(&a, z, 0.0).map(|v| (v, mathe::print::text(&a, z)))).collect()),
        };
    }
    numeric_roots(&a, d).map(|v| v.into_iter().map(|x| (x, format!("{:.4}", x).trim_end_matches('0').trim_end_matches('.').to_string())).collect())
}

/// The value of an expression with no unknown, when it is a real number.
pub fn constant_value(e: &str) -> Option<f64> {
    let mut a = Arena::new();
    let id = parse(&mut a, e).ok()?;
    if a.has_x(id) {
        return None;
    }
    real_at(&a, id, 0.0)
}

/// `lhs = rhs` holds at x (a real number).
pub fn holds_at(lhs: &str, rhs: &str, x: f64) -> bool {
    satisfies((lhs, rhs), (x, 0.0))
}

/// The two expressions are equal (used to test a replayed mistake against the student's line).
pub fn equal_exprs(p: &str, q: &str) -> bool {
    same_expr(p, q) == Verdict::Valid
}

/// The two equations have the same solutions. Fast enough to run on thousands of replayed
/// candidates: exact solution sets for polynomial equations, otherwise only "the same equation
/// multiplied through" (no numeric root search).
pub fn equal_equations(p: (&str, &str), q: (&str, &str)) -> bool {
    if proportional(p, q) {
        return true;
    }
    polys(p, q).is_some() && same_equation(p, q) == Verdict::Valid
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
        assert_eq!(step("(x-4)^2=0", "x^2-16=0"), Verdict::Invalid);
        assert_eq!(step("(x+1)^2=x^2+5", "x^2+1=x^2+5"), Verdict::Invalid);
        // Domain: the new line has a solution where the old one is undefined.
        assert_eq!(step("(x^2-1)/(x-1)=2", "x+1=2"), Verdict::ValidWarning(Warn::GainedSolutions));
        assert_eq!(step("(x^2-1)/(x-1)=3", "x+1=3"), Verdict::Valid);
        assert_eq!(step("ln(x)+ln(x-1)=ln(2)", "ln(x^2-x)=ln(2)"), Verdict::ValidWarning(Warn::GainedSolutions));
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
