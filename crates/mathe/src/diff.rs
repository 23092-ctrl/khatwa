//! Derivatives with the rule used at each step, the way the bac expects them written.

use crate::expr::{Arena, Fun, Id, Node};
use crate::rat::Rat;
use crate::steps::{Arg, Step};
use crate::MathError;

pub fn derive(a: &mut Arena, f: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    go(a, f, steps, true)
}

/// Derivative of an operand inside a bigger rule. Elementary operands (polynomials,
/// `ln x`, `√x`…) need no sentence of their own: the rule's sentence already gives u'.
fn sub(a: &mut Arena, u: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    if elementary(a, u) { go(a, u, &mut Vec::new(), false) } else { go(a, u, steps, false) }
}

fn elementary(a: &Arena, u: Id) -> bool {
    a.to_poly(u).is_some()
        || match a.node(u) {
            Node::Fun(_, v) => a.node(v) == Node::X,
            Node::Pow(b, _) => a.node(b) == Node::X,
            _ => false,
        }
}

fn go(a: &mut Arena, f: Id, steps: &mut Vec<Step>, top: bool) -> Result<Id, MathError> {
    if !a.has_x(f) {
        return Ok(a.int(0));
    }
    let r = match a.node(f) {
        Node::X => a.int(1),
        Node::Add(..) => {
            let ks = a.kids(f).to_vec();
            steps.push(Step::new(if top { "d.sum" } else { "d.sum_in" }, vec![Arg::E(f)]));
            let mut ds = Vec::with_capacity(ks.len());
            for k in ks {
                ds.push(go(a, k, steps, false)?);
            }
            a.add(&ds)
        }
        Node::Mul(..) => product(a, f, steps)?,
        Node::Pow(b, e) => power(a, f, b, e, steps)?,
        Node::Fun(fun, u) => function(a, f, fun, u, steps)?,
        Node::Num(_) | Node::I | Node::Pi | Node::Sym(_) => unreachable!("constant handled above"),
    };
    Ok(r)
}

fn product(a: &mut Arena, f: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let (k, rest) = a.split_coeff(f);
    // k·u·v goes to the product rule below with u = k·(first factor), as written by hand.
    if k != Rat::ONE && !matches!(a.node(rest), Node::Mul(..)) {
        // (k·u)' = k·u'. For k·xⁿ one step is enough: (3x²)' = 6x.
        let simple = is_simple(a, rest);
        let du = if simple { go(a, rest, &mut Vec::new(), false)? } else { sub(a, rest, steps)? };
        let kn = a.num(k);
        let r = a.mul(&[kn, du]);
        if simple {
            steps.push(Step::new("d.power", vec![Arg::E(f), Arg::E(r)]));
        } else {
            steps.push(Step::new("d.const", vec![Arg::E(f), Arg::R(k), Arg::E(rest), Arg::E(r)]));
        }
        return Ok(r);
    }
    // Split into numerator and denominator; use the quotient rule when x is downstairs.
    let ks = a.kids(f).to_vec();
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    for &k in &ks {
        match a.node(k) {
            Node::Pow(b, e) if a.as_num(e).is_some_and(|q| q.is_neg()) && a.has_x(b) => {
                let ne = a.neg(e);
                bottom.push(a.pow(b, ne));
            }
            _ => top.push(k),
        }
    }
    if !bottom.is_empty() && top.iter().any(|&t| a.has_x(t)) {
        let u = a.mul(&top);
        let v = a.mul(&bottom);
        let du = sub(a, u, steps)?;
        let dv = sub(a, v, steps)?;
        // (u/v)' = (u'v - uv') / v²
        let duv = a.mul(&[du, v]);
        let udv = a.mul(&[u, dv]);
        let numer = a.sub(duv, udv);
        let numer = simplest(a, numer);
        let two = a.int(2);
        let v2 = a.pow(v, two);
        let r = a.div(numer, v2);
        steps.push(Step::new("d.quotient", vec![Arg::E(f), Arg::E(u), Arg::E(v), Arg::E(du), Arg::E(dv), Arg::E(r)]));
        return Ok(r);
    }
    // (uv)' = u'v + uv' with u the first factor (and its coefficient) and v the rest.
    let split = if a.as_num(ks[0]).is_some() { 2 } else { 1 };
    let u = a.mul(&ks[..split]);
    let v = a.mul(&ks[split..]);
    let du = sub(a, u, steps)?;
    let dv = sub(a, v, steps)?;
    let t1 = a.mul(&[du, v]);
    let t2 = a.mul(&[u, dv]);
    let r = a.add(&[t1, t2]);
    let r = simplest(a, r);
    steps.push(Step::new("d.product", vec![Arg::E(f), Arg::E(u), Arg::E(v), Arg::E(du), Arg::E(dv), Arg::E(r)]));
    Ok(r)
}

