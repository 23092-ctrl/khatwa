//! Sequences, differential equations, space geometry and tangent lines.

use crate::diff;
use crate::discrete;
use crate::expr::{Arena, C, Fun, Id, Node};
use crate::limit::{self, Point};
use crate::rat::Rat;
use crate::real;
use crate::steps::{Arg, Step};
use crate::MathError;

fn tidy(a: &mut Arena, id: Id) -> Id {
    let s = diff::simplest(a, id);
    a.rationalize(s)
}

// ---- sequences --------------------------------------------------------------------------

/// uₙ = f(n): first terms, monotony from uₙ₊₁ - uₙ, limit.
pub fn explicit(a: &mut Arena, u: Id, steps: &mut Vec<Step>) -> Result<Option<Id>, MathError> {
    // From the first n where uₙ is defined (1/n starts at n = 1).
    let n0 = (0..4).find(|&k| real::at(a, u, k as f64).is_some_and(f64::is_finite)).ok_or(MathError::Domain)?;
    let terms: Vec<Id> = (n0..n0 + 5).map(|k| {
        let kn = a.int(k);
        let v = a.subst(u, kn);
        tidy(a, v)
    }).collect();
    steps.push(Step::new("sq.terms", vec![Arg::List(terms)]));
    let n = a.x();
    let one = a.int(1);
    let n1 = a.add(&[n, one]);
    let next = a.subst(u, n1);
    let d = a.sub(next, u);
    let d = a.together(d);
    let d = tidy(a, d);
    // Sign for n ≥ 0 (numerically on many n, then confirmed by the limit's sign).
    let signs: Vec<f64> = (n0..200).filter_map(|k| real::at(a, d, k as f64)).collect();
    let key = if signs.iter().all(|&s| s > 0.0) {
        "sq.up"
    } else if signs.iter().all(|&s| s < 0.0) {
        "sq.down"
    } else if signs.iter().all(|&s| s == 0.0) {
        "sq.const"
    } else {
        "sq.not_mono"
    };
    steps.push(Step::new("sq.diff", vec![Arg::E(d)]));
    steps.push(Step::new(key, vec![]));
    let mut ls = Vec::new();
    let l = limit::limit(a, u, Point::PosInf, &mut ls)?;
    let la = limit::limit_arg(l);
    steps.push(Step::new("sq.limit", vec![la]));
    Ok(match l {
        limit::Limit::Finite(v) => Some(v),
        _ => None,
    })
}

/// uₙ₊₁ = f(uₙ) with u₀ given. Linear f: arithmetic, geometric or arithmetico-geometric
/// with the explicit form; otherwise first terms and fixed points.
pub fn recurrence(a: &mut Arena, f: Id, u0: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let u = a.sym(b'u');
    let x = a.x();
    let fx = sym_to_x(a, f, u, x);
    let n = a.sym(b'n');
    if let Some(p) = a.to_poly(fx).filter(|p| p.len() <= 2) {
        let (ca, cb) = (p.get(1).copied().unwrap_or(Rat::ZERO), p[0]);
        let (an, bn) = (a.num(ca), a.num(cb));
        if ca == Rat::ONE {
            // Arithmetic: uₙ = u₀ + n·r
            steps.push(Step::new("sq.arith", vec![Arg::E(bn)]));
            let nr = a.mul(&[n, bn]);
            let r = a.add(&[u0, nr]);
            let r = tidy(a, r);
            steps.push(Step::new("sq.explicit", vec![Arg::E(r)]));
            return Ok(r);
        }
        if cb.is_zero() {
            steps.push(Step::new("sq.geom", vec![Arg::E(an)]));
            let qn = a.pow(an, n);
            let r = a.mul(&[u0, qn]);
            steps.push(Step::new("sq.explicit", vec![Arg::E(r)]));
            geometric_limit(a, ca, u0, steps);
            return Ok(r);
        }
        // l = b/(1 - a), vₙ = uₙ - l is geometric of ratio a.
        let l = a.num(cb / (Rat::ONE - ca));
        steps.push(Step::new("sq.fixed", vec![Arg::E(l)]));
        let v0 = a.sub(u0, l);
        let v0 = tidy(a, v0);
        steps.push(Step::new("sq.aux", vec![Arg::E(l), Arg::E(an), Arg::E(v0)]));
        let qn = a.pow(an, n);
        let vn = a.mul(&[v0, qn]);
        let r = a.add(&[vn, l]);
        steps.push(Step::new("sq.explicit", vec![Arg::E(r)]));
        if ca.abs() < Rat::ONE {
            steps.push(Step::new("sq.lim_l", vec![Arg::E(an), Arg::E(l)]));
        } else {
            geometric_limit(a, ca, v0, steps);
        }
        return Ok(r);
    }
    // Non-linear: terms and fixed points l = f(l).
    let mut t = u0;
    let mut terms = vec![u0];
    for _ in 0..4 {
        let next = a.subst(fx, t);
        t = tidy(a, next);
        if a.approx.is_empty() && a.eval(t, C::re(0.0)).re.abs() > 1e12 {
            break;
        }
        terms.push(t);
    }
    steps.push(Step::new("sq.terms", vec![Arg::List(terms)]));
    let g = a.sub(fx, x);
    let fixed: Vec<Id> = real::zeros(a, g)?.into_iter().map(|p| p.id).collect();
    steps.push(Step::new("sq.fixed_pts", vec![Arg::List(fixed)]));
    Ok(t)
}

