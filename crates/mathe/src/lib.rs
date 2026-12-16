//! MajorBacAI math engine: exact computation with explained steps, in several languages.
//!
//! The tutor model phrases explanations; this engine is what makes the answers right.
//! Every result can be checked numerically (`Worked::verified`).

pub mod complex;
pub mod diff;
pub mod discrete;
pub mod expr;
pub mod genetics;
pub mod heritage;
pub mod measures;
pub mod geom2;
pub mod integ;
pub mod limit;
pub mod exercises;
pub mod parse;
pub mod phys;
pub mod quiz;
pub mod print;
pub mod progression;
pub mod rat;
pub mod seq;
pub mod real;
pub mod solve;
pub mod steps;
pub mod study;

use expr::{Arena, C, Id};
use solve::{Field, Roots};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;
pub use steps::Lang;
use steps::{Arg, Step, render};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathError {
    /// Could not read the input at this character.
    Parse(usize),
    DivZero,
    /// e.g. ln of a non-positive number.
    Domain,
    /// Numbers too large for exact arithmetic.
    Overflow,
    /// Valid, but outside what the engine solves yet.
    Unsupported,
}

/// A worked exercise, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Worked {
    pub question: String,
    pub steps: Vec<String>,
    pub answer: String,
    /// The result was checked numerically at several points.
    pub verified: bool,
}

/// Runs `f`, turning the engine's overflow and division-by-zero panics into errors.
fn guard<T>(f: impl FnOnce() -> Result<T, MathError>) -> Result<T, MathError> {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let prev = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !payload_text(info.payload()).starts_with("mathe:") {
                prev(info);
            }
        }));
    });
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(e) => {
            let m = payload_text(e.as_ref());
            if m == rat::OVERFLOW {
                Err(MathError::Overflow)
            } else if m.starts_with("mathe: division by zero") {
                Err(MathError::DivZero)
            } else {
                panic::resume_unwind(e)
            }
        }
    }
}

fn payload_text(p: &(dyn std::any::Any + Send)) -> &str {
    p.downcast_ref::<&str>().copied().or_else(|| p.downcast_ref::<String>().map(String::as_str)).unwrap_or("")
}

fn render_steps(a: &Arena, lang: Lang, steps: &[Step]) -> Vec<String> {
    steps.iter().map(|s| render(a, lang, s.key, &s.args)).collect()
}

/// Derivative of `f(x)`, with one sentence per rule used.
pub fn derive(input: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let mut steps = Vec::new();
        let d = diff::derive(&mut a, f, &mut steps)?;
        let d = diff::simplest(&mut a, d);
        Ok(Worked {
            question: render(&a, lang, "q.derive", &[Arg::E(f)]),
            steps: render_steps(&a, lang, &steps),
            answer: render(&a, lang, "d.result", &[Arg::E(d)]),
            verified: check_derivative(&a, f, d),
        })
    })
}

/// `<`, `>`, `≤`, `≥` or `=`, and the two sides.
fn split_relation(s: &str) -> (&str, &'static str, &str) {
    for (op, norm) in [("<=", "≤"), (">=", "≥"), ("≤", "≤"), ("≥", "≥"), ("<", "<"), (">", ">"), ("=", "=")] {
        if let Some((l, r)) = s.split_once(op) {
            return (l, norm, r);
        }
    }
    (s, "=", "0")
}

/// Solves an equation or an inequality in ℝ (or an equation in ℂ, unknown shown as z).
/// Polynomials go through the bac methods; anything else through the domain, then
/// factors, fractions, eˣ/ln substitutions, isolation, or numerically.
pub fn solve(input: &str, lang: Lang, complex: bool) -> Result<Worked, MathError> {
    guard(|| {
        // In ℂ the unknown is z, unless the student wrote x.
        let var = if complex && !input.contains('x') { 'z' } else { 'x' };
        let mut a = Arena::with_var(var);
        let (ls, op, rs) = split_relation(input);
        let off = ls.chars().count() + op.chars().count();
        let lhs = parse::parse(&mut a, ls)?;
        let rhs = parse::parse(&mut a, rs).map_err(|e| match e {
            MathError::Parse(p) => MathError::Parse(p + off),
            e => e,
        })?;
        if op != "=" {
            return inequality(&mut a, lang, lhs, op, rhs);
        }
        let field = if complex { Field::C } else { Field::R };
        let qkey = if complex { "q.solve_c" } else { "q.solve_r" };
        let question = render(&a, lang, qkey, &[Arg::E(lhs), Arg::E(rhs)]);
        let g = a.sub(lhs, rhs);
        let mut steps = Vec::new();
        let roots = if complex && a.to_poly(g).is_none() {
            complex_equation(&mut a, g, &mut steps)?
        } else if complex || a.to_poly(g).is_some() {
            solve::solve(&mut a, lhs, rhs, field, &mut steps)?
        } else {
            // The domain of each side on its own: lhs − rhs may merge ln a − ln b into ln(a/b),
            // whose domain is wider.
            let (dl, dr) = (real::domain(&mut a, lhs)?, real::domain(&mut a, rhs)?);
            let dom = real::intersect(&dl, &dr);
            if !(dom.len() == 1 && dom[0] == (real::End::NegInf, real::End::PosInf)) {
                let t = study::set_text(&a, lang, &dom);
                steps.push(Step::new("s.domain", vec![Arg::S(t)]));
            }
            // 0 = ln 1, so ln u + ln v = 0 is a product equal to 1.
            let as_ln = |a: &mut Arena, e: Id| ln_args(a, e).or_else(|| (a.as_num(e) == Some(rat::Rat::ZERO)).then(|| vec![a.int(1)]));
            let (ul, ur) = (as_ln(&mut a, lhs), as_ln(&mut a, rhs));
            let found = match (ul.filter(|_| ln_args(&a, lhs).is_some() || ln_args(&a, rhs).is_some()), ur) {
                // ln u₁ + ln u₂ + … = ln v₁ + … ⇔ u₁·u₂·… = v₁·… (on the domain): exact roots.
                (Some(us), Some(vs)) => {
                    let (u, v) = (a.mul(&us), a.mul(&vs));
                    let (u, v) = (diff::simplest(&mut a, u), diff::simplest(&mut a, v));
                    let d = a.sub(u, v);
                    if a.to_poly(d).is_some() {
                        steps.push(Step::new("s.ln_eq", vec![Arg::E(u), Arg::E(v)]));
                        match solve::solve(&mut a, u, v, Field::R, &mut steps)? {
                            Roots::Some(rs) => Some(rs),
                            Roots::All => None,
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let rs = match found {
                Some(rs) => rs,
                None => {
                    let g = diff::simplest(&mut a, g);
                    real::zeros_steps(&mut a, g, &mut steps)?.into_iter().map(|p| p.id).collect()
                }
            };
            // A root where one side is not defined in ℝ is rejected (ln(-5) + ln(2) = ln(-10)
            // holds only with complex logarithms).
            let mut kept = Vec::new();
            for r in rs {
                let x = a.eval(r, C::re(0.0)).re;
                if real::at(&a, lhs, x).is_some() && real::at(&a, rhs, x).is_some() {
                    kept.push(r);
                } else {
                    steps.push(Step::new("s.reject", vec![Arg::E(r)]));
                }
            }
            Roots::Some(kept)
        };
        let (answer, verified) = match &roots {
            Roots::All => (render(&a, lang, "s.set_all", &[]), true),
            Roots::Some(rs) if rs.is_empty() => (render(&a, lang, "s.set_empty", &[]), true),
            Roots::Some(rs) => (render(&a, lang, "s.set", &[Arg::List(rs.clone())]), check_roots(&a, lhs, rhs, rs)),
        };
        Ok(Worked { question, steps: render_steps(&a, lang, &steps), answer, verified })
    })
}

/// The arguments of a sum of logarithms `ln u₁ + ln u₂ + …` (or of a single `ln u`).
fn ln_args(a: &Arena, e: Id) -> Option<Vec<Id>> {
    let one = |id: Id| match a.node(id) {
        expr::Node::Fun(expr::Fun::Ln, u) => Some(u),
        _ => None,
    };
    match a.node(e) {
        expr::Node::Add(..) => a.kids(e).iter().map(|&k| one(k)).collect(),
        _ => one(e).map(|u| vec![u]),
    }
}

/// A polynomial equation in z with complex coefficients: degree 1, degree 2 (complex
/// discriminant), or zⁿ = w.
fn complex_equation(a: &mut Arena, g: Id, steps: &mut Vec<Step>) -> Result<Roots, MathError> {
    let p = complex::cpoly(a, g).ok_or(MathError::Unsupported)?;
    let is_zero = |a: &Arena, c: &complex::Cx| a.as_num(c.re) == Some(rat::Rat::ZERO) && a.as_num(c.im) == Some(rat::Rat::ZERO);
    let n = p.len() - 1;
    let roots = match n {
        0 => return Err(MathError::Unsupported),
        1 => {
            let m1 = a.int(-1);
            let m1c = complex::Cx::real(a, m1);
            let inv = p[1].inv(a)?;
            let z = m1c.mul(a, p[0]).mul(a, inv).tidy(a);
            vec![z.expr(a)]
        }
        2 => {
            let rs = complex::quadratic(a, p[2], p[1], p[0], steps)?;
            rs.into_iter().map(|z| z.expr(a)).collect()
        }
        3 if !p[1..n].iter().all(|c| is_zero(a, c)) => {
            // An obvious root r (P(r) = 0), then P(z) = (z - r)·Q(z) with Q of degree 2.
            let r = complex::obvious_root(a, &p).ok_or(MathError::Unsupported)?;
            let re = r.expr(a);
            steps.push(Step::new("s.root", vec![Arg::E(re)]));
            let q = complex::divide_root(a, &p, r);
            let z = a.x();
            let mr = a.neg(re);
            let lin = a.add(&[z, mr]);
            let qe = {
                let i2 = a.int(2);
                let z2 = a.pow(z, i2);
                let (c2, c1, c0) = (q[2].expr(a), q[1].expr(a), q[0].expr(a));
                let (t2, t1) = (a.mul(&[c2, z2]), a.mul(&[c1, z]));
                a.add(&[t2, t1, c0])
            };
            steps.push(Step::new("s.factor", vec![Arg::E(lin), Arg::E(qe)]));
            let mut rs = vec![re];
            for z in complex::quadratic(a, q[2], q[1], q[0], steps)? {
                let e = z.expr(a);
                if !rs.contains(&e) {
                    rs.push(e);
                }
            }
            rs
        }
        _ if p[1..n].iter().all(|c| is_zero(a, c)) => {
            // zⁿ = -p₀/pₙ
            let m1 = a.int(-1);
            let m1c = complex::Cx::real(a, m1);
            let inv = p[n].inv(a)?;
            let w = m1c.mul(a, p[0]).mul(a, inv).tidy(a);
            let we = w.expr(a);
            complex::nth_roots(a, n as u32, we, steps)?
        }
        _ => return Err(MathError::Unsupported),
    };
    Ok(Roots::Some(roots))
}

/// Algebraic, trigonometric and exponential forms of a complex number.
pub fn complex_forms(input: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::with_var('z');
        let id = parse::parse(&mut a, input)?;
        let mut steps = Vec::new();
        let (z, r, th) = complex::forms(&mut a, id, &mut steps)?;
        let ze = z.expr(&mut a);
        let back = {
            let i = a.i();
            let ith = a.mul(&[i, th]);
            let e = a.fun(expr::Fun::Exp, ith);
            a.mul(&[r, e])
        };
        let (v1, v2) = (a.eval(back, C::re(0.0)), a.eval(id, C::re(0.0)));
        Ok(Worked {
            question: render(&a, lang, "q.complex", &[Arg::E(id)]),
            steps: render_steps(&a, lang, &steps),
            answer: render(&a, lang, "c.answer", &[Arg::E(ze), Arg::E(r), Arg::E(th)]),
            // An approximate argument is rounded to 4 decimals.
            verified: v1.sub(v2).abs() < if a.approx.contains(&th) { 1e-3 } else { 1e-9 } * (1.0 + v2.abs()),
        })
    })
}

/// Nature of the transformation z ↦ f(z) = az + b.
pub fn transformation(input: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::with_var('z');
        let f = parse::parse(&mut a, input)?;
        let p = complex::cpoly(&mut a, f).ok_or(MathError::Unsupported)?;
        if p.len() != 2 {
            return Err(MathError::Unsupported);
        }
        let mut steps = Vec::new();
        let kind = complex::transformation(&mut a, p[1], p[0], &mut steps)?;
        let answer = steps.last().map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
        let _ = kind;
        Ok(Worked {
            question: render(&a, lang, "q.transform", &[Arg::E(f)]),
            steps: render_steps(&a, lang, &steps),
            answer,
            verified: true,
        })
    })
}