fn power(a: &mut Arena, f: Id, b: Id, e: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let Some(q) = a.as_num(e) else {
        if a.has_x(e) && !a.has_x(b) {
            // (b^u)' = u'·ln(b)·b^u
            let du = sub(a, e, steps)?;
            let lnb = a.fun(Fun::Ln, b);
            return Ok(a.mul(&[du, lnb, f]));
        }
        return Err(MathError::Unsupported);
    };
    let qm1 = a.num(q - Rat::ONE);
    let qn = a.num(q);
    let pw = a.pow(b, qm1);
    if a.node(b) == Node::X {
        // (xⁿ)' = n·xⁿ⁻¹
        let r = a.mul(&[qn, pw]);
        steps.push(Step::new("d.power", vec![Arg::E(f), Arg::E(r)]));
        return Ok(r);
    }
    let du = sub(a, b, steps)?;
    let r = a.mul(&[qn, pw, du]);
    let key = if q == Rat::HALF { "d.chain_sqrt" } else { "d.chain_pow" };
    steps.push(Step::new(key, vec![Arg::E(f), Arg::E(b), Arg::E(du), Arg::E(r)]));
    Ok(r)
}

fn function(a: &mut Arena, f: Id, fun: Fun, u: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    // f'(u) for the outer function, then multiply by u'.
    let outer = match fun {
        Fun::Exp => f,
        Fun::Ln => {
            let m = a.int(-1);
            a.pow(u, m)
        }
        Fun::Sin => a.fun(Fun::Cos, u),
        Fun::Cos => {
            let s = a.fun(Fun::Sin, u);
            a.neg(s)
        }
        // |u|' = u'·u/|u| where u ≠ 0
        Fun::Abs => a.div(u, f),
        Fun::Tan => {
            let t = a.fun(Fun::Tan, u);
            let two = a.int(2);
            let t2 = a.pow(t, two);
            let one = a.int(1);
            a.add(&[one, t2])
        }
    };
    if a.node(u) == Node::X {
        steps.push(Step::new("d.basic", vec![Arg::E(f), Arg::E(outer)]));
        return Ok(outer);
    }
    let du = sub(a, u, steps)?;
    let r = a.mul(&[outer, du]);
    let key = match fun {
        Fun::Exp => "d.chain_exp",
        Fun::Ln => "d.chain_ln",
        Fun::Sin => "d.chain_sin",
        Fun::Cos => "d.chain_cos",
        Fun::Tan => "d.chain_tan",
        Fun::Abs => "d.chain_abs",
    };
    steps.push(Step::new(key, vec![Arg::E(f), Arg::E(u), Arg::E(du), Arg::E(r)]));
    Ok(r)
}

/// The shortest of: the form as built, the expanded polynomial, the collected form.
/// `6(2x - 1)^2` stays factored; `(x + 1)e^x + x·e^x` becomes `(2x + 1)e^x`.
pub fn simplest(a: &mut Arena, id: Id) -> Id {
    let mut best = id;
    let mut len = crate::print::text(a, id).chars().count();
    let mut consider = |a: &mut Arena, c: Id| {
        let l = crate::print::text(a, c).chars().count();
        if l < len {
            (best, len) = (c, l);
        }
    };
    if let Some(p) = a.to_poly(id) {
        let e = a.from_poly(&p);
        consider(a, e);
    }
    let c = a.collect(id);
    consider(a, c);
    best
}

fn is_simple(a: &Arena, id: Id) -> bool {
    matches!(a.node(id), Node::X) || a.monomial_degree(id).is_some()
}