/// uₖ by applying the recurrence k times (exact), each term a step.
pub fn term(a: &mut Arena, f: Id, u0: Id, k: usize, steps: &mut Vec<Step>) -> Id {
    let (u, x) = (a.sym(b'u'), a.x());
    let fx = sym_to_x(a, f, u, x);
    let mut t = u0;
    let mut terms = vec![u0];
    for _ in 0..k {
        let next = a.subst(fx, t);
        t = tidy(a, next);
        terms.push(t);
    }
    steps.push(Step::new("sq.terms", vec![Arg::List(terms)]));
    t
}

/// The explicit form agrees with the recurrence: u₀ … u₇ computed both ways.
pub fn check_recurrence(a: &mut Arena, f: Id, u0: Id, r: Id) -> bool {
    let (u, n, x) = (a.sym(b'u'), a.sym(b'n'), a.x());
    let fx = sym_to_x(a, f, u, x);
    let rx = sym_to_x(a, r, n, x);
    let mut t = a.eval(u0, C::re(0.0)).re;
    for k in 0..8 {
        let e = a.eval(rx, C::re(k as f64)).re;
        if !(e.is_finite() && (e - t).abs() <= 1e-6 * (1.0 + t.abs())) {
            return false;
        }
        t = a.eval(fx, C::re(t)).re;
    }
    true
}

fn geometric_limit(a: &mut Arena, q: Rat, first: Id, steps: &mut Vec<Step>) {
    let qn = a.num(q);
    let key = if q.abs() < Rat::ONE {
        "sq.lim_0"
    } else if q == Rat::ONE {
        "sq.lim_const"
    } else if q > Rat::ONE {
        if a.eval(first, C::re(0.0)).re > 0.0 { "sq.lim_pinf" } else { "sq.lim_minf" }
    } else {
        "sq.lim_none"
    };
    steps.push(Step::new(key, vec![Arg::E(qn)]));
}

/// Replaces the letter `s` by x.
fn sym_to_x(a: &mut Arena, id: Id, s: Id, x: Id) -> Id {
    if id == s {
        return x;
    }
    match a.node(id) {
        Node::Add(..) | Node::Mul(..) => {
            let is_add = matches!(a.node(id), Node::Add(..));
            let ks = a.kids(id).to_vec();
            let v: Vec<Id> = ks.iter().map(|&k| sym_to_x(a, k, s, x)).collect();
            if is_add { a.add(&v) } else { a.mul(&v) }
        }
        Node::Pow(b, e) => {
            let (nb, ne) = (sym_to_x(a, b, s, x), sym_to_x(a, e, s, x));
            a.pow(nb, ne)
        }
        Node::Fun(f, u) => {
            let nu = sym_to_x(a, u, s, x);
            a.fun(f, nu)
        }
        _ => id,
    }
}

// ---- differential equations -----------------------------------------------------------------