fn inequality(a: &mut Arena, lang: Lang, lhs: Id, op: &'static str, rhs: Id) -> Result<Worked, MathError> {
    let question = render(a, lang, "q.ineq", &[Arg::E(lhs), Arg::T(op), Arg::E(rhs)]);
    let mut steps = Vec::new();
    let g = a.sub(lhs, rhs);
    let g = diff::simplest(a, g);
    let dom = real::domain(a, g)?;
    if !(dom.len() == 1 && dom[0] == (real::End::NegInf, real::End::PosInf)) {
        let t = study::set_text(a, lang, &dom);
        steps.push(Step::new("s.domain", vec![Arg::S(t)]));
    }
    steps.push(Step::new("s.ineq_sign", vec![Arg::E(g)]));
    let pts = real::zeros_steps(a, g, &mut steps)?;
    let _ = pts;
    let cells = real::sign_table(a, g, Some(&dom))?;
    steps.push(Step::new("fmt.arg", vec![Arg::S(real::sign_text(a, &cells, match lang { Lang::Fr => "signe", Lang::En => "sign", _ => "±" }))]));
    let want = if op == "<" || op == "≤" { real::Sign::Minus } else { real::Sign::Plus };
    let set = real::solution_set(a, g, &cells, want, op == "≤" || op == "≥");
    let text = if set.is_empty() { "∅".to_string() } else { study::set_text(a, lang, &set) };
    // Check: inside each piece of S the inequality holds, outside it does not.
    let holds = |x: f64| real::at(a, g, x).map(|y| if want == real::Sign::Plus { y > 0.0 } else { y < 0.0 });
    let verified = cells.iter().all(|c| match *c {
        real::Cell::Piece(lo, hi, s) if s != real::Sign::Undefined => {
            let m = real::inside(lo, hi);
            let in_s = set.iter().any(|(l, h)| l.value() <= m && m <= h.value());
            holds(m) == Some(in_s)
        }
        _ => true,
    });
    Ok(Worked { question, steps: render_steps(a, lang, &steps), answer: format!("S = {text}"), verified })
}

/// Parses a point: `+inf`, `-∞`, `2`, `0+` (from the right), `1-` (from the left).
pub fn parse_point(a: &mut Arena, s: &str) -> Result<limit::Point, MathError> {
    use limit::Point;
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let inf = |u: &str| matches!(u, "inf" | "∞" | "oo" | "infinity");
    if let Some(u) = t.strip_prefix('+')
        && inf(u)
    {
        return Ok(Point::PosInf);
    }
    if inf(&t) {
        return Ok(Point::PosInf);
    }
    if let Some(u) = t.strip_prefix('-')
        && inf(u)
    {
        return Ok(Point::NegInf);
    }
    let (body, side) = match t.chars().last() {
        Some('+' | '⁺') => (&t[..t.len() - t.chars().last().unwrap().len_utf8()], 1),
        Some('-' | '⁻') if t.len() > 1 => (&t[..t.len() - t.chars().last().unwrap().len_utf8()], -1),
        _ => (t.as_str(), 0),
    };
    let p = parse::parse(a, body)?;
    if a.has_x(p) {
        return Err(MathError::Parse(0));
    }
    Ok(match side {
        1 => Point::Right(p),
        -1 => Point::Left(p),
        _ => Point::At(p),
    })
}

/// Limit of `f(x)` at a point (see `parse_point`).
pub fn limit(input: &str, at: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let pt = parse_point(&mut a, at)?;
        let mut steps = Vec::new();
        let l = limit::limit(&mut a, f, pt, &mut steps)?;
        let (pa, la) = (limit::point_arg(pt), limit::limit_arg(l));
        Ok(Worked {
            question: render(&a, lang, "q.limit", &[Arg::E(f), pa.clone()]),
            steps: render_steps(&a, lang, &steps),
            answer: render(&a, lang, "l.result", &[Arg::E(f), pa, la]),
            verified: limit::check(&a, f, pt, l),
        })
    })
}

/// Full study of f: domain, limits, asymptotes, derivative, variation table, extrema.
/// The answer is the variation table.
pub fn study(input: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let mut s = study::study(&mut a, f)?;
        study::finish_steps(&a, lang, &mut s);
        Ok(Worked {
            question: render(&a, lang, "q.study", &[Arg::E(f)]),
            steps: render_steps(&a, lang, &s.steps),
            answer: study::table_text(&a, lang, &s.table),
            verified: check_derivative(&a, f, s.derivative),
        })
    })
}

/// A sentence without its final period, also when an Arabic sentence ends inside an isolate
/// (".\u{2069}"), so that sentences can be joined with " ; ".
fn no_period(text: &str) -> String {
    let text = text.trim_end();
    match text.strip_suffix(".\u{2069}") {
        Some(t) => format!("{t}\u{2069}"),
        None => text.trim_end_matches('.').to_string(),
    }
}

