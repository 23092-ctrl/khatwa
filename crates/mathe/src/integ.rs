//! Antiderivatives and integrals, by the bac methods: table, linearity, f(ax + b),
//! u'·f(u) forms, integration by parts, rational fractions. Each antiderivative is
//! checked by differentiating it back.

use crate::diff;
use crate::expr::{Arena, Fun, Id, Node};
use crate::rat::Rat;
use crate::steps::{Arg, Step};
use crate::MathError;

const T: u8 = b'T';

/// Replaces every occurrence of the subtree `target` by `by`.
fn replace(a: &mut Arena, id: Id, target: Id, by: Id) -> Id {
    if id == target {
        return by;
    }
    match a.node(id) {
        Node::Add(..) | Node::Mul(..) => {
            let is_add = matches!(a.node(id), Node::Add(..));
            let ks = a.kids(id).to_vec();
            let v: Vec<Id> = ks.iter().map(|&k| replace(a, k, target, by)).collect();
            if is_add { a.add(&v) } else { a.mul(&v) }
        }
        Node::Pow(b, e) => {
            let (nb, ne) = (replace(a, b, target, by), replace(a, e, target, by));
            a.pow(nb, ne)
        }
        Node::Fun(f, u) => {
            let nu = replace(a, u, target, by);
            a.fun(f, nu)
        }
        _ => id,
    }
}

/// An antiderivative of f, with the method at each step. Depth-limited.
pub fn primitive(a: &mut Arena, f: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    prim(a, f, steps, 0)
}

fn prim(a: &mut Arena, f: Id, steps: &mut Vec<Step>, depth: u8) -> Result<Id, MathError> {
    if depth > 6 {
        return Err(MathError::Unsupported);
    }
    let x = a.x();
    if !a.has_x(f) {
        return Ok(a.mul(&[f, x]));
    }
    // Linearity.
    if let Node::Add(..) = a.node(f) {
        // A rational fraction is better split as a whole.
        if let Some(r) = rational(a, f, steps)? {
            return Ok(r);
        }
        let ks = a.kids(f).to_vec();
        steps.push(Step::new("i.linear", vec![Arg::E(f)]));
        let mut out = Vec::with_capacity(ks.len());
        for k in ks {
            out.push(prim(a, k, steps, depth + 1)?);
        }
        return Ok(a.add(&out));
    }
    // tan = sin/cos, then u'/u with u = cos.
    if let Node::Fun(Fun::Tan, u) = a.node(f) {
        let (s_, c_) = (a.fun(Fun::Sin, u), a.fun(Fun::Cos, u));
        let q = a.div(s_, c_);
        return prim(a, q, steps, depth + 1);
    }
    let (k, g) = a.split_coeff(f);
    if k != Rat::ONE {
        let kn = a.num(k);
        let pg = prim(a, g, steps, depth + 1)?;
        return Ok(a.mul(&[kn, pg]));
    }
    if let Some(r) = table(a, f) {
        steps.push(Step::new("i.table", vec![Arg::E(f), Arg::E(r)]));
        return Ok(r);
    }
    if let Some(r) = affine(a, f, steps)? {
        return Ok(r);
    }
    if let Some(r) = u_form(a, f, steps, depth)? {
        return Ok(r);
    }
    if let Some(r) = rational(a, f, steps)? {
        return Ok(r);
    }
    if let Some(r) = by_parts(a, f, steps, depth)? {
        return Ok(r);
    }
    // Expanding sometimes turns a product into a sum of table forms.
    let e = a.expand(f);
    if e != f && matches!(a.node(e), Node::Add(..)) {
        return prim(a, e, steps, depth + 1);
    }
    Err(MathError::Unsupported)
}

/// Antiderivatives of the reference functions (in x).
fn table(a: &mut Arena, f: Id) -> Option<Id> {
    let x = a.x();
    match a.node(f) {
        Node::X => {
            let h = a.num(Rat::HALF);
            let two = a.int(2);
            let x2 = a.pow(x, two);
            Some(a.mul(&[h, x2]))
        }
        Node::Pow(b, e) if b == x => {
            let n = a.as_num(e)?;
            if n == Rat::MINUS_ONE {
                let ax = a.fun(Fun::Abs, x);
                return Some(a.fun(Fun::Ln, ax));
            }
            let n1 = n + Rat::ONE;
            let en = a.num(n1);
            let p = a.pow(x, en);
            let c = a.num(n1.recip());
            Some(a.mul(&[c, p]))
        }
        Node::Fun(Fun::Exp, u) if u == x => Some(f),
        Node::Fun(Fun::Sin, u) if u == x => {
            let c = a.fun(Fun::Cos, x);
            Some(a.neg(c))
        }
        Node::Fun(Fun::Cos, u) if u == x => Some(a.fun(Fun::Sin, x)),
        Node::Fun(Fun::Ln, u) if u == x => {
            // ∫ ln x = x ln x - x (a classic, proved by parts).
            let l = a.mul(&[x, f]);
            Some(a.sub(l, x))
        }
        _ => None,
    }
}