/// `q·y'' + p·y' + r·y + k = 0` read from text where y'' and y' were renamed Q and P.
pub fn ode(a: &mut Arena, lhs: Id, rhs: Id, ic: &[(Id, Id, bool)], steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let d = a.sub(lhs, rhs);
    let (cs, k) = discrete::linear_coeffs(a, d, b"qpy").ok_or(MathError::Unsupported)?;
    let (cq, cp, cy) = (cs[0], cs[1], cs[2]);
    let x = a.x();
    let (ca, cb) = (a.sym(b'A'), a.sym(b'B'));
    let general = if cq.is_zero() {
        if cp.is_zero() {
            return Err(MathError::Unsupported);
        }
        // y' = αy + β
        let (al, be) = (-cy / cp, -k / cp);
        let (aln, ben) = (a.num(al), a.num(be));
        let ys = a.sym(b'y');
        let ay = a.mul(&[aln, ys]);
        let rhs = a.add(&[ay, ben]);
        steps.push(Step::new("de.first", vec![Arg::E(rhs)]));
        if al.is_zero() {
            let t = a.mul(&[ben, x]);
            a.add(&[t, ca])
        } else {
            let ax = a.mul(&[aln, x]);
            let e = a.fun(Fun::Exp, ax);
            let t = a.mul(&[ca, e]);
            let part = a.num(-be / al);
            if !be.is_zero() {
                steps.push(Step::new("de.particular", vec![Arg::E(part)]));
            }
            a.add(&[t, part])
        }
    } else {
        if !k.is_zero() {
            return Err(MathError::Unsupported);
        }
        // r² + pr + q = 0
        let (p, q) = (cp / cq, cy / cq);
        let (pn, qn) = (a.num(p), a.num(q));
        steps.push(Step::new("de.char", vec![Arg::E(pn), Arg::E(qn)]));
        let delta = p * p - Rat::int(4) * q;
        let dn = a.num(delta);
        steps.push(Step::new("s.delta", vec![Arg::E(dn)]));
        let half = a.num(Rat::HALF);
        let mp = a.num(-p);
        if delta.is_zero() {
            let r = a.num(-p * Rat::HALF);
            let rx = a.mul(&[r, x]);
            let e = a.fun(Fun::Exp, rx);
            let bx = a.mul(&[cb, x]);
            let s = a.add(&[ca, bx]);
            a.mul(&[s, e])
        } else if delta > Rat::ZERO {
            let sd = a.sqrt(dn);
            let msd = a.neg(sd);
            let s1 = a.add(&[mp, msd]);
            let s2 = a.add(&[mp, sd]);
            let (r1, r2) = (a.mul(&[half, s1]), a.mul(&[half, s2]));
            let (r1, r2) = (tidy(a, r1), tidy(a, r2));
            let (x1, x2) = (a.mul(&[r1, x]), a.mul(&[r2, x]));
            let (e1, e2) = (a.fun(Fun::Exp, x1), a.fun(Fun::Exp, x2));
            let (t1, t2) = (a.mul(&[ca, e1]), a.mul(&[cb, e2]));
            a.add(&[t1, t2])
        } else {
            // r = α ± iβ
            let al = a.num(-p * Rat::HALF);
            let nd = a.num(-delta);
            let sd = a.sqrt(nd);
            let be = a.mul(&[half, sd]);
            let be = tidy(a, be);
            let bx = a.mul(&[be, x]);
            let (co, si) = (a.fun(Fun::Cos, bx), a.fun(Fun::Sin, bx));
            let (t1, t2) = (a.mul(&[ca, co]), a.mul(&[cb, si]));
            let s = a.add(&[t1, t2]);
            let ax = a.mul(&[al, x]);
            let e = a.fun(Fun::Exp, ax);
            a.mul(&[e, s])
        }
    };
    let general = tidy(a, general);
    steps.push(Step::new("de.general", vec![Arg::E(general)]));
    if ic.is_empty() {
        return Ok(general);
    }
    // Initial conditions: a linear system in A (and B).
    let dg = diff::derive(a, general, &mut Vec::new())?;
    let mut eqs = Vec::new();
    for &(x0, y0, is_deriv) in ic {
        let g = if is_deriv { dg } else { general };
        let v = a.subst(g, x0);
        let v = a.expand(v);
        eqs.push((v, y0));
    }
    let vars: Vec<u8> = if cq.is_zero() { vec![b'A'] } else { vec![b'A', b'B'] };
    if eqs.len() != vars.len() {
        return Err(MathError::Unsupported);
    }
    let sol = discrete::system_numeric_coeffs(a, &eqs, &vars)?;
    let mut y = general;
    for (v, s) in vars.iter().zip(sol) {
        let sym = a.sym(*v);
        y = replace_sym(a, y, sym, s);
    }
    let y = tidy(a, y);
    steps.push(Step::new("de.ic", vec![Arg::E(y)]));
    Ok(y)
}