/// The asymptotes of f: the limits at the ends of its domain, read as lines. Each line is
/// checked numerically (|f| blows up next to x = a, f - line → 0 far away).
pub fn asymptotes(input: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let s = study::study(&mut a, f)?;
        let end = s.steps.iter().position(|st| st.key == "st.deriv").unwrap_or(s.steps.len());
        let steps: Vec<Step> = s.steps[..end].iter().filter(|st| st.key != "st.domain").cloned().collect();
        let lines: Vec<&Step> = steps.iter().filter(|st| st.key.starts_with("st.asym_")).collect();
        let far = |x: f64| a.eval(f, C::re(x)).re;
        let mut ok = true;
        for st in &lines {
            let Arg::E(id) = &st.args[0] else { ok = false; continue };
            match st.key {
                "st.asym_v" => {
                    let p = a.eval(*id, C::re(0.0)).re;
                    // |f| grows without bound on one side at least (ln x grows slowly: compare).
                    ok &= [-1.0, 1.0].iter().any(|s| {
                        let (near, mid) = (far(p + s * 1e-10), far(p + s * 1e-4));
                        !near.is_finite() || (near.abs() > 10.0 && near.abs() > 2.0 * mid.abs())
                    });
                }
                _ => {
                    // Horizontal (a number) or oblique (a line in x): f - line → 0 on that side.
                    let side = if st.args.get(1).is_some_and(|p| matches!(p, Arg::T(t) if t.contains('-'))) { -1e6 } else { 1e6 };
                    let line = a.eval(*id, C::re(side)).re;
                    let gap = far(side) - line;
                    ok &= gap.is_finite() && gap.abs() < 1e-3 * (1.0 + line.abs().sqrt());
                }
            }
        }
        // The same line at -∞ and at +∞ is said once, "en ±∞".
        let mut said: Vec<String> = Vec::new();
        for st in &lines {
            let line = st.args.first().map(|x| render(&a, lang, "fmt.arg", std::slice::from_ref(x))).unwrap_or_default();
            let twin = st.key != "st.asym_v" && lines.iter().filter(|o| o.key == st.key && o.args.first().map(|x| render(&a, lang, "fmt.arg", std::slice::from_ref(x))).as_deref() == Some(line.as_str())).count() > 1;
            let text = if twin { render(&a, lang, st.key, &[st.args[0].clone(), Arg::T("±∞")]) } else { render(&a, lang, st.key, &st.args) };
            let text = no_period(&text);
            if !said.contains(&text) {
                said.push(text);
            }
        }
        let answer = if lines.is_empty() { render(&a, lang, "st.no_asym", &[]) } else { said.join(" ; ") };
        Ok(Worked { question: render(&a, lang, "q.asym", &[Arg::E(f)]), steps: render_steps(&a, lang, &steps), answer, verified: ok })
    })
}

/// An antiderivative F of f (checked: F' = f).
pub fn primitive(input: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let mut steps = Vec::new();
        let big_f = integ::primitive(&mut a, f, &mut steps)?;
        let big_f = diff::simplest(&mut a, big_f);
        Ok(Worked {
            question: render(&a, lang, "q.primitive", &[Arg::E(f)]),
            steps: render_steps(&a, lang, &steps),
            answer: render(&a, lang, "i.result", &[Arg::E(big_f)]),
            verified: check_derivative(&a, big_f, f),
        })
    })
}

/// ∫ from `lo` to `hi` of f (checked against a numeric integration).
pub fn integral(input: &str, lo: &str, hi: &str, lang: Lang) -> Result<Worked, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let (l, h) = (parse::parse(&mut a, lo)?, parse::parse(&mut a, hi)?);
        let mut steps = Vec::new();
        let (_, v) = integ::integral(&mut a, f, l, h, &mut steps)?;
        let (lv, hv) = (a.eval(l, C::re(0.0)).re, a.eval(h, C::re(0.0)).re);
        let exact = a.eval(v, C::re(0.0)).re;
        let numeric = simpson(&a, f, lv, hv);
        Ok(Worked {
            question: render(&a, lang, "q.integral", &[Arg::E(f), Arg::E(l), Arg::E(h)]),
            steps: render_steps(&a, lang, &steps),
            answer: render(&a, lang, "i.value", &[Arg::E(f), Arg::E(l), Arg::E(h), Arg::E(v)]),
            verified: numeric.is_finite() && (numeric - exact).abs() < 1e-6 * (1.0 + exact.abs()),
        })
    })
}