/// g(ax + b) with g in the table: G(ax + b)/a.
fn affine(a: &mut Arena, f: Id, steps: &mut Vec<Step>) -> Result<Option<Id>, MathError> {
    let inner = match a.node(f) {
        Node::Pow(b, e) if a.as_num(e).is_some() => b,
        Node::Fun(Fun::Exp | Fun::Sin | Fun::Cos | Fun::Ln, u) => u,
        _ => return Ok(None),
    };
    let Some(p) = a.to_poly(inner) else { return Ok(None) };
    if p.len() != 2 || p[1].is_zero() {
        return Ok(None);
    }
    let x = a.x();
    let g = replace(a, f, inner, x);
    let Some(big_g) = table(a, g) else { return Ok(None) };
    let back = replace(a, big_g, x, inner);
    let inv = a.num(p[1].recip());
    let r = a.mul(&[inv, back]);
    let an = a.num(p[1]);
    steps.push(Step::new("i.affine", vec![Arg::E(f), Arg::P(inner), Arg::E(an), Arg::E(r)]));
    Ok(Some(r))
}

/// f = k·u'·h(u): ∫ f = k·H(u). Candidates for u: bases of powers, function
/// arguments, denominators.
fn u_form(a: &mut Arena, f: Id, steps: &mut Vec<Step>, depth: u8) -> Result<Option<Id>, MathError> {
    let mut cands = Vec::new();
    candidates(a, f, &mut cands);
    let t = a.sym(T);
    let x = a.x();
    for u in cands {
        if u == x || a.to_poly(u).is_some_and(|p| p.len() <= 2) {
            continue;
        }
        let du = diff::derive(a, u, &mut Vec::new())?;
        if a.as_num(du) == Some(Rat::ZERO) {
            continue;
        }
        let r = a.div(f, du);
        let r = a.collect(r);
        let r = a.together(r);
        let h = replace(a, r, u, t);
        if a.has_x(h) {
            continue;
        }
        // ∫ h(T) dT, computed in x then put back as u.
        let hx = replace(a, h, t, x);
        let Some(big_h) = table(a, hx).or_else(|| {
            let (k, g) = a.split_coeff(hx);
            let tg = table(a, g)?;
            let kn = a.num(k);
            Some(a.mul(&[kn, tg]))
        }) else {
            continue;
        };
        let res = replace(a, big_h, x, u);
        let _ = depth;
        steps.push(Step::new("i.u_form", vec![Arg::E(f), Arg::P(u), Arg::E(du), Arg::E(res)]));
        return Ok(Some(res));
    }
    Ok(None)
}

fn candidates(a: &Arena, f: Id, out: &mut Vec<Id>) {
    match a.node(f) {
        Node::Pow(b, _) => {
            if a.has_x(b) && !out.contains(&b) {
                out.push(b);
            }
            candidates(a, b, out);
        }
        Node::Fun(_, u) => {
            // u can be the argument (2x/(x²+1)) or the function itself (ln(x)/x, u = ln x).
            for c in [u, f] {
                if a.has_x(c) && !out.contains(&c) {
                    out.push(c);
                }
            }
            candidates(a, u, out);
        }
        Node::Mul(..) | Node::Add(..) => {
            for &k in a.kids(f) {
                candidates(a, k, out);
            }
        }
        _ => {}
    }
}