fn replace_sym(a: &mut Arena, id: Id, s: Id, by: Id) -> Id {
    if id == s {
        return by;
    }
    match a.node(id) {
        Node::Add(..) | Node::Mul(..) => {
            let is_add = matches!(a.node(id), Node::Add(..));
            let ks = a.kids(id).to_vec();
            let v: Vec<Id> = ks.iter().map(|&k| replace_sym(a, k, s, by)).collect();
            if is_add { a.add(&v) } else { a.mul(&v) }
        }
        Node::Pow(b, e) => {
            let (nb, ne) = (replace_sym(a, b, s, by), replace_sym(a, e, s, by));
            a.pow(nb, ne)
        }
        Node::Fun(f, u) => {
            let nu = replace_sym(a, u, s, by);
            a.fun(f, nu)
        }
        _ => id,
    }
}

// ---- tangent line ----------------------------------------------------------------------------

/// y = f'(a)(x - a) + f(a)
pub fn tangent(a: &mut Arena, f: Id, x0: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let d = diff::derive(a, f, &mut Vec::new())?;
    let (fa, da) = (a.subst(f, x0), a.subst(d, x0));
    let (fa, da) = (tidy(a, fa), tidy(a, da));
    steps.push(Step::new("tg.values", vec![Arg::E(x0), Arg::E(fa), Arg::E(da)]));
    let x = a.x();
    let dx = a.sub(x, x0);
    let t = a.mul(&[da, dx]);
    let y = a.add(&[t, fa]);
    let y = a.expand(y);
    let y = tidy(a, y);
    steps.push(Step::new("tg.line", vec![Arg::E(y)]));
    Ok(y)
}

// ---- space geometry ----------------------------------------------------------------------------

pub type V3 = [Id; 3];

pub fn sub3(a: &mut Arena, p: V3, q: V3) -> V3 {
    [0, 1, 2].map(|i| {
        let d = a.sub(p[i], q[i]);
        tidy(a, d)
    })
}

pub fn dot(a: &mut Arena, u: V3, v: V3) -> Id {
    let t: Vec<Id> = (0..3).map(|i| a.mul(&[u[i], v[i]])).collect();
    let s = a.add(&t);
    tidy(a, s)
}

pub fn cross(a: &mut Arena, u: V3, v: V3) -> V3 {
    let c = |a: &mut Arena, i: usize, j: usize| {
        let (p, q) = (a.mul(&[u[i], v[j]]), a.mul(&[u[j], v[i]]));
        let d = a.sub(p, q);
        tidy(a, d)
    };
    [c(a, 1, 2), c(a, 2, 0), c(a, 0, 1)]
}

pub fn norm(a: &mut Arena, u: V3) -> Id {
    let d = dot(a, u, u);
    let s = a.sqrt(d);
    tidy(a, s)
}

pub fn vec_text(a: &Arena, u: V3) -> String {
    format!("({} ; {} ; {})", crate::print::text(a, u[0]), crate::print::text(a, u[1]), crate::print::text(a, u[2]))
}

/// Plane through three points: normal n = AB ∧ AC, then ax + by + cz + d = 0.
pub fn plane(a: &mut Arena, pa: V3, pb: V3, pc: V3, steps: &mut Vec<Step>) -> Result<(V3, Id), MathError> {
    let (ab, ac) = (sub3(a, pb, pa), sub3(a, pc, pa));
    let n = cross(a, ab, ac);
    if n.iter().all(|&c| a.as_num(c) == Some(Rat::ZERO)) {
        steps.push(Step::new("ge.aligned", vec![]));
        return Err(MathError::Domain);
    }
    steps.push(Step::new("ge.normal", vec![Arg::S(vec_text(a, ab)), Arg::S(vec_text(a, ac)), Arg::S(vec_text(a, n))]));
    let d = dot(a, n, pa);
    let md = a.neg(d);
    let (x, y, z) = (a.x(), a.sym(b'y'), a.sym(b'z'));
    let t: Vec<Id> = [x, y, z].iter().zip(n).map(|(&v, c)| a.mul(&[c, v])).collect();
    let mut all = t;
    all.push(md);
    let eq = a.add(&all);
    steps.push(Step::new("ge.plane", vec![Arg::E(eq)]));
    Ok((n, eq))
}