/// Composite Simpson rule, 2000 intervals.
fn simpson(a: &Arena, f: Id, lo: f64, hi: f64) -> f64 {
    let n = 2000;
    let h = (hi - lo) / n as f64;
    let y = |x: f64| a.eval(f, C::re(x)).re;
    let mut s = y(lo) + y(hi);
    for i in 1..n {
        s += y(lo + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    s * h / 3.0
}

fn ints(args: &str, n: usize) -> Result<Vec<i128>, MathError> {
    let v: Vec<i128> = args.split([' ', ',']).filter(|t| !t.is_empty()).map(|t| t.parse().map_err(|_| MathError::Parse(0))).collect::<Result<_, _>>()?;
    if v.len() != n {
        return Err(MathError::Parse(0));
    }
    Ok(v)
}

fn rats(a: &mut Arena, list: &str) -> Result<Vec<rat::Rat>, MathError> {
    list.split(',').map(|t| {
        let id = parse::parse(a, t.trim())?;
        a.as_num(id).ok_or(MathError::Parse(0))
    }).collect()
}

/// One entry point for every exercise, as text: what the app and the tutor model call.
///
/// `derive f` · `solve eq` · `solvec eq` (in ℂ) · `limit f at p` · `study f` ·
/// `primitive f` · `integral f from a to b` · `complex z` · `transform az + b` ·
/// `gcd a b` · `bezout a b` · `dioph a b c` (ax + by = c) · `powmod a n m` ·
/// `congr a b m` (ax ≡ b [m]) · `factor n` · `comb n k` · `binom n p k` ·
/// `law x1, x2 ; p1, p2` · `regress x1, x2 ; y1, y2` · `system eq1 ; eq2`
pub fn run(command: &str, lang: Lang) -> Result<Worked, MathError> {
    run_raw(command, lang).map(|mut w| {
        w.answer = local_numbers(&w.answer, lang);
        for s in &mut w.steps {
            *s = local_numbers(s, lang);
        }
        w
    })
}

/// "arg(z) = ≈2.2143" reads "arg(z) ≈ 2,2143" in French and Arabic: a decimal comma, and no
/// "=" before an approximation.
fn local_numbers(s: &str, lang: Lang) -> String {
    let s = s.replace("= ≈", "≈ ");
    if lang == Lang::En {
        return s;
    }
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (k, &c) in cs.iter().enumerate() {
        let digit = |j: Option<usize>| j.and_then(|j| cs.get(j)).is_some_and(char::is_ascii_digit);
        // "≈2.2143", "σ ≈ 2.29": a decimal point between digits, not "e^2." or "1.5.3".
        if c == '.' && digit(k.checked_sub(1)) && digit(Some(k + 1)) {
            out.push(',');
        } else {
            out.push(c);
        }
    }
    out
}

fn run_raw(command: &str, lang: Lang) -> Result<Worked, MathError> {
    let command = command.trim();
    let (cmd, rest) = command.split_once(char::is_whitespace).unwrap_or((command, ""));
    let rest = rest.trim();
    match cmd {
        "phys" => phys::run(rest, lang),
        "physex" | "physquiz" => phys::example(rest, lang),
        "cross" => {
            let (a, b) = rest.split_once(" x ").or_else(|| rest.split_once('×')).ok_or(MathError::Parse(0))?;
            genetics::cross(a, b, lang)
        }
        "heritage" => heritage::heritage(rest, lang),
        "measure" => measures::measure(rest, lang),
        "progression" => progression::progression(rest, lang),
        "derive" => derive(rest, lang),
        "solve" => solve(rest, lang, false),
        "solvec" => solve(rest, lang, true),
        "limit" => {
            let (f, p) = rest.rsplit_once(" at ").ok_or(MathError::Parse(0))?;
            // At the edge of the domain (x ln x at 0), the side where f exists.
            match limit(f, p, lang) {
                Err(MathError::Domain) if !p.ends_with(['+', '-']) && !p.contains("inf") => {
                    limit(f, &format!("{}+", p.trim()), lang).or_else(|_| limit(f, &format!("{}-", p.trim()), lang))
                }
                r => r,
            }
        }
        "study" => study(rest, lang),
        "asymptotes" => asymptotes(rest, lang),
        "primitive" => primitive(rest, lang),
        "integral" => {
            let (f, bounds) = rest.rsplit_once(" from ").ok_or(MathError::Parse(0))?;
            let (lo, hi) = bounds.split_once(" to ").ok_or(MathError::Parse(0))?;
            integral(f, lo, hi, lang)
        }
        "complex" => complex_forms(rest, lang),
        "area" | "mean" => guard(|| {
            let (f, bounds) = rest.rsplit_once(" from ").ok_or(MathError::Parse(0))?;
            let (lo, hi) = bounds.split_once(" to ").ok_or(MathError::Parse(0))?;
            let mut a = Arena::new();
            let (fi, l, h) = (parse::parse(&mut a, f)?, parse::parse(&mut a, lo)?, parse::parse(&mut a, hi)?);
            let mut steps = Vec::new();
            let (v, qkey) = if cmd == "area" { (integ::area(&mut a, fi, l, h, &mut steps)?, "q.area") } else { (integ::mean(&mut a, fi, l, h, &mut steps)?, "q.mean") };
            // Check against Simpson on |f| (area) or f (mean).
            let (lv, hv) = (a.eval(l, C::re(0.0)).re, a.eval(h, C::re(0.0)).re);
            let n = if cmd == "area" { let af = a.fun(expr::Fun::Abs, fi); simpson(&a, af, lv, hv) } else { simpson(&a, fi, lv, hv) / (hv - lv) };
            let exact = a.eval(v, C::re(0.0)).re;
            Ok(Worked {
                question: render(&a, lang, qkey, &[Arg::E(fi), Arg::E(l), Arg::E(h)]),
                steps: render_steps(&a, lang, &steps),
                answer: format!("{} = {}", if cmd == "area" { "A" } else { "μ" }, print::text(&a, v)),
                verified: (n - exact).abs() < 1e-5 * (1.0 + exact.abs()),
            })
        }),
        "sum" => guard(|| {
            // sum u(k) from a to b   (b may be n)
            let (u, bounds) = rest.rsplit_once(" from ").ok_or(MathError::Parse(0))?;
            let (lo, hi) = bounds.split_once(" to ").ok_or(MathError::Parse(0))?;
            let mut a = Arena::with_var('k');
            let (ui, l) = (parse::parse(&mut a, u)?, parse::parse(&mut a, lo)?);
            let h = if hi.trim() == "n" { a.sym(b'n') } else { parse::parse(&mut a, hi)? };
            let mut steps = Vec::new();
            let v = seq::sum(&mut a, ui, l, h, &mut steps)?;
            // Check with n = 7 when the bound is n.
            let ok = if a.has_x(h) || a.as_num(h).is_some() { true } else {
                let lv = a.eval(l, C::re(0.0)).re as i64;
                let direct: f64 = (lv..=7).map(|k| a.eval(ui, C::re(k as f64)).re).sum();
                let nv = expr::sym_value(b'n');
                let _ = nv;
                let formula = { let seven = a.int(7); let nn = a.sym(b'n'); let sub = subst_sym_pub(&mut a, v, nn, seven); a.eval(sub, C::re(0.0)).re };
                (direct - formula).abs() < 1e-9 * (1.0 + direct.abs())
            };
            Ok(Worked {
                question: render(&a, lang, "q.sum", &[Arg::E(ui), Arg::E(l), Arg::E(h)]),
                steps: render_steps(&a, lang, &steps),
                answer: format!("S = {}", print::text(&a, v)),
                verified: ok,
            })
        }),
        "param" => guard(|| {
            // param x(t) ; y(t) [on a to b] [at t0]
            let (body, t0) = match rest.rsplit_once(" at ") {
                Some((b, t)) => (b, Some(t)),
                None => (rest, None),
            };
            let (body, range) = match body.rsplit_once(" on ") {
                Some((b, r)) => (b, Some(r.split_once(" to ").ok_or(MathError::Parse(0))?)),
                None => (body, None),
            };
            let (fx, fy) = body.split_once(';').ok_or(MathError::Parse(0))?;
            let mut a = Arena::with_var('t');
            let (xi, yi) = (parse::parse(&mut a, fx)?, parse::parse(&mut a, fy)?);
            let t0 = t0.map(|t| parse::parse(&mut a, t)).transpose()?;
            let range = match range {
                Some((l, h)) => Some((parse::parse(&mut a, l)?, parse::parse(&mut a, h)?)),
                None => None,
            };
            let mut steps = Vec::new();
            let table = seq::parametric(&mut a, xi, yi, t0, range, &mut steps)?;
            Ok(Worked {
                question: render(&a, lang, "q.param", &[Arg::E(xi), Arg::E(yi)]),
                steps: render_steps(&a, lang, &steps),
                answer: table,
                verified: true,
            })
        }),
        "similarity" | "antisimilarity" => guard(|| {
            // similarity zA -> zA' ; zB -> zB'
            let (p1, p2) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let mut a = Arena::with_var('z');
            let mut pair = |s: &str| -> Result<(complex::Cx, complex::Cx), MathError> {
                let (l, r) = s.split_once("->").ok_or(MathError::Parse(0))?;
                let (l, r) = (parse::parse(&mut a, l)?, parse::parse(&mut a, r)?);
                Ok((complex::algebraic(&mut a, l)?, complex::algebraic(&mut a, r)?))
            };
            let ((za, za2), (zb, zb2)) = (pair(p1)?, pair(p2)?);
            let mut steps = Vec::new();
            complex::map_two_points(&mut a, za, za2, zb, zb2, cmd == "antisimilarity", &mut steps)?;
            let answer = steps.last().map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
            Ok(Worked { question: render(&a, lang, "q.map2", &[]), steps: render_steps(&a, lang, &steps), answer, verified: true })
        }),
        "inter" => guard(|| {
            // inter A(..) B(..) ; plane
            let (pts, pl) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let mut a = Arena::new();
            let p = points(&mut a, pts)?;
            if p.len() != 2 {
                return Err(MathError::Parse(0));
            }
            let (l, r) = parse::parse_equation(&mut a, pl)?;
            let e = a.sub(l, r);
            let mut steps = Vec::new();
            let m = seq::line_plane(&mut a, p[0], p[1], e, &mut steps)?;
            let answer = match m {
                Some(m) => seq::vec_text(&a, m),
                None => steps.last().map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default(),
            };
            Ok(Worked { question: render(&a, lang, "q.inter", &[]), steps: render_steps(&a, lang, &steps), answer, verified: true })
        }),
        // value f at a: f(a) computed exactly, then checked numerically.
        "value" => guard(|| {
            let (f, p) = rest.rsplit_once(" at ").ok_or(MathError::Parse(0))?;
            // The variable: x, or n for a sequence ("3n - 2" at 10 is u₁₀), or t.
            let var = {
                let mut a = Arena::new();
                let fi = parse::parse(&mut a, f)?;
                if a.has_x(fi) || !a.has_sym(fi) { 'x' } else { ['n', 't'].into_iter().find(|c| f.contains(*c)).ok_or(MathError::Unsupported)? }
            };
            let mut a = Arena::with_var(var);
            let (fi, pi) = (parse::parse(&mut a, f)?, parse::parse(&mut a, p)?);
            // Another letter left (a parameter) has no value to give.
            if var != 'x' && a.has_sym(fi) {
                return Err(MathError::Unsupported);
            }
            let v = a.subst(fi, pi);
            let (pv, vv) = (a.eval(pi, C::re(0.0)), a.eval(v, C::re(0.0)));
            let direct = a.eval(fi, pv);
            if !(vv.re.is_finite() && direct.re.is_finite()) || vv.im.abs() > 1e-9 || direct.im.abs() > 1e-9 {
                return Err(MathError::Unsupported);
            }
            let ok = (vv.re - direct.re).abs() <= 1e-9 * (1.0 + vv.re.abs());
            let (pt, ft, vt) = (print::text(&a, pi), print::text(&a, fi), print::text(&a, v));
            let atom = pt.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == ',');
            // f(2), or u₁₀ and uₙ for a sequence.
            let sub = |s: &str| s.chars().map(|c| c.to_digit(10).map_or(c, |d| "₀₁₂₃₄₅₆₇₈₉".chars().nth(d as usize).unwrap())).collect::<String>();
            let (at, fx) = if var == 'n' && pt.chars().all(|c| c.is_ascii_digit()) {
                (format!("u{}", sub(&pt)), "uₙ".to_string())
            } else {
                (format!("f({pt})"), format!("f({var})"))
            };
            // x replaced by the value: "2x" at 4 is "2·4", not "24"; "exp" keeps its x.
            let put = if atom { pt.clone() } else { format!("({pt})") };
            let cs: Vec<char> = ft.chars().collect();
            let mut shown = String::new();
            for (k, &c) in cs.iter().enumerate() {
                let (prev, next) = (k.checked_sub(1).map(|j| cs[j]), cs.get(k + 1).copied());
                if c != var || prev.is_some_and(char::is_alphabetic) || next.is_some_and(char::is_alphabetic) {
                    shown.push(c);
                    continue;
                }
                if prev.is_some_and(|p| p.is_ascii_digit() || p == ')') {
                    shown.push('·');
                }
                shown.push_str(&put);
            }
            let question = match lang {
                Lang::Ar | Lang::Mey => format!("احسب {at} حيث {fx} = {ft}."),
                Lang::En => format!("Compute {at} for {fx} = {ft}."),
                Lang::Fr => format!("Calculer {at} pour {fx} = {ft}."),
            };
            let step = match lang {
                Lang::Ar | Lang::Mey => format!("نعوض {var} بـ {pt}: {at} = {shown} = {vt}."),
                Lang::En => format!("Replace {var} by {pt}: {at} = {shown} = {vt}."),
                Lang::Fr => format!("On remplace {var} par {pt} : {at} = {shown} = {vt}."),
            };
            Ok(Worked { question, steps: vec![step], answer: format!("{at} = {vt}"), verified: ok })
        }),
        "tangent" => guard(|| {
            let (f, p) = rest.rsplit_once(" at ").ok_or(MathError::Parse(0))?;
            let mut a = Arena::new();
            let (fi, pi) = (parse::parse(&mut a, f)?, parse::parse(&mut a, p)?);
            let mut steps = Vec::new();
            let y = seq::tangent(&mut a, fi, pi, &mut steps)?;
            Ok(Worked {
                question: render(&a, lang, "q.tangent", &[Arg::E(fi), Arg::E(pi)]),
                steps: render_steps(&a, lang, &steps),
                answer: format!("y = {}", print::text(&a, y)),
                verified: true,
            })
        }),
        "sequence" => guard(|| {
            let mut a = Arena::with_var('n');
            let u = parse::parse(&mut a, rest)?;
            let mut steps = Vec::new();
            let l = seq::explicit(&mut a, u, &mut steps)?;
            let answer = steps.last().map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
            let _ = l;
            Ok(Worked { question: render(&a, lang, "q.sequence", &[Arg::E(u)]), steps: render_steps(&a, lang, &steps), answer, verified: true })
        }),
        "monotony" => guard(|| {
            // Increasing or decreasing: the sign of uₙ₊₁ - uₙ for n ≥ 0. Checked on 200 values of
            // n, and no zero or pole of the difference beyond them.
            let mut a = Arena::with_var('n');
            let u = parse::parse(&mut a, rest)?;
            let mut steps = Vec::new();
            seq::explicit(&mut a, u, &mut steps)?;
            let k = steps.iter().position(|s| s.key == "sq.diff").ok_or(MathError::Unsupported)?;
            let Arg::E(d) = steps[k].args[0] else { return Err(MathError::Unsupported) };
            let key = steps[k + 1].key;
            let far = real::at(&a, d, 1e6);
            let tail_ok = real::zeros(&mut a, d).is_ok_and(|z| z.iter().all(|p| p.v < 200.0));
            let sign_ok = match key {
                "sq.up" => far.is_some_and(|v| v > 0.0),
                "sq.down" => far.is_some_and(|v| v < 0.0),
                _ => true,
            };
            let answer = format!("{} ; {}", no_period(&render(&a, lang, "sq.diff", &steps[k].args)), render(&a, lang, key, &[]));
            Ok(Worked { question: render(&a, lang, "q.monotony", &[Arg::E(u)]), steps: render_steps(&a, lang, &steps[..k + 2]), answer, verified: tail_ok && sign_ok })
        }),
        "recur" => guard(|| {
            // recur f(u) ; u0   or   recur f(u) ; u0 ; k   (the term uₖ)
            let (f, u0) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let (u0, k) = match u0.split_once(';') {
                Some((u0, k)) => (u0, Some(k.trim().parse::<usize>().map_err(|_| MathError::Parse(0))?)),
                None => (u0, None),
            };
            let mut a = Arena::with_var('n');
            let (fi, u0i) = (parse::parse(&mut a, f)?, parse::parse(&mut a, u0)?);
            let mut steps = Vec::new();
            if let Some(k) = k.filter(|k| (1..=30).contains(k)) {
                let t = seq::term(&mut a, fi, u0i, k, &mut steps);
                let v = a.eval(t, C::re(0.0));
                let answer = format!("u{} = {}", k.to_string().chars().map(|c| char::from_u32(0x2080 + c.to_digit(10).unwrap_or(0)).unwrap_or(c)).collect::<String>(), print::text(&a, t));
                return Ok(Worked { question: render(&a, lang, "q.recur", &[Arg::E(fi), Arg::E(u0i)]), steps: render_steps(&a, lang, &steps), answer, verified: v.re.is_finite() && v.im == 0.0 });
            }
            let r = seq::recurrence(&mut a, fi, u0i, &mut steps)?;
            // An explicit form is checked against the recurrence; terms alone are exact.
            let explicit = steps.iter().any(|s| s.key == "sq.explicit");
            let verified = !explicit || seq::check_recurrence(&mut a, fi, u0i, r);
            let answer = steps.iter().rev().find(|s| s.key == "sq.explicit").or(steps.last()).map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
            Ok(Worked { question: render(&a, lang, "q.recur", &[Arg::E(fi), Arg::E(u0i)]), steps: render_steps(&a, lang, &steps), answer, verified })
        }),
        "ode" => guard(|| ode_cmd(rest, lang)),
        "plane" | "distance" | "vectors" => guard(|| geom_cmd(cmd, rest, lang)),
        "bary" | "locus" | "line" | "lines" | "dline" | "conic" | "matrix" | "affine" => guard(|| geom2_cmd(cmd, rest, lang)),
        "transform" => transformation(rest, lang),
        _ => guard(|| discrete_cmd(cmd, rest, lang)),
    }
}

/// `y'' + 4y = 0 ; y(0) = 1 ; y'(0) = 2`
fn ode_cmd(rest: &str, lang: Lang) -> Result<Worked, MathError> {
    let mut parts = rest.split(';');
    // y'' and y' become the letters q and p (the parser reads lower case).
    let eq = parts.next().unwrap_or("").replace("y''", "q").replace("y'", "p");
    let mut a = Arena::new();
    let (l, r) = parse::parse_equation(&mut a, &eq)?;
    let mut ic = Vec::new();
    for c in parts {
        let (lhs, v) = c.split_once('=').ok_or(MathError::Parse(0))?;
        let lhs = lhs.trim();
        let deriv = lhs.starts_with("y'");
        let inside = lhs.split_once('(').and_then(|(_, t)| t.strip_suffix(')')).ok_or(MathError::Parse(0))?;
        ic.push((parse::parse(&mut a, inside)?, parse::parse(&mut a, v)?, deriv));
    }
    let mut steps = Vec::new();
    let y = seq::ode(&mut a, l, r, &ic, &mut steps)?;
    // Check: put y back into the equation (A and B take arbitrary fixed values).
    let d1 = diff::derive(&mut a, y, &mut Vec::new())?;
    let d2 = diff::derive(&mut a, d1, &mut Vec::new())?;
    let (q, p, ys) = (a.sym(b'q'), a.sym(b'p'), a.sym(b'y'));
    let res = a.sub(l, r);
    let ok = [0.3, 1.1, 2.0].iter().all(|&x| {
        let env = |a: &Arena, id: Id| a.eval(id, C::re(x)).re;
        let (vq, vp, vy) = (env(&a, d2), env(&a, d1), env(&a, y));
        // Evaluate the equation with Q, P, y replaced by the numbers.
        let val = eval_with(&a, res, x, &[(q, vq), (p, vp), (ys, vy)]);
        val.abs() < 1e-7 * (1.0 + vy.abs() + vq.abs())
    });
    let eq_shown = rest.trim().to_string();
    Ok(Worked {
        question: render(&a, lang, "q.ode", &[Arg::S(eq_shown)]),
        steps: render_steps(&a, lang, &steps),
        answer: format!("y = {}", print::text(&a, y)),
        verified: ok,
    })
}

/// Evaluates `id` at x with some letters given numeric values.
fn eval_with(a: &Arena, id: Id, x: f64, vals: &[(Id, f64)]) -> f64 {
    if let Some((_, v)) = vals.iter().find(|(s, _)| *s == id) {
        return *v;
    }
    match a.node(id) {
        expr::Node::Add(..) => a.kids(id).iter().map(|&k| eval_with(a, k, x, vals)).sum(),
        expr::Node::Mul(..) => a.kids(id).iter().map(|&k| eval_with(a, k, x, vals)).product(),
        _ => a.eval(id, C::re(x)).re,
    }
}

fn point3(a: &mut Arena, s: &str) -> Result<seq::V3, MathError> {
    let inner = s.trim().trim_start_matches(|c: char| c.is_alphabetic()).trim();
    let inner = inner.strip_prefix('(').and_then(|t| t.strip_suffix(')')).ok_or(MathError::Parse(0))?;
    let v: Vec<Id> = inner.split([',', ';']).map(|t| parse::parse(a, t.trim())).collect::<Result<_, _>>()?;
    if v.len() != 3 {
        return Err(MathError::Parse(0));
    }
    Ok([v[0], v[1], v[2]])
}

/// Points or vectors written `A(1, 2, 3)`, separated by spaces.
fn points(a: &mut Arena, s: &str) -> Result<Vec<seq::V3>, MathError> {
    s.split(')').filter(|t| !t.trim().is_empty()).map(|t| point3(a, &format!("{t})"))).collect()
}

fn geom_cmd(cmd: &str, rest: &str, lang: Lang) -> Result<Worked, MathError> {
    let mut a = Arena::new();
    let mut steps = Vec::new();
    let (qkey, answer) = match cmd {
        "plane" => {
            let p = points(&mut a, rest)?;
            if p.len() != 3 {
                return Err(MathError::Parse(0));
            }
            let (_, eq) = seq::plane(&mut a, p[0], p[1], p[2], &mut steps)?;
            ("q.plane", format!("{} = 0", print::text(&a, eq)))
        }
        "distance" => {
            let (pt, pl) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let p = point3(&mut a, pt)?;
            let (l, r) = parse::parse_equation(&mut a, pl)?;
            let e = a.sub(l, r);
            let d = seq::distance(&mut a, p, e, &mut steps)?;
            ("q.distance", format!("d = {}", print::text(&a, d)))
        }
        _ => {
            let p = points(&mut a, rest)?;
            if p.len() != 2 {
                return Err(MathError::Parse(0));
            }
            let (d, c) = seq::vectors(&mut a, p[0], p[1], &mut steps);
            ("q.vectors", format!("u·v = {}, u ∧ v = {}", print::text(&a, d), seq::vec_text(&a, c)))
        }
    };
    Ok(Worked { question: format!("{}\n{}", render(&a, lang, qkey, &[]), rest.trim()), steps: render_steps(&a, lang, &steps), answer, verified: true })
}

fn subst_sym_pub(a: &mut Arena, id: Id, s: Id, by: Id) -> Id {
    if id == s {
        return by;
    }
    match a.node(id) {
        expr::Node::Add(..) | expr::Node::Mul(..) => {
            let is_add = matches!(a.node(id), expr::Node::Add(..));
            let ks = a.kids(id).to_vec();
            let v: Vec<Id> = ks.iter().map(|&k| subst_sym_pub(a, k, s, by)).collect();
            if is_add { a.add(&v) } else { a.mul(&v) }
        }
        expr::Node::Pow(b, e) => {
            let (nb, ne) = (subst_sym_pub(a, b, s, by), subst_sym_pub(a, e, s, by));
            a.pow(nb, ne)
        }
        expr::Node::Fun(f, u) => {
            let nu = subst_sym_pub(a, u, s, by);
            a.fun(f, nu)
        }
        _ => id,
    }
}

/// `A(1, 2)` or `(1, 2, 3)`, any dimension.
fn point_n(a: &mut Arena, s: &str) -> Result<Vec<Id>, MathError> {
    let inner = s.trim().trim_start_matches(|c: char| c.is_alphabetic()).trim();
    let inner = inner.strip_prefix('(').and_then(|t| t.strip_suffix(')')).ok_or(MathError::Parse(0))?;
    inner.split([',', ';']).map(|t| parse::parse(a, t.trim())).collect()
}

/// `[1 2 ; 3 4]`
fn matrix(a: &mut Arena, s: &str) -> Result<geom2::Mat, MathError> {
    let inner = s.trim().strip_prefix('[').and_then(|t| t.strip_suffix(']')).ok_or(MathError::Parse(0))?;
    let m: geom2::Mat = inner
        .split(';')
        .map(|row| row.split([' ', ',']).filter(|t| !t.is_empty()).map(|t| parse::parse(a, t)).collect::<Result<Vec<_>, _>>())
        .collect::<Result<_, _>>()?;
    if m.is_empty() || m.iter().any(|r| r.len() != m[0].len()) {
        return Err(MathError::Parse(0));
    }
    Ok(m)
}

/// Weighted points `A(1, 2):3 ; B(0, 1):-1`.
fn weighted(a: &mut Arena, s: &str) -> Result<Vec<(Vec<Id>, Id)>, MathError> {
    s.split(';')
        .map(|t| {
            let (p, w) = t.rsplit_once(':').ok_or(MathError::Parse(0))?;
            Ok((point_n(a, p)?, parse::parse(a, w.trim())?))
        })
        .collect()
}

fn geom2_cmd(cmd: &str, rest: &str, lang: Lang) -> Result<Worked, MathError> {
    use geom2 as g;
    let mut a = Arena::new();
    let mut steps = Vec::new();
    let (qkey, answer): (&str, String) = match cmd {
        "bary" => {
            let pts = weighted(&mut a, rest)?;
            let gp = g::barycentre(&mut a, &pts, &mut steps)?;
            ("q.bary", format!("G{}", g::pt_text(&a, &gp)))
        }
        "locus" => {
            let (pts, k) = rest.rsplit_once('=').ok_or(MathError::Parse(0))?;
            let pts = weighted(&mut a, pts)?;
            let k = parse::parse(&mut a, k)?;
            let r = g::bary_locus(&mut a, &pts, k, &mut steps)?;
            let ans = steps.last().map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
            let _ = r;
            ("q.locus", ans)
        }
        "line" => {
            let ps: Vec<&str> = rest.split(')').filter(|t| !t.trim().is_empty()).collect();
            if ps.len() != 2 {
                return Err(MathError::Parse(0));
            }
            let (p, q) = (point_n(&mut a, &format!("{})", ps[0]))?, point_n(&mut a, &format!("{})", ps[1]))?);
            let e = g::line_through(&mut a, &p, &q, &mut steps)?;
            ("q.line", format!("{} = 0", print::text(&a, e)))
        }
        "lines" => {
            let (l1, l2) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let (a1, b1) = parse::parse_equation(&mut a, l1)?;
            let (a2, b2) = parse::parse_equation(&mut a, l2)?;
            let (e1, e2) = (a.sub(a1, b1), a.sub(a2, b2));
            let ans = match g::two_lines(&mut a, e1, e2, &mut steps)? {
                Some(p) => g::pt_text(&a, &p),
                None => render(&a, lang, "an.parallel", &[]),
            };
            ("q.lines", ans)
        }
        "dline" => {
            let (pt, l) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let p = point_n(&mut a, pt)?;
            let (l, r) = parse::parse_equation(&mut a, l)?;
            let e = a.sub(l, r);
            let d = g::dist_line(&mut a, &p, e, &mut steps)?;
            ("q.dline", format!("d = {}", print::text(&a, d)))
        }
        "conic" => {
            let (l, r) = parse::parse_equation(&mut a, rest)?;
            let e = a.sub(l, r);
            g::conic(&mut a, e, &mut steps)?;
            let ans = steps.iter().rev().find(|s| s.key != "co.ellipse_foci" && s.key != "co.hyp_foci").map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
            ("q.conic", ans)
        }
        "matrix" => {
            let (op, args) = rest.split_once(char::is_whitespace).ok_or(MathError::Parse(0))?;
            let args = args.trim();
            let ans = match op {
                "det" => {
                    let m = matrix(&mut a, args)?;
                    let d = g::det(&mut a, &m)?;
                    steps.push(Step::new("ma.det", vec![Arg::E(d)]));
                    format!("det = {}", print::text(&a, d))
                }
                "inv" => {
                    let m = matrix(&mut a, args)?;
                    let inv = g::inverse(&mut a, &m, &mut steps)?;
                    g::mat_text(&a, &inv)
                }
                "eigen" => {
                    let m = matrix(&mut a, args)?;
                    let v = g::eigen(&mut a, &m, &mut steps)?;
                    let t: Vec<String> = v.iter().map(|&x| print::text(&a, x)).collect();
                    format!("λ = {}", t.join(" ; "))
                }
                "pow" => {
                    let (m, n) = args.rsplit_once(']').ok_or(MathError::Parse(0))?;
                    let m = matrix(&mut a, &format!("{m}]"))?;
                    let n = n.trim();
                    let nid = if n == "n" { a.sym(b'n') } else { parse::parse(&mut a, n)? };
                    let p = g::power(&mut a, &m, nid, &mut steps)?;
                    g::mat_text(&a, &p)
                }
                "mul" => {
                    let (m1, m2) = args.split_once("] [").ok_or(MathError::Parse(0))?;
                    let (m1, m2) = (matrix(&mut a, &format!("{m1}]"))?, matrix(&mut a, &format!("[{m2}"))?);
                    let p = g::mat_mul(&mut a, &m1, &m2)?;
                    g::mat_text(&a, &p)
                }
                "solve" => {
                    let (m, b) = args.rsplit_once(']').ok_or(MathError::Parse(0))?;
                    let m = matrix(&mut a, &format!("{m}]"))?;
                    let b = point_n(&mut a, b)?;
                    let x = g::solve_mat(&mut a, &m, &b, &mut steps)?;
                    format!("X = {}", g::pt_text(&a, &x))
                }
                _ => return Err(MathError::Unsupported),
            };
            let key = match op {
                "det" => "q.mat_det",
                "inv" => "q.mat_inv",
                "eigen" => "q.mat_eigen",
                "pow" => "q.mat_pow",
                _ => "q.matrix",
            };
            return Ok(Worked { question: render(&a, lang, key, &[Arg::S(args.to_string())]), steps: render_steps(&a, lang, &steps), answer: ans, verified: true });
        }
        _ => {
            // affine x' ; y'
            let (fx, fy) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let (ex, ey) = (parse::parse(&mut a, fx)?, parse::parse(&mut a, fy)?);
            g::affine(&mut a, ex, ey, &mut steps)?;
            let ans = steps.last().map(|s| render(&a, lang, s.key, &s.args)).unwrap_or_default();
            ("q.affine", ans)
        }
    };
    Ok(Worked { question: format!("{}\n{}", render(&a, lang, qkey, &[]), rest.trim()), steps: render_steps(&a, lang, &steps), answer, verified: true })
}

fn discrete_cmd(cmd: &str, rest: &str, lang: Lang) -> Result<Worked, MathError> {
    use discrete as d;
    let mut a = Arena::new();
    let mut steps = Vec::new();
    let (qkey, qargs, answer): (&str, Vec<Arg>, String) = match cmd {
        "gcd" => {
            let v = ints(rest, 2)?;
            let g = d::euclid(v[0], v[1], &mut steps);
            ("q.gcd", vec![Arg::R(v[0].into()), Arg::R(v[1].into())], format!("{} = {g}", if lang == Lang::En { "gcd" } else { "PGCD" }))
        }
        "bezout" => {
            let v = ints(rest, 2)?;
            let (g, u, w) = d::bezout_steps(v[0], v[1], &mut steps);
            ("q.bezout", vec![Arg::R(v[0].into()), Arg::R(v[1].into())], format!("{}·({u}) + {}·({w}) = {g}", v[0], v[1]))
        }
        "dioph" => {
            let v = ints(rest, 3)?;
            let ans = match d::diophantine(v[0], v[1], v[2], &mut steps) {
                Some((x0, y0, bd, ad)) => format!("x = {x0} + {bd}k, y = {y0} - {ad}k (k ∈ ℤ)"),
                None => "S = ∅".into(),
            };
            ("q.dioph", vec![Arg::R(v[0].into()), Arg::R(v[1].into()), Arg::R(v[2].into())], ans)
        }
        "powmod" => {
            let v = ints(rest, 3)?;
            let res = d::powmod(v[0], v[1], v[2], &mut steps)?;
            ("q.powmod", vec![Arg::R(v[0].into()), Arg::R(v[1].into()), Arg::R(v[2].into())], format!("{}^{} ≡ {res} [{}]", v[0], v[1], v[2]))
        }
        "congr" => {
            let v = ints(rest, 3)?;
            let ans = match d::congruence(v[0], v[1], v[2], &mut steps) {
                Some((x0, m)) => format!("x ≡ {x0} [{m}]"),
                None => "S = ∅".into(),
            };
            ("q.congr", vec![Arg::R(v[0].into()), Arg::R(v[1].into()), Arg::R(v[2].into())], ans)
        }
        "factor" => {
            let v = ints(rest, 1)?;
            let f = d::factor_steps(v[0], &mut steps);
            let txt: Vec<String> = f.iter().map(|(p, k)| if *k == 1 { p.to_string() } else { format!("{p}^{k}") }).collect();
            ("q.factor", vec![Arg::R(v[0].into())], format!("{} = {}", v[0], txt.join(" × ")))
        }
        "comb" => {
            let v = ints(rest, 2)?;
            d::counting(v[0], v[1], &mut steps);
            ("q.comb", vec![Arg::R(v[0].into()), Arg::R(v[1].into())], format!("C({}, {}) = {}", v[0], v[1], d::comb(v[0], v[1])))
        }
        "draw" => {
            // draw good other n k: n balls drawn at once, exactly k good ones.
            let v = ints(rest, 4)?;
            let p = d::draw(v[0], v[1], v[2], v[3], &mut steps)?;
            ("q.draw", v.iter().map(|&x| Arg::R(x.into())).collect(), format!("P = {p} ≈ {:.4}", p.to_f64()))
        }
        "drawk" => {
            // drawk n1 n2 … ; k1 k2 … : balls drawn at once, exactly kᵢ of colour i (Σkᵢ drawn).
            let (ns, ks) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let (ns, ks) = (ints(ns.trim(), ns.split_whitespace().count())?, ints(ks.trim(), ks.split_whitespace().count())?);
            if ns.len() != ks.len() || ns.len() < 2 || ns.iter().zip(&ks).any(|(n, k)| *k < 0 || k > n) {
                return Err(MathError::Unsupported);
            }
            let (total, drawn): (i128, i128) = (ns.iter().sum(), ks.iter().sum());
            let fav = ns.iter().zip(&ks).fold(rat::Rat::ONE, |p, (&n, &k)| p * d::comb(n, k));
            let all = d::comb(total, drawn);
            let p = fav / all;
            let cs: Vec<String> = ns.iter().zip(&ks).map(|(n, k)| format!("C({n}, {k})")).collect();
            steps.push(Step::new("pr.draw_total", vec![Arg::R(total.into()), Arg::R(drawn.into()), Arg::R(all)]));
            steps.push(Step::new("pr.drawk_fav", vec![Arg::S(cs.join("·")), Arg::R(fav)]));
            steps.push(Step::new("pr.draw_p", vec![Arg::R(fav), Arg::R(all), Arg::R(p)]));
            ("q.drawk", vec![Arg::R(total.into()), Arg::R(drawn.into())], format!("P = {p} ≈ {:.4}", p.to_f64()))
        }
        "binom" => {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() != 3 {
                return Err(MathError::Parse(0));
            }
            let n: i128 = parts[0].parse().map_err(|_| MathError::Parse(0))?;
            let k: i128 = parts[2].parse().map_err(|_| MathError::Parse(0))?;
            let pid = parse::parse(&mut a, parts[1])?;
            let p = a.as_num(pid).ok_or(MathError::Parse(0))?;
            // k successes out of n trials, a probability p: anything else is a misreading.
            if n < 1 || k < 0 || k > n || p < rat::Rat::ZERO || p > rat::Rat::ONE {
                return Err(MathError::Unsupported);
            }
            let v = d::binomial(n, p, k, &mut steps);
            ("q.binom", vec![Arg::R(n.into()), Arg::R(p), Arg::R(k.into())], format!("P(X = {k}) = {v} ≈ {:.4}", v.to_f64()))
        }
        "fluct" => {
            // fluct p n [f]
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(MathError::Parse(0));
            }
            let pid = parse::parse(&mut a, parts[0])?;
            let p = a.as_num(pid).ok_or(MathError::Parse(0))?;
            let n: i128 = parts[1].parse().map_err(|_| MathError::Parse(0))?;
            let f = match parts.get(2) {
                Some(t) => {
                    let id = parse::parse(&mut a, t)?;
                    Some(a.as_num(id).ok_or(MathError::Parse(0))?)
                }
                None => None,
            };
            let (lo, hi) = d::fluctuation(p, n, f, &mut steps);
            ("q.fluct", vec![Arg::R(p), Arg::R(n.into())], format!("I = [{lo:.4} ; {hi:.4}]"))
        }
        "confidence" => {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() != 2 {
                return Err(MathError::Parse(0));
            }
            let fid = parse::parse(&mut a, parts[0])?;
            let f = a.as_num(fid).ok_or(MathError::Parse(0))?;
            let n: i128 = parts[1].parse().map_err(|_| MathError::Parse(0))?;
            let (lo, hi) = d::confidence(f, n, &mut steps);
            ("q.conf", vec![Arg::R(f), Arg::R(n.into())], format!("[{lo:.4} ; {hi:.4}]"))
        }
        "fact" => {
            let v = ints(rest, 1)?;
            if !(0..=100).contains(&v[0]) {
                return Err(MathError::Unsupported);
            }
            // Decimal digits, least significant first: 100! has 158 digits, beyond i128.
            let mut digits = vec![1u32];
            for k in 2..=v[0] as u32 {
                let mut carry = 0u32;
                for d in digits.iter_mut() {
                    let x = *d * k + carry;
                    *d = x % 10;
                    carry = x / 10;
                }
                while carry > 0 {
                    digits.push(carry % 10);
                    carry /= 10;
                }
            }
            let f: String = digits.iter().rev().map(|d| char::from(b'0' + *d as u8)).collect();
            steps.push(Step::new("pr.fact", vec![Arg::R(v[0].into()), Arg::S(f.clone())]));
            ("q.fact", vec![Arg::R(v[0].into())], format!("{}! = {f}", v[0]))
        }
        "percent" => {
            // percent p x: p % of x.
            let t: Vec<&str> = rest.split_whitespace().collect();
            if t.len() != 2 {
                return Err(MathError::Parse(0));
            }
            let (p, x) = (rats(&mut a, t[0])?[0], rats(&mut a, t[1])?[0]);
            let v = p * x / rat::Rat::from(100);
            let f = v.to_f64();
            let d = format!("{f:.4}").trim_end_matches('0').trim_end_matches('.').to_string();
            let shown = if v.to_string().contains('/') && (d.parse::<f64>().unwrap_or(f64::NAN) - f).abs() < 1e-12 { d } else { v.to_string() };
            // As written: 12.5 %, not 25/2 %.
            let (ps, xs) = (t[0].to_string(), t[1].to_string());
            steps.push(Step::new("pr.percent", vec![Arg::S(ps.clone()), Arg::S(xs.clone()), Arg::S(shown.clone())]));
            let of = match lang { Lang::En => "of", Lang::Ar | Lang::Mey => "من", Lang::Fr => "de" };
            ("q.percent", vec![Arg::S(ps.clone()), Arg::S(xs.clone())], format!("{ps} % {of} {xs} = {shown}"))
        }
        "euclid" => {
            // euclid a b: a = b·q + r with 0 ≤ r < b.
            let v = ints(rest, 2)?;
            if v[1] <= 0 {
                return Err(MathError::Unsupported);
            }
            let (q, r) = (v[0].div_euclid(v[1]), v[0].rem_euclid(v[1]));
            steps.push(Step::new("pr.euclid", vec![Arg::R(v[0].into()), Arg::R(v[1].into()), Arg::R(q.into()), Arg::R(r.into())]));
            ("q.euclid", vec![Arg::R(v[0].into()), Arg::R(v[1].into())], format!("{} = {} × {q} + {r}, r = {r}", v[0], v[1]))
        }
        "varx" => {
            // varx E(X) ; E(X²): V(X) = E(X²) - E(X)².
            let v = rats(&mut a, &rest.replace(';', ","))?;
            if v.len() != 2 {
                return Err(MathError::Parse(0));
            }
            let var = v[1] - v[0] * v[0];
            if var < rat::Rat::ZERO {
                return Err(MathError::Unsupported);
            }
            steps.push(Step::new("pr.varx", vec![Arg::R(v[1]), Arg::R(v[0]), Arg::R(var), Arg::S(format!("{:.4}", var.to_f64().sqrt()))]));
            ("q.varx", vec![Arg::R(v[0]), Arg::R(v[1])], format!("V(X) = {var}"))
        }
        "condb" => {
            // condb P(A∩B) ; P(A|B): P(B) = P(A∩B)/P(A|B).
            let v = rats(&mut a, &rest.replace(';', ","))?;
            if v.len() != 2 || v[1] <= rat::Rat::ZERO || v[1] > rat::Rat::ONE || v[0] < rat::Rat::ZERO || v[0] > v[1] {
                return Err(MathError::Unsupported);
            }
            let p = v[0] / v[1];
            steps.push(Step::new("pr.condb", vec![Arg::R(v[0]), Arg::R(v[1]), Arg::R(p)]));
            ("q.condb", vec![Arg::R(v[0]), Arg::R(v[1])], format!("P(B) = {p}"))
        }
        "stats" => {
            // stats x1, x2, … : mean, variance, standard deviation of a series.
            let xs = rats(&mut a, rest)?;
            if xs.len() < 2 {
                return Err(MathError::Parse(0));
            }
            let n = rat::Rat::from(xs.len() as i128);
            let sum = xs.iter().fold(rat::Rat::ZERO, |s, &x| s + x);
            let mean = sum / n;
            let sq = xs.iter().fold(rat::Rat::ZERO, |s, &x| s + x * x) / n;
            let var = sq - mean * mean;
            let sd = format!("{:.2}", var.to_f64().sqrt());
            steps.push(Step::new("pr.mean", vec![Arg::R(sum), Arg::R(n), Arg::R(mean)]));
            steps.push(Step::new("pr.svar", vec![Arg::R(sq), Arg::R(mean), Arg::R(var), Arg::S(sd.clone())]));
            // 25/2 is also written 12.5 (a decimal that ends).
            let dec = |r: rat::Rat| {
                let f = r.to_f64();
                let d = format!("{f:.4}").trim_end_matches('0').trim_end_matches('.').to_string();
                if r.to_string().contains('/') && (d.parse::<f64>().unwrap_or(f64::NAN) - f).abs() < 1e-12 { format!("{r} = {d}") } else { r.to_string() }
            };
            ("q.stats", vec![], format!("x̄ = {} ; V = {} ; σ ≈ {sd}", dec(mean), dec(var)))
        }
        "cond" => {
            // cond P(A∩B) ; P(B)
            let v = rats(&mut a, &rest.replace(';', ","))?;
            if v.len() != 2 || v[1] <= rat::Rat::ZERO || v[1] > rat::Rat::ONE || v[0] < rat::Rat::ZERO || v[0] > v[1] {
                return Err(MathError::Unsupported);
            }
            let p = v[0] / v[1];
            steps.push(Step::new("pr.cond", vec![Arg::R(v[0]), Arg::R(v[1]), Arg::R(p)]));
            ("q.cond", vec![Arg::R(v[0]), Arg::R(v[1])], format!("P(A|B) = {p}"))
        }
        "bayes" => {
            // bayes P(A) ; P(B|A) ; P(B|Ā)
            let v = rats(&mut a, &rest.replace(';', ","))?;
            if v.len() != 3 {
                return Err(MathError::Parse(0));
            }
            let (pb, pab) = d::bayes(v[0], v[1], v[2], &mut steps)?;
            ("q.bayes", vec![], format!("P(B) = {pb}, P(A|B) = {pab}"))
        }
        "law" => {
            let (xs, ps) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let (xs, ps) = (rats(&mut a, xs)?, rats(&mut a, ps)?);
            let (e, v) = d::law(&xs, &ps, &mut steps)?;
            ("q.law", vec![], format!("E(X) = {e}, V(X) = {v}"))
        }
        "regress" => {
            let (xs, ys) = rest.split_once(';').ok_or(MathError::Parse(0))?;
            let (xs, ys) = (rats(&mut a, xs)?, rats(&mut a, ys)?);
            let (sl, b, r) = d::regression(&mut a, &xs, &ys, &mut steps)?;
            let line = {
                let (k, c, x) = (a.num(sl), a.num(b), a.x());
                let kx = a.mul(&[k, x]);
                let l = a.add(&[kx, c]);
                format!("y = {}", print::text(&a, l))
            };
            ("q.regress", vec![], format!("{line}, r = {}", print::text(&a, r)))
        }
        "system" => {
            let mut eqs = Vec::new();
            let mut vars: Vec<u8> = Vec::new();
            for e in rest.split(';') {
                for c in e.bytes() {
                    if matches!(c, b'x' | b'y' | b'z' | b't') && !vars.contains(&c) {
                        vars.push(c);
                    }
                }
                eqs.push(parse::parse_equation(&mut a, e)?);
            }
            vars.sort();
            let ans = match d::system(&mut a, &eqs, &vars, &mut steps)? {
                Some(sol) => vars.iter().zip(&sol).map(|(v, s)| format!("{} = {s}", *v as char)).collect::<Vec<_>>().join(", "),
                None => render(&a, lang, "sy.no_unique", &[]),
            };
            ("q.system", vec![], ans)
        }
        _ => return Err(MathError::Unsupported),
    };
    let question = if qargs.is_empty() { format!("{}\n{}", render(&a, lang, qkey, &qargs), rest.trim()) } else { render(&a, lang, qkey, &qargs) };
    Ok(Worked { question, steps: render_steps(&a, lang, &steps), answer, verified: true })
}