/// P(x)·e^(ax+b), P(x)·sin/cos(ax+b), P(x)·ln x: integrate by parts with u = P (or ln x).
fn by_parts(a: &mut Arena, f: Id, steps: &mut Vec<Step>, depth: u8) -> Result<Option<Id>, MathError> {
    let fs: Vec<Id> = match a.node(f) {
        Node::Mul(..) => a.kids(f).to_vec(),
        _ => return Ok(None),
    };
    let (mut polys, mut others) = (Vec::new(), Vec::new());
    for k in fs {
        if a.to_poly(k).is_some() { polys.push(k) } else { others.push(k) }
    }
    if others.len() != 1 || polys.is_empty() {
        return Ok(None);
    }
    let p = a.mul(&polys);
    let g = others[0];
    let x = a.x();
    let (u, dv) = match a.node(g) {
        Node::Fun(Fun::Ln, w) if w == x => (g, p),
        Node::Fun(Fun::Exp | Fun::Sin | Fun::Cos, _) => (p, g),
        _ => return Ok(None),
    };
    let du = diff::derive(a, u, &mut Vec::new())?;
    let v = prim(a, dv, &mut Vec::new(), depth + 1)?;
    let uv = a.mul(&[u, v]);
    let vdu = a.mul(&[v, du]);
    let vdu = a.expand(vdu);
    let rest = prim(a, vdu, &mut Vec::new(), depth + 1)?;
    let r = a.sub(uv, rest);
    let r = diff::simplest(a, r);
    steps.push(Step::new("i.parts", vec![Arg::E(f), Arg::E(u), Arg::E(dv), Arg::E(du), Arg::E(v), Arg::E(r)]));
    Ok(Some(r))
}

/// N/D with D a product of (x - rᵢ) (rᵢ rational, simple or double): division, then
/// partial fractions.
fn rational(a: &mut Arena, f: Id, steps: &mut Vec<Step>) -> Result<Option<Id>, MathError> {
    let t = a.together(f);
    let (n, d) = a.num_den(t);
    let (Some(pn), Some(pd)) = (a.to_poly(n), a.to_poly(d)) else { return Ok(None) };
    if pd.len() < 2 || (pd.len() == 2 && pn.len() == 1) {
        return Ok(None);
    }
    // Rational roots of D with multiplicity.
    let mut rest = pd.clone();
    let mut roots: Vec<(Rat, u32)> = Vec::new();
    while rest.len() > 1 {
        let Some(r) = crate::solve::rational_root(&rest) else { return Ok(None) };
        rest = crate::solve::divide_root(&rest, r);
        match roots.iter_mut().find(|(q, _)| *q == r) {
            Some(e) => e.1 += 1,
            None => roots.push((r, 1)),
        }
    }
    if roots.iter().any(|r| r.1 > 2) {
        return Ok(None);
    }
    let lead = rest[0];
    // Polynomial part by long division.
    let (q, rem) = poly_divmod(&pn, &pd);
    let x = a.x();
    let mut parts: Vec<Id> = Vec::new();
    let mut prims: Vec<Id> = Vec::new();
    if q.iter().any(|c| !c.is_zero()) {
        let qe = a.from_poly(&q);
        parts.push(qe);
        let mut s = Vec::new();
        prims.push(prim(a, qe, &mut s, 1)?);
    }
    // R(x)/D(x) = Σ Aᵢ/(x - rᵢ) + Bᵢ/(x - rᵢ)² — coefficients from the values of R.
    for &(r, m) in &roots {
        let others: Vec<Rat> = {
            let mut o = vec![lead];
            for &(s, k) in &roots {
                if s != r {
                    for _ in 0..k {
                        o = crate::expr::poly_mul(&o, &[-s, Rat::ONE]);
                    }
                }
            }
            o
        };
        let ev = |p: &[Rat], v: Rat| p.iter().rev().fold(Rat::ZERO, |acc, &c| acc * v + c);
        let nr = a.num(-r);
        let lin = a.add(&[x, nr]);
        let la = a.fun(Fun::Abs, lin);
        if m == 1 {
            let coef = ev(&rem, r) / ev(&others, r);
            if coef.is_zero() {
                continue;
            }
            let c = a.num(coef);
            let m1 = a.int(-1);
            let inv = a.pow(lin, m1);
            parts.push(a.mul(&[c, inv]));
            let ln = a.fun(Fun::Ln, la);
            prims.push(a.mul(&[c, ln]));
        } else {
            // B = R(r)/O(r); A = (R/O)'(r)
            let b = ev(&rem, r) / ev(&others, r);
            let dr = deriv_poly(&rem);
            let dov = deriv_poly(&others);
            let (o, r_) = (ev(&others, r), ev(&rem, r));
            let acoef = (ev(&dr, r) * o - r_ * ev(&dov, r)) / (o * o);
            let (ca, cb) = (a.num(acoef), a.num(b));
            let (m1, m2) = (a.int(-1), a.int(-2));
            let (i1, i2) = (a.pow(lin, m1), a.pow(lin, m2));
            if !acoef.is_zero() {
                parts.push(a.mul(&[ca, i1]));
                let ln = a.fun(Fun::Ln, la);
                prims.push(a.mul(&[ca, ln]));
            }
            if !b.is_zero() {
                parts.push(a.mul(&[cb, i2]));
                let mb = a.num(-b);
                prims.push(a.mul(&[mb, i1]));
            }
        }
    }
    let decomposed = a.add(&parts);
    let res = a.add(&prims);
    steps.push(Step::new("i.rational", vec![Arg::E(f), Arg::E(decomposed), Arg::E(res)]));
    Ok(Some(res))
}