/// Distance from a point to the plane ax + by + cz + d = 0.
pub fn distance(a: &mut Arena, p: V3, plane: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let (cs, k) = discrete::linear_coeffs(a, plane, b"xyz").ok_or(MathError::Unsupported)?;
    let n: V3 = [a.num(cs[0]), a.num(cs[1]), a.num(cs[2])];
    let kn = a.num(k);
    let np = dot(a, n, p);
    let top = a.add(&[np, kn]);
    let top = a.fun(Fun::Abs, top);
    let nn = norm(a, n);
    let dist = a.div(top, nn);
    let dist = tidy(a, dist);
    steps.push(Step::new("ge.dist", vec![Arg::E(top), Arg::E(nn), Arg::E(dist)]));
    Ok(dist)
}

/// Dot and cross products, norms, angle, orthogonality.
pub fn vectors(a: &mut Arena, u: V3, v: V3, steps: &mut Vec<Step>) -> (Id, V3) {
    let d = dot(a, u, v);
    let c = cross(a, u, v);
    let (nu, nv) = (norm(a, u), norm(a, v));
    steps.push(Step::new("ge.dot", vec![Arg::E(d)]));
    steps.push(Step::new("ge.cross", vec![Arg::S(vec_text(a, c))]));
    steps.push(Step::new("ge.norms", vec![Arg::E(nu), Arg::E(nv)]));
    let den = a.mul(&[nu, nv]);
    let cos = a.div(d, den);
    let cos = tidy(a, cos);
    steps.push(Step::new("ge.cos", vec![Arg::E(cos)]));
    if a.as_num(d) == Some(Rat::ZERO) {
        steps.push(Step::new("ge.ortho", vec![]));
    }
    if c.iter().all(|&k| a.as_num(k) == Some(Rat::ZERO)) {
        steps.push(Step::new("ge.colinear", vec![]));
    }
    (d, c)
}

/// Σ u(k) for k from `lo` to `hi`: exact when hi is a number; for hi = n, the formulas
/// of arithmetic and geometric sums.
pub fn sum(a: &mut Arena, u: Id, lo: Id, hi: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    if let (Some(l), Some(h)) = (a.as_num(lo), a.as_num(hi)) {
        if !(l.is_int() && h.is_int()) || h.num() - l.num() > 10_000 {
            return Err(MathError::Unsupported);
        }
        let mut terms = Vec::new();
        for k in l.num()..=h.num() {
            let kn = a.int(k);
            terms.push(a.subst(u, kn));
        }
        let s = a.add(&terms);
        let s = tidy(a, s);
        steps.push(Step::new("sq.sum_direct", vec![Arg::E(s)]));
        return Ok(s);
    }
    let one = a.int(1);
    let count = { let d = a.sub(hi, lo); let c = a.add(&[d, one]); tidy(a, c) };
    let (first, last) = { let f = a.subst(u, lo); let l = a.subst(u, hi); (tidy(a, f), tidy(a, l)) };
    if a.to_poly(u).is_some_and(|p| p.len() <= 2) {
        // count·(first + last)/2
        let s = a.add(&[first, last]);
        let h = a.num(Rat::HALF);
        let r = a.mul(&[h, count, s]);
        let r = a.expand(r);
        let r = tidy(a, r);
        steps.push(Step::new("sq.sum_arith", vec![Arg::P(count), Arg::E(first), Arg::E(last), Arg::E(r)]));
        return Ok(r);
    }
    // Geometric: u(k + 1)/u(k) constant.
    let x = a.x();
    let k1 = a.add(&[x, one]);
    let next = a.subst(u, k1);
    let q = a.div(next, u);
    let q = a.together(q);
    let q = tidy(a, q);
    if !a.has_x(q) && a.as_num(q) != Some(Rat::ONE) {
        let qc = a.pow(q, count);
        let num = a.sub(one, qc);
        let den = a.sub(one, q);
        let f = a.div(num, den);
        let r = a.mul(&[first, f]);
        let r = tidy(a, r);
        steps.push(Step::new("sq.sum_geom", vec![Arg::E(q), Arg::E(first), Arg::E(count), Arg::E(r)]));
        return Ok(r);
    }
    Err(MathError::Unsupported)
}

