//! The real line: zeros of any expression, domains of definition and sign tables.
//! Exact methods first (factors, polynomials, eˣ and ln substitutions, isolation),
//! a numeric scan only when none applies; approximate values print with `≈`.

use crate::expr::{Arena, C, Fun, Id, Node};
use crate::rat::{Rat, gcd};
use crate::solve::{Field, Roots};
use crate::steps::{Arg, Step};
use crate::MathError;

/// A point of the real line, exact (or marked approximate in the arena).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pt {
    pub id: Id,
    pub v: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    NegInf,
    PosInf,
    /// The point, and whether it belongs to the interval.
    At(Pt, bool),
}

impl End {
    pub fn value(&self) -> f64 {
        match self {
            End::NegInf => f64::NEG_INFINITY,
            End::PosInf => f64::INFINITY,
            End::At(p, _) => p.v,
        }
    }
}

/// A union of disjoint intervals, in increasing order.
pub type Set = Vec<(End, End)>;

fn val(a: &Arena, id: Id) -> f64 {
    let v = a.eval(id, C::re(0.0));
    if v.im.abs() > 1e-9 { f64::NAN } else { v.re }
}

/// Real value of g at x, if defined.
pub fn at(a: &Arena, g: Id, x: f64) -> Option<f64> {
    let v = a.eval(g, C::re(x));
    (v.re.is_finite() && v.im.abs() <= 1e-9 * (1.0 + v.re.abs())).then_some(v.re)
}

// ---- numeric roots ---------------------------------------------------------------------

/// Real roots of a polynomial (constant first), by Rolle: between two consecutive roots
/// of p' there is at most one root of p.
pub fn poly_real_roots_numeric(p: &[Rat]) -> Vec<f64> {
    let c: Vec<f64> = p.iter().map(|r| r.to_f64()).collect();
    poly_roots_f64(&c)
}

fn poly_roots_f64(c: &[f64]) -> Vec<f64> {
    let n = c.len() - 1;
    if n == 0 {
        return vec![];
    }
    if n == 1 {
        return vec![-c[0] / c[1]];
    }
    let ev = |x: f64| c.iter().rev().fold(0.0, |acc, &k| acc * x + k);
    let d: Vec<f64> = (1..=n).map(|i| c[i] * i as f64).collect();
    // Cauchy bound for the roots.
    let bound = 1.0 + c[..n].iter().map(|k| (k / c[n]).abs()).fold(0.0, f64::max);
    let mut cuts = vec![-bound];
    cuts.extend(poly_roots_f64(&d).into_iter().filter(|r| r.abs() < bound));
    cuts.push(bound);
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        let (flo, fhi) = (ev(lo), ev(hi));
        if flo == 0.0 {
            push_unique(&mut out, lo);
        } else if flo * fhi < 0.0 {
            push_unique(&mut out, bisect(&ev, lo, hi));
        }
    }
    if ev(bound) == 0.0 {
        push_unique(&mut out, bound);
    }
    out
}

fn push_unique(v: &mut Vec<f64>, x: f64) {
    if !v.iter().any(|y| (y - x).abs() < 1e-9 * (1.0 + x.abs())) {
        v.push(x);
    }
}