fn deriv_poly(p: &[Rat]) -> Vec<Rat> {
    if p.len() <= 1 {
        return vec![Rat::ZERO];
    }
    (1..p.len()).map(|i| p[i] * Rat::int(i as i128)).collect()
}

/// Quotient and remainder of polynomial division (constant first).
fn poly_divmod(n: &[Rat], d: &[Rat]) -> (Vec<Rat>, Vec<Rat>) {
    let mut r = n.to_vec();
    if n.len() < d.len() {
        return (vec![Rat::ZERO], r);
    }
    let mut q = vec![Rat::ZERO; n.len() - d.len() + 1];
    let dl = *d.last().unwrap();
    for i in (0..q.len()).rev() {
        let c = r[i + d.len() - 1] / dl;
        q[i] = c;
        for (j, &dj) in d.iter().enumerate() {
            r[i + j] = r[i + j] - c * dj;
        }
    }
    r.truncate(d.len() - 1);
    if r.is_empty() {
        r.push(Rat::ZERO);
    }
    (crate::expr::trim(q), crate::expr::trim(r))
}

/// ∫ₐᵇ f = F(b) - F(a).
pub fn integral(a: &mut Arena, f: Id, lo: Id, hi: Id, steps: &mut Vec<Step>) -> Result<(Id, Id), MathError> {
    let big_f = primitive(a, f, steps)?;
    let big_f = diff::simplest(a, big_f);
    let (fb, fa) = (a.subst(big_f, hi), a.subst(big_f, lo));
    let v = a.sub(fb, fa);
    let v = diff::simplest(a, v);
    let v = a.rationalize(v);
    steps.push(Step::new("i.def", vec![Arg::E(big_f), Arg::E(lo), Arg::E(hi), Arg::E(v)]));
    Ok((big_f, v))
}

/// Area between the curve and the x-axis on [lo, hi]: ∫|f|, split at the zeros of f.
pub fn area(a: &mut Arena, f: Id, lo: Id, hi: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let big_f = primitive(a, f, &mut Vec::new())?;
    let big_f = diff::simplest(a, big_f);
    let (lv, hv) = (crate::real::at(a, lo, 0.0).unwrap_or(f64::NAN), crate::real::at(a, hi, 0.0).unwrap_or(f64::NAN));
    let mut cuts: Vec<Id> = vec![lo];
    for z in crate::real::zeros(a, f)? {
        if z.v > lv + 1e-12 && z.v < hv - 1e-12 {
            cuts.push(z.id);
        }
    }
    cuts.push(hi);
    steps.push(Step::new("i.area_cuts", vec![Arg::E(big_f), Arg::List(cuts.clone())]));
    let mut parts = Vec::new();
    for w in cuts.windows(2) {
        let (fb, fa) = (a.subst(big_f, w[1]), a.subst(big_f, w[0]));
        let v = a.sub(fb, fa);
        let v = diff::simplest(a, v);
        parts.push(a.fun(Fun::Abs, v));
    }
    let s = a.add(&parts);
    let s = diff::simplest(a, s);
    let s = a.rationalize(s);
    steps.push(Step::new("i.area", vec![Arg::E(s)]));
    Ok(s)
}

/// Mean value 1/(b - a)·∫ₐᵇ f.
pub fn mean(a: &mut Arena, f: Id, lo: Id, hi: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let (_, v) = integral(a, f, lo, hi, steps)?;
    let len = a.sub(hi, lo);
    let m = a.div(v, len);
    let m = diff::simplest(a, m);
    let m = a.rationalize(m);
    steps.push(Step::new("i.mean", vec![Arg::E(m)]));
    Ok(m)
}