/// Line (A, B) ∩ plane: M = A + t·AB in the plane's equation.
pub fn line_plane(a: &mut Arena, pa: V3, pb: V3, plane: Id, steps: &mut Vec<Step>) -> Result<Option<V3>, MathError> {
    let (cs, k) = discrete::linear_coeffs(a, plane, b"xyz").ok_or(MathError::Unsupported)?;
    let ab = sub3(a, pb, pa);
    let r = |a: &Arena, id: Id| a.as_num(id).ok_or(MathError::Unsupported);
    let (mut c0, mut c1) = (k, Rat::ZERO);
    for i in 0..3 {
        c0 = c0 + cs[i] * r(a, pa[i])?;
        c1 = c1 + cs[i] * r(a, ab[i])?;
    }
    steps.push(Step::new("ge.param", vec![Arg::S(vec_text(a, pa)), Arg::S(vec_text(a, ab))]));
    if c1.is_zero() {
        let key = if c0.is_zero() { "ge.in_plane" } else { "ge.parallel" };
        steps.push(Step::new(key, vec![]));
        return Ok(None);
    }
    let t = -c0 / c1;
    let tn = a.num(t);
    let m: V3 = [0, 1, 2].map(|i| {
        let p = a.mul(&[tn, ab[i]]);
        let s = a.add(&[pa[i], p]);
        tidy(a, s)
    });
    steps.push(Step::new("ge.inter", vec![Arg::E(tn), Arg::S(vec_text(a, m))]));
    Ok(Some(m))
}

// ---- parametric curves -------------------------------------------------------------------------