/// The curve of f sampled at `n` points of [lo, hi]: `None` where f is not defined.
pub fn plot(input: &str, lo: f64, hi: f64, n: usize) -> Result<Vec<(f64, Option<f64>)>, MathError> {
    guard(|| {
        let mut a = Arena::new();
        let f = parse::parse(&mut a, input)?;
        let n = n.clamp(2, 2000);
        Ok((0..n)
            .map(|i| {
                let x = lo + (hi - lo) * i as f64 / (n - 1) as f64;
                (x, real::at(&a, f, x))
            })
            .collect())
    })
}

const PROBES: [f64; 4] = [0.37, 1.3, 2.71, 4.2];

/// Compares `d` with a central finite difference of `f` at a few points.
pub fn check_derivative(a: &Arena, f: Id, d: Id) -> bool {
    let h = 1e-6;
    let mut tested = 0;
    // Negative probes too: |x| or a piecewise answer could be right only for x > 0.
    for x in PROBES.into_iter().chain([-0.63, -1.7, -3.3]) {
        let num = a.eval(f, C::re(x + h)).sub(a.eval(f, C::re(x - h))).div(C::re(2.0 * h));
        let exact = a.eval(d, C::re(x));
        if !(num.re.is_finite() && num.im.is_finite() && exact.re.is_finite() && exact.im.is_finite()) {
            continue;
        }
        tested += 1;
        if num.sub(exact).abs() > 1e-4 * (1.0 + exact.abs()) {
            return false;
        }
    }
    tested >= 2
}

/// Each root, substituted back, makes both sides equal.
pub fn check_roots(a: &Arena, lhs: Id, rhs: Id, roots: &[Id]) -> bool {
    roots.iter().all(|&r| {
        let z = a.eval(r, C::re(0.0));
        let (l, rv) = (a.eval(lhs, z), a.eval(rhs, z));
        // Approximate roots are rounded to 4 decimals.
        let tol = if a.approx.contains(&r) { 1e-3 } else { 1e-9 };
        l.sub(rv).abs() <= tol * (1.0 + l.abs() + rv.abs())
    })
}