fn bisect(f: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let flo = f(lo);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let fm = f(mid);
        if fm == 0.0 {
            return mid;
        }
        if (fm < 0.0) == (flo < 0.0) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Zeros of g found by scanning [-1000, 1000] (denser near 0) and bisecting each sign
/// change where g stays defined; poles are discarded.
pub fn numeric_zeros(a: &Arena, g: Id) -> Vec<f64> {
    let f = |x: f64| at(a, g, x).unwrap_or(f64::NAN);
    let n = 8000;
    let xs: Vec<f64> = (0..=n).map(|i| (-7.6 + 15.2 * i as f64 / n as f64).sinh()).collect();
    let mut out = Vec::new();
    let mut prev: Option<(f64, f64)> = None;
    for &x in &xs {
        let y = f(x);
        if !y.is_finite() {
            prev = None;
            continue;
        }
        if y == 0.0 {
            push_unique(&mut out, x);
        } else if let Some((px, py)) = prev
            && py != 0.0
            && (py < 0.0) != (y < 0.0)
        {
            let r = bisect(&|t| f(t), px, x);
            // A sign change across a pole is not a zero.
            if f(r).is_finite() && f(r).abs() < 1e-6 * (1.0 + py.abs().min(y.abs())) {
                push_unique(&mut out, r);
            }
        }
        prev = Some((x, y));
    }
    out
}

// ---- exact zeros ---------------------------------------------------------------------------

/// Real zeros of g, exact when possible, sorted, each checked to be in g's domain.
pub fn zeros(a: &mut Arena, g: Id) -> Result<Vec<Pt>, MathError> {
    zeros_steps(a, g, &mut Vec::new())
}

/// `zeros`, explaining the method in `st`.
pub fn zeros_steps(a: &mut Arena, g: Id, st: &mut Vec<Step>) -> Result<Vec<Pt>, MathError> {
    let mut ids = Vec::new();
    zeros_into(a, g, &mut ids, 0, st)?;
    let mut pts: Vec<Pt> = Vec::new();
    for id in ids {
        let v = val(a, id);
        if !v.is_finite() {
            continue;
        }
        // Keep only true zeros where g is defined (drops roots of a cancelled denominator).
        // Approximations come from a checked bisection; they are only rounded.
        let ok = match at(a, g, v) {
            Some(y) => a.approx.contains(&id) || y.abs() < 1e-7 * (1.0 + scale(a, g, v)),
            None => false,
        };
        if ok && !pts.iter().any(|p| (p.v - v).abs() < 1e-9 * (1.0 + v.abs())) {
            pts.push(Pt { id, v });
        }
    }
    pts.sort_by(|x, y| x.v.total_cmp(&y.v));
    Ok(pts)
}

/// Size of g's terms near x, to judge "≈ 0" relatively.
fn scale(a: &Arena, g: Id, x: f64) -> f64 {
    match a.node(g) {
        Node::Add(..) => a.kids(g).iter().map(|&k| at(a, k, x).map_or(0.0, f64::abs)).fold(0.0, f64::max),
        _ => 0.0,
    }
}

fn zeros_into(a: &mut Arena, g: Id, out: &mut Vec<Id>, depth: u8, st: &mut Vec<Step>) -> Result<(), MathError> {
    if depth > 6 || !a.has_x(g) {
        return Ok(());
    }
    match a.node(g) {
        Node::X => out.push(a.int(0)),
        Node::Mul(..) => {
            let (n, d) = a.num_den(g);
            if a.has_x(d) {
                // A quotient: zero when the numerator is (the denominator is excluded by the domain).
                st.push(Step::new("s.quotient_zero", vec![Arg::E(g), Arg::E(n)]));
                return zeros_into(a, n, out, depth + 1, st);
            }
            let ks: Vec<Id> = a.kids(g).iter().copied().filter(|&k| a.has_x(k)).collect();
            if ks.len() > 1 {
                st.push(Step::new("s.product_zero", vec![Arg::E(g)]));
            }
            for k in ks {
                zeros_into(a, k, out, depth + 1, st)?;
            }
        }
        Node::Pow(b, e) => {
            if a.as_num(e).is_some_and(|q| !q.is_neg()) {
                zeros_into(a, b, out, depth + 1, st)?;
            }
        }
        Node::Fun(Fun::Exp, _) => st.push(Step::new("s.exp_pos", vec![Arg::E(g)])),
        Node::Fun(Fun::Ln, u) => {
            st.push(Step::new("s.ln_zero", vec![Arg::P(u)]));
            let one = a.int(1);
            let w = a.sub(u, one);
            zeros_into(a, w, out, depth + 1, st)?;
        }
        Node::Fun(Fun::Abs, u) => zeros_into(a, u, out, depth + 1, st)?,
        // sin(ax + b) = 0 ⇔ ax + b = kπ; cos(ax + b) = 0 ⇔ ax + b = π/2 + kπ (k in a window).
        Node::Fun(f @ (Fun::Sin | Fun::Cos | Fun::Tan), u) if a.to_poly(u).is_some_and(|p| p.len() == 2) => {
            let p = a.to_poly(u).unwrap();
            let off = if f == Fun::Cos { Rat::HALF } else { Rat::ZERO };
            st.push(Step::new(if f == Fun::Cos { "s.cos_zero" } else { "s.sin_zero" }, vec![Arg::P(u)]));
            for k in -16i128..=16 {
                let kk = a.num(Rat::int(k) + off);
                let pi = a.pi();
                let kpi = a.mul(&[kk, pi]);
                let b = a.num(-p[0]);
                let s_ = a.add(&[kpi, b]);
                let inv = a.num(p[1].recip());
                out.push(a.mul(&[inv, s_]));
            }
        }
        Node::Fun(..) => numeric_into(a, g, out, st)?,
        Node::Add(..) => sum_zeros(a, g, out, depth, st)?,
        Node::Num(_) | Node::Sym(_) | Node::Pi | Node::I => {}
    }
    Ok(())
}

fn sum_zeros(a: &mut Arena, g: Id, out: &mut Vec<Id>, depth: u8, st: &mut Vec<Step>) -> Result<(), MathError> {
    // Polynomial.
    if let Some(p) = a.to_poly(g) {
        let pe = a.from_poly(&p);
        let zero = a.int(0);
        match crate::solve::solve(a, pe, zero, Field::R, st)? {
            Roots::All => return Err(MathError::Unsupported),
            Roots::Some(rs) => out.extend(rs),
        }
        return Ok(());
    }
    // One fraction: zeros of the numerator.
    let t = a.together(g);
    let (n, d) = a.num_den(t);
    if a.as_num(d) != Some(Rat::ONE) && a.has_x(d) {
        let n = crate::diff::simplest(a, n);
        st.push(Step::new("s.fraction", vec![Arg::E(t), Arg::P(n)]));
        return zeros_into(a, n, out, depth + 1, st);
    }
    // A polynomial in e^(kx) or in ln x.
    if let Some(r) = exp_substitution(a, g, st)? {
        out.extend(r);
        return Ok(());
    }
    if let Some(r) = ln_substitution(a, g, st)? {
        out.extend(r);
        return Ok(());
    }
    // A factorable form: (x - 1)e^x + (x - 1) = (x - 1)(e^x + 1).
    let c = a.collect(g);
    if c != g && matches!(a.node(c), Node::Mul(..)) {
        return zeros_into(a, c, out, depth + 1, st);
    }
    // One term with x: isolate it.
    if isolate(a, g, out, depth, st)? {
        return Ok(());
    }
    numeric_into(a, g, out, st)
}

fn numeric_into(a: &mut Arena, g: Id, out: &mut Vec<Id>, st: &mut Vec<Step>) -> Result<(), MathError> {
    // With a parameter (y, z, a…) the scan would use made-up values for it: the solver says
    // it cannot solve rather than give numbers.
    if a.has_sym(g) {
        return Err(MathError::Unsupported);
    }
    let ids: Vec<Id> = numeric_zeros(a, g).into_iter().map(|v| a.approx(v)).collect();
    st.push(Step::new("s.numeric_scan", vec![Arg::E(g), Arg::List(ids.clone())]));
    out.extend(ids);
    Ok(())
}

/// Real roots of a polynomial, exact when the bac methods apply.
pub fn poly_roots(a: &mut Arena, p: &[Rat]) -> Result<Vec<Id>, MathError> {
    let pe = a.from_poly(p);
    let zero = a.int(0);
    match crate::solve::solve(a, pe, zero, Field::R, &mut Vec::new())? {
        Roots::All => Err(MathError::Unsupported),
        Roots::Some(rs) => Ok(rs),
    }
}

/// The polynomial p written in the letter `v` (for substitutions: X = eˣ).
fn poly_in(a: &mut Arena, p: &[Rat], v: u8) -> Id {
    let x = a.x();
    let e = a.from_poly(p);
    let _ = x;
    let s = a.sym(v);
    a.subst(e, s)
}

/// `c·e^(kx)` → (c, k) when c is a number and k rational.
fn exp_term(a: &mut Arena, t: Id) -> Option<(Rat, Rat)> {
    if !a.has_x(t) {
        return Some((a.as_num(t)?, Rat::ZERO));
    }
    let (c, rest) = a.split_coeff(t);
    match a.node(rest) {
        Node::Fun(Fun::Exp, u) => {
            let p = a.to_poly(u)?;
            (p.len() == 2 && p[0].is_zero()).then(|| (c, p[1]))
        }
        _ => None,
    }
}

/// Σ cᵢ·e^(kᵢx) = 0 with T = e^(k₀x) (k₀ the gcd of the kᵢ): a polynomial in T > 0.
fn exp_substitution(a: &mut Arena, g: Id, st: &mut Vec<Step>) -> Result<Option<Vec<Id>>, MathError> {
    let ks = a.kids(g).to_vec();
    let mut terms = Vec::new();
    for t in ks {
        match exp_term(a, t) {
            Some(ck) => terms.push(ck),
            None => return Ok(None),
        }
    }
    let nonzero: Vec<Rat> = terms.iter().map(|t| t.1).filter(|k| !k.is_zero()).collect();
    if nonzero.is_empty() {
        return Ok(None);
    }
    // gcd of rationals: gcd(numerators) / lcm(denominators), sign of the first.
    let gn = nonzero.iter().fold(0i128, |g, k| gcd(g, k.num()));
    let ld = nonzero.iter().fold(1i128, |l, k| l / gcd(l, k.den()) * k.den());
    let mut k0 = Rat::new(gn, ld);
    if nonzero.iter().all(|k| k.is_neg()) {
        k0 = -k0;
    }
    let shift = terms.iter().map(|t| (t.1 / k0).num()).min().unwrap_or(0).min(0);
    let deg = terms.iter().map(|t| (t.1 / k0).num() - shift).max().unwrap_or(0);
    if deg > 8 {
        return Ok(None);
    }
    let mut p = vec![Rat::ZERO; deg as usize + 1];
    for (c, k) in &terms {
        let i = ((*k / k0).num() - shift) as usize;
        p[i] = p[i] + *c;
    }
    let p = crate::expr::trim(p);
    // Show the substitution with T as the unknown.
    let k0x = { let kn = a.num(k0); let x = a.x(); a.mul(&[kn, x]) };
    let big_t = a.fun(Fun::Exp, k0x);
    let pt = poly_in(a, &p, b'X');
    st.push(Step::new("s.sub_exp", vec![Arg::E(big_t), Arg::E(pt)]));
    let ts = poly_roots(a, &p)?;
    let mut xs = Vec::new();
    let tl = ts.clone();
    st.push(Step::new("s.sub_back_exp", vec![Arg::List(tl), Arg::E(big_t)]));
    for t in ts {
        if val(a, t) > 0.0 {
            // e^(k₀x) = t ⇔ x = ln(t)/k₀
            let l = a.fun(Fun::Ln, t);
            let inv = a.num(k0.recip());
            xs.push(a.mul(&[inv, l]));
        }
    }
    Ok(Some(xs))
}

/// Σ cᵢ·(ln x)^i = 0 with T = ln x: a polynomial in T, then x = e^T.
fn ln_substitution(a: &mut Arena, g: Id, st: &mut Vec<Step>) -> Result<Option<Vec<Id>>, MathError> {
    let x = a.x();
    let lnx = a.fun(Fun::Ln, x);
    let ks = a.kids(g).to_vec();
    let mut p = vec![Rat::ZERO; 5];
    let mut any = false;
    for t in ks {
        let (c, rest) = a.split_coeff(t);
        let i = if !a.has_x(t) {
            match a.as_num(t) {
                Some(_) => 0,
                None => return Ok(None),
            }
        } else if rest == lnx {
            1
        } else {
            match a.node(rest) {
                Node::Pow(b, e) if b == lnx => match a.as_num(e) {
                    Some(q) if q.is_int() && (1..=4).contains(&q.num()) => q.num() as usize,
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            }
        };
        any |= i > 0;
        p[i] = p[i] + if i == 0 { a.as_num(t).unwrap() } else { c };
    }
    if !any {
        return Ok(None);
    }
    let p = crate::expr::trim(p);
    let pt = poly_in(a, &p, b'X');
    st.push(Step::new("s.sub_ln", vec![Arg::E(pt)]));
    let ts = poly_roots(a, &p)?;
    let tl = ts.clone();
    st.push(Step::new("s.sub_back_ln", vec![Arg::List(tl)]));
    Ok(Some(ts.into_iter().map(|t| a.fun(Fun::Exp, t)).collect()))
}

/// `k·h(u) + K = 0` with h invertible: ln, exp, √, powers, |·|.
fn isolate(a: &mut Arena, g: Id, out: &mut Vec<Id>, depth: u8, st: &mut Vec<Step>) -> Result<bool, MathError> {
    let ks = a.kids(g).to_vec();
    let with_x: Vec<Id> = ks.iter().copied().filter(|&k| a.has_x(k)).collect();
    if with_x.len() != 1 {
        return Ok(false);
    }
    let consts: Vec<Id> = ks.iter().copied().filter(|&k| !a.has_x(k)).collect();
    let kk = a.add(&consts);
    let (c, h) = a.split_coeff(with_x[0]);
    let cn = a.num(c);
    let mk = a.neg(kk);
    let rhs = a.div(mk, cn);
    let r = val(a, rhs);
    let sub = |a: &mut Arena, u: Id, v: Id, out: &mut Vec<Id>, st: &mut Vec<Step>| -> Result<(), MathError> {
        st.push(Step::new("s.iso", vec![Arg::P(u), Arg::E(v)]));
        let w = a.sub(u, v);
        zeros_into(a, w, out, depth + 1, st)
    };
    match a.node(h) {
        Node::Fun(Fun::Ln, u) => {
            let v = a.fun(Fun::Exp, rhs);
            sub(a, u, v, out, st)?;
        }
        Node::Fun(Fun::Exp, u) => {
            if r > 0.0 {
                let v = a.fun(Fun::Ln, rhs);
                sub(a, u, v, out, st)?;
            }
        }
        Node::Fun(Fun::Abs, u) => {
            if r >= 0.0 {
                sub(a, u, rhs, out, st)?;
                let nr = a.neg(rhs);
                sub(a, u, nr, out, st)?;
            }
        }
        Node::Pow(u, e) => match a.as_num(e) {
            Some(q) if q.den() == 2 && !q.is_neg() => {
                if r >= 0.0 {
                    let inv = a.num(q.recip());
                    let v = a.pow(rhs, inv);
                    sub(a, u, v, out, st)?;
                }
            }
            Some(q) if q.is_int() && q.num() % 2 == 1 => {
                let inv = a.num(q.recip());
                let v = if r < 0.0 {
                    let pos = a.neg(rhs);
                    let p = a.pow(pos, inv);
                    a.neg(p)
                } else {
                    a.pow(rhs, inv)
                };
                sub(a, u, v, out, st)?;
            }
            Some(q) if q.is_int() && q.num() % 2 == 0 && q.num() > 0 => {
                if r >= 0.0 {
                    let inv = a.num(q.recip());
                    let v = a.pow(rhs, inv);
                    sub(a, u, v, out, st)?;
                    let nv = a.neg(v);
                    sub(a, u, nv, out, st)?;
                }
            }
            _ => return Ok(false),
        },
        _ => return Ok(false),
    }
    Ok(true)
}

// ---- domains and signs -------------------------------------------------------------------

/// The expressions whose zeros cut the domain: denominators, ln and √ arguments.
fn critical_exprs(a: &Arena, f: Id, out: &mut Vec<Id>) {
    match a.node(f) {
        Node::Pow(b, e) => {
            if a.as_num(e).is_none_or(|q| q.is_neg() || !q.is_int()) {
                out.push(b);
            }
            critical_exprs(a, b, out);
            critical_exprs(a, e, out);
        }
        Node::Fun(Fun::Ln, u) => {
            out.push(u);
            critical_exprs(a, u, out);
        }
        Node::Fun(Fun::Tan, u) => {
            critical_exprs(a, u, out);
        }
        Node::Fun(_, u) => critical_exprs(a, u, out),
        Node::Add(..) | Node::Mul(..) => {
            for &k in a.kids(f) {
                critical_exprs(a, k, out);
            }
        }
        _ => {}
    }
}

/// Points where something changes: zeros of the critical expressions, sorted.
fn cut_points(a: &mut Arena, f: Id) -> Result<Vec<Pt>, MathError> {
    let mut exprs = Vec::new();
    critical_exprs(a, f, &mut exprs);
    let mut pts: Vec<Pt> = Vec::new();
    for e in exprs {
        if !a.has_x(e) {
            continue;
        }
        // The zeros of e, even where f itself is not defined.
        let mut ids = Vec::new();
        zeros_into(a, e, &mut ids, 0, &mut Vec::new())?;
        for id in ids {
            let v = val(a, id);
            if v.is_finite() && at(a, e, v).is_some_and(|y| y.abs() < 1e-7) && !pts.iter().any(|p| (p.v - v).abs() < 1e-9 * (1.0 + v.abs())) {
                pts.push(Pt { id, v });
            }
        }
    }
    pts.sort_by(|x, y| x.v.total_cmp(&y.v));
    Ok(pts)
}

/// A point strictly inside (lo, hi).
pub fn inside(lo: f64, hi: f64) -> f64 {
    match (lo.is_finite(), hi.is_finite()) {
        (true, true) => 0.5 * (lo + hi),
        (true, false) => lo + 1.0 + lo.abs() * 0.5,
        (false, true) => hi - 1.0 - hi.abs() * 0.5,
        (false, false) => 0.37,
    }
}

/// Where f is defined, as a union of intervals.
/// The points common to two sets of intervals.
pub fn intersect(x: &Set, y: &Set) -> Set {
    let lo = |e: &End| match e { End::NegInf => f64::NEG_INFINITY, End::PosInf => f64::INFINITY, End::At(p, _) => p.v };
    let mut out = Vec::new();
    for (a0, a1) in x {
        for (b0, b1) in y {
            // The larger start and the smaller end; at a tie, open wins.
            let s = match lo(a0).partial_cmp(&lo(b0)) {
                Some(std::cmp::Ordering::Greater) => a0.clone(),
                Some(std::cmp::Ordering::Less) => b0.clone(),
                _ => if matches!(a0, End::At(_, false)) { a0.clone() } else { b0.clone() },
            };
            let e = match lo(a1).partial_cmp(&lo(b1)) {
                Some(std::cmp::Ordering::Less) => a1.clone(),
                Some(std::cmp::Ordering::Greater) => b1.clone(),
                _ => if matches!(a1, End::At(_, false)) { a1.clone() } else { b1.clone() },
            };
            let (vs, ve) = (lo(&s), lo(&e));
            if vs < ve || (vs == ve && matches!((&s, &e), (End::At(_, true), End::At(_, true)))) {
                out.push((s, e));
            }
        }
    }
    out
}

pub fn domain(a: &mut Arena, f: Id) -> Result<Set, MathError> {
    let cuts = cut_points(a, f)?;
    let defined = |a: &Arena, x: f64| at(a, f, x).is_some();
    // Elements in order: piece 0, point 0, piece 1, …, piece n.
    let mut set: Set = Vec::new();
    let mut open: Option<End> = None;
    let bounds: Vec<f64> = std::iter::once(f64::NEG_INFINITY).chain(cuts.iter().map(|p| p.v)).chain(std::iter::once(f64::INFINITY)).collect();
    for i in 0..bounds.len() - 1 {
        let piece_ok = defined(a, inside(bounds[i], bounds[i + 1]));
        let lo_end = if i == 0 { End::NegInf } else { End::At(cuts[i - 1], false) };
        if piece_ok {
            if open.is_none() {
                open = Some(lo_end);
            }
        } else if let Some(o) = open.take() {
            set.push((o, lo_end));
        }
        // The point after this piece.
        if i < cuts.len() {
            let p = cuts[i];
            let point_ok = defined(a, p.v) && !a.approx.contains(&p.id);
            match (open, point_ok) {
                (Some(o), false) => {
                    set.push((o, End::At(p, false)));
                    open = None;
                }
                (None, true) => open = Some(End::At(p, true)),
                _ => {}
            }
            if !piece_ok && point_ok && i + 1 < bounds.len() - 1 && !defined(a, inside(bounds[i + 1], bounds[i + 2])) {
                // An isolated point: close it right away.
                set.push((End::At(p, true), End::At(p, true)));
                open = None;
            }
        }
    }
    if let Some(o) = open {
        set.push((o, End::PosInf));
    }
    Ok(set)
}

/// One column of a sign table.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cell {
    /// A point: `0`, `‖` (not defined) or nothing special.
    Point(Pt, PointKind),
    /// Between two points: the sign, or not defined.
    Piece(f64, f64, Sign),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointKind {
    Zero,
    Undefined,
    Plain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    Plus,
    Minus,
    Undefined,
}

/// The sign of g on the real line (restricted to `within` if given).
pub fn sign_table(a: &mut Arena, g: Id, within: Option<&Set>) -> Result<Vec<Cell>, MathError> {
    let mut pts = cut_points(a, g)?;
    for z in zeros(a, g)? {
        if !pts.iter().any(|p| (p.v - z.v).abs() < 1e-9 * (1.0 + z.v.abs())) {
            pts.push(z);
        }
    }
    if let Some(set) = within {
        for (lo, hi) in set {
            for e in [lo, hi] {
                if let End::At(p, _) = e
                    && !pts.iter().any(|q| (q.v - p.v).abs() < 1e-12)
                {
                    pts.push(*p);
                }
            }
        }
    }
    pts.sort_by(|x, y| x.v.total_cmp(&y.v));
    let in_set = |x: f64, closed_ok: bool| -> bool {
        within.is_none_or(|set| {
            set.iter().any(|(lo, hi)| {
                let lo_ok = match lo {
                    End::NegInf => true,
                    End::At(p, c) => x > p.v || (closed_ok && *c && x == p.v),
                    End::PosInf => false,
                };
                let hi_ok = match hi {
                    End::PosInf => true,
                    End::At(p, c) => x < p.v || (closed_ok && *c && x == p.v),
                    End::NegInf => false,
                };
                lo_ok && hi_ok
            })
        })
    };
    let bounds: Vec<f64> = std::iter::once(f64::NEG_INFINITY).chain(pts.iter().map(|p| p.v)).chain(std::iter::once(f64::INFINITY)).collect();
    let mut cells = Vec::new();
    for i in 0..bounds.len() - 1 {
        let m = inside(bounds[i], bounds[i + 1]);
        let s = match (in_set(m, false), at(a, g, m)) {
            (true, Some(y)) if y > 0.0 => Sign::Plus,
            (true, Some(y)) if y < 0.0 => Sign::Minus,
            _ => Sign::Undefined,
        };
        cells.push(Cell::Piece(bounds[i], bounds[i + 1], s));
        if i < pts.len() {
            let p = pts[i];
            let kind = match (in_set(p.v, true), at(a, g, p.v)) {
                (true, Some(y)) if y.abs() < 1e-9 * (1.0 + scale(a, g, p.v)) => PointKind::Zero,
                (true, Some(_)) => PointKind::Plain,
                _ => PointKind::Undefined,
            };
            cells.push(Cell::Point(p, kind));
        }
    }
    // Trim undefined pieces at both ends (outside a restricted domain).
    while matches!(cells.first(), Some(Cell::Piece(_, _, Sign::Undefined))) && cells.len() > 1 {
        cells.remove(0);
        if matches!(cells.first(), Some(Cell::Point(_, PointKind::Undefined))) && within.is_some() {
            // keep the boundary point of the domain
        }
    }
    while matches!(cells.last(), Some(Cell::Piece(_, _, Sign::Undefined))) && cells.len() > 1 {
        cells.pop();
    }
    Ok(cells)
}

/// Where g has the wanted sign (and where g = 0 if `with_zero`), from its sign table.
pub fn solution_set(a: &Arena, g: Id, cells: &[Cell], want: Sign, with_zero: bool) -> Set {
    let mut set: Set = Vec::new();
    let mut open: Option<End> = None;
    let mut last_pt: Option<Pt> = None;
    for c in cells {
        match *c {
            Cell::Piece(lo, _, s) => {
                let start = match last_pt {
                    Some(p) => End::At(p, false),
                    None if lo.is_infinite() => End::NegInf,
                    None => End::NegInf,
                };
                if s == want {
                    if open.is_none() {
                        open = Some(start);
                    }
                } else if let Some(o) = open.take() {
                    set.push((o, start));
                }
            }
            Cell::Point(p, kind) => {
                let ok = match kind {
                    PointKind::Zero => with_zero,
                    PointKind::Plain => at(a, g, p.v).is_some_and(|y| if want == Sign::Plus { y > 0.0 } else { y < 0.0 }),
                    PointKind::Undefined => false,
                };
                match (open.take(), ok) {
                    (Some(o), true) => open = Some(o),
                    (Some(o), false) => set.push((o, End::At(p, false))),
                    (None, true) => open = Some(End::At(p, true)),
                    (None, false) => {}
                }
                // An included point between two excluded pieces: [p ; p].
                last_pt = Some(p);
            }
        }
    }
    if let Some(o) = open {
        let end = match cells.last() {
            Some(Cell::Piece(_, hi, _)) if hi.is_infinite() => End::PosInf,
            Some(Cell::Point(p, _)) => End::At(*p, true),
            _ => End::PosInf,
        };
        set.push((o, end));
    }
    // Close the right end of an interval that stops on an included point.
    for iv in &mut set {
        if let End::At(p, false) = iv.1
            && cells.iter().any(|c| matches!(c, Cell::Point(q, PointKind::Zero) if q.id == p.id))
            && with_zero
        {
            iv.1 = End::At(p, true);
        }
    }
    set
}

/// Two rows: x and the sign of g.
pub fn sign_text(a: &Arena, cells: &[Cell], label: &str) -> String {
    let mut cols: Vec<[String; 2]> = Vec::new();
    if matches!(cells.first(), Some(Cell::Piece(lo, _, _)) if lo.is_infinite()) {
        cols.push(["-∞".into(), String::new()]);
    }
    for c in cells {
        cols.push(match c {
            Cell::Piece(_, _, Sign::Plus) => [String::new(), "+".into()],
            Cell::Piece(_, _, Sign::Minus) => [String::new(), "-".into()],
            Cell::Piece(_, _, Sign::Undefined) => [String::new(), String::new()],
            Cell::Point(p, k) => [
                crate::print::text(a, p.id),
                match k {
                    PointKind::Zero => "0".into(),
                    PointKind::Undefined => "‖".into(),
                    PointKind::Plain => String::new(),
                },
            ],
        });
    }
    if matches!(cells.last(), Some(Cell::Piece(_, hi, _)) if hi.is_infinite()) {
        cols.push(["+∞".into(), String::new()]);
    }
    let w0 = label.chars().count().max(1);
    let mut rows = [format!("{:<w0$} │", "x"), format!("{label:<w0$} │")];
    for col in &cols {
        let w = col.iter().map(|s| s.chars().count()).max().unwrap_or(0) + 2;
        for r in 0..2 {
            let pad = w - col[r].chars().count();
            rows[r].push_str(&" ".repeat(pad / 2));
            rows[r].push_str(&col[r]);
            rows[r].push_str(&" ".repeat(pad - pad / 2));
        }
    }
    rows.iter().map(|r| r.trim_end().to_string()).collect::<Vec<_>>().join("\n")
}