/// x = f(t), y = g(t): derivatives, joint variation table, horizontal and vertical
/// tangents, and the velocity vector at t₀ if given.
pub fn parametric(a: &mut Arena, fx: Id, fy: Id, t0: Option<Id>, range: Option<(Id, Id)>, steps: &mut Vec<Step>) -> Result<String, MathError> {
    // Periodic curves are studied on one period, [0 ; 2π] unless a range is given.
    let periodic = [fx, fy].iter().any(|&f| [Fun::Sin, Fun::Cos, Fun::Tan].iter().any(|&g| crate::study::uses_fun(a, f, g)));
    let range = range.or_else(|| {
        periodic.then(|| {
            let z = a.int(0);
            let two = a.int(2);
            let pi = a.pi();
            (z, a.mul(&[two, pi]))
        })
    });
    let (rlo, rhi) = match range {
        Some((l, h)) => (a.eval(l, C::re(0.0)).re, a.eval(h, C::re(0.0)).re),
        None => (f64::NEG_INFINITY, f64::INFINITY),
    };
    if let Some((l, h)) = range {
        steps.push(Step::new("pa.range", vec![Arg::E(l), Arg::E(h)]));
    }
    let dx = diff::derive(a, fx, &mut Vec::new())?;
    let dy = diff::derive(a, fy, &mut Vec::new())?;
    let (dx, dy) = (tidy(a, dx), tidy(a, dy));
    steps.push(Step::new("pa.deriv", vec![Arg::E(dx), Arg::E(dy)]));
    let mut pts: Vec<real::Pt> = Vec::new();
    let zx = real::zeros(a, dx)?;
    let zy = real::zeros(a, dy)?;
    for p in zx.iter().chain(&zy) {
        let inside = if range.is_some() { p.v > rlo + 1e-12 && p.v < rhi - 1e-12 } else { p.v.abs() <= 50.0 };
        if inside && !pts.iter().any(|q| (q.v - p.v).abs() < 1e-9) {
            pts.push(*p);
        }
    }
    pts.sort_by(|p, q| p.v.total_cmp(&q.v));
    // Tangents: y'(t) = 0, x'(t) ≠ 0 → horizontal; x'(t) = 0, y'(t) ≠ 0 → vertical.
    for p in &pts {
        let (vx, vy) = (real::at(a, dx, p.v).unwrap_or(0.0), real::at(a, dy, p.v).unwrap_or(0.0));
        let (xv, yv) = (a.subst(fx, p.id), a.subst(fy, p.id));
        let (xv, yv) = (tidy(a, xv), tidy(a, yv));
        let key = match (vx.abs() < 1e-12, vy.abs() < 1e-12) {
            (false, true) => "pa.horizontal",
            (true, false) => "pa.vertical",
            _ => "pa.stationary",
        };
        steps.push(Step::new(key, vec![Arg::E(p.id), Arg::E(xv), Arg::E(yv)]));
    }
    if let Some(t0) = t0 {
        let (vx, vy) = (a.subst(dx, t0), a.subst(dy, t0));
        let (vx, vy) = (tidy(a, vx), tidy(a, vy));
        steps.push(Step::new("pa.speed", vec![Arg::E(t0), Arg::E(vx), Arg::E(vy)]));
    }
    // Joint table: t, sign of x', x, sign of y', y.
    let sign = |a: &Arena, g: Id, v: f64| match real::at(a, g, v) {
        Some(s) if s > 1e-12 => "+",
        Some(s) if s < -1e-12 => "-",
        Some(_) => "0",
        None => "‖",
    };
    let bounds: Vec<f64> = std::iter::once(rlo).chain(pts.iter().map(|p| p.v)).chain(std::iter::once(rhi)).collect();
    let mut cols: Vec<[String; 5]> = Vec::new();
    let lim = |a: &mut Arena, g: Id, pt: Point| limit::limit(a, g, pt, &mut Vec::new()).ok().map(|l| match l {
        limit::Limit::Finite(v) => crate::print::text(a, v),
        limit::Limit::PosInf => "+∞".into(),
        limit::Limit::NegInf => "-∞".into(),
        limit::Limit::None => "".into(),
    }).unwrap_or_default();
    let end_col = |a: &mut Arena, e: Option<Id>, inf: Point| -> [String; 5] {
        match e {
            Some(t) => {
                let (xv, yv) = (a.subst(fx, t), a.subst(fy, t));
                let (xv, yv) = (tidy(a, xv), tidy(a, yv));
                [crate::print::text(a, t), sign(a, dx, a.eval(t, C::re(0.0)).re).into(), crate::print::text(a, xv), sign(a, dy, a.eval(t, C::re(0.0)).re).into(), crate::print::text(a, yv)]
            }
            None => {
                let label = if inf == Point::NegInf { "-∞" } else { "+∞" };
                [label.into(), String::new(), lim(a, fx, inf), String::new(), lim(a, fy, inf)]
            }
        }
    };
    let first = end_col(a, range.map(|r| r.0), Point::NegInf);
    cols.push(first);
    for i in 0..bounds.len() - 1 {
        let m = real::inside(bounds[i], bounds[i + 1]);
        let (sx, sy) = (sign(a, dx, m), sign(a, dy, m));
        let arrow = |s: &str| if s == "+" { "↗" } else if s == "-" { "↘" } else { "" };
        cols.push([String::new(), sx.into(), arrow(sx).into(), sy.into(), arrow(sy).into()]);
        if i < pts.len() {
            let p = pts[i];
            let (xv, yv) = (a.subst(fx, p.id), a.subst(fy, p.id));
            let (xv, yv) = (tidy(a, xv), tidy(a, yv));
            cols.push([
                crate::print::text(a, p.id),
                sign(a, dx, p.v).into(),
                crate::print::text(a, xv),
                sign(a, dy, p.v).into(),
                crate::print::text(a, yv),
            ]);
        }
    }
    let last = end_col(a, range.map(|r| r.1), Point::PosInf);
    cols.push(last);
    let labels = ["t", "x'(t)", "x(t)", "y'(t)", "y(t)"];
    let mut rows: Vec<String> = labels.iter().map(|l| format!("{l:<6}│")).collect();
    for col in &cols {
        let w = col.iter().map(|s| s.chars().count()).max().unwrap_or(0) + 2;
        for (r, s) in col.iter().enumerate() {
            let pad = w - s.chars().count();
            rows[r].push_str(&" ".repeat(pad / 2));
            rows[r].push_str(s);
            rows[r].push_str(&" ".repeat(pad - pad / 2));
        }
    }
    Ok(rows.iter().map(|r| r.trim_end().to_string()).collect::<Vec<_>>().join("\n"))
}
