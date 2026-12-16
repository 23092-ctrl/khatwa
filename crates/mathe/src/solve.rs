//! Polynomial equations up to degree 3 in ℝ or ℂ, solved the way the bac expects:
//! first degree, discriminant, obvious root then factorization.

use crate::expr::{Arena, C, Id};
use crate::rat::{Rat, gcd};
use crate::steps::{Arg, Step};
use crate::MathError;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    R,
    C,
}

#[derive(Debug, PartialEq)]
pub enum Roots {
    /// Every number is a solution.
    All,
    /// Distinct solutions, in order.
    Some(Vec<Id>),
}

pub fn solve(a: &mut Arena, lhs: Id, rhs: Id, field: Field, steps: &mut Vec<Step>) -> Result<Roots, MathError> {
    let d = a.sub(lhs, rhs);
    let p = a.to_poly(d).ok_or(MathError::Unsupported)?;
    let pe = a.from_poly(&p);
    if a.as_num(rhs) != Some(Rat::ZERO) || pe != lhs {
        steps.push(Step::new("s.standard", vec![Arg::E(pe)]));
    }
    let roots = match solve_poly(a, &p, field, steps)? {
        Roots::All => Roots::All,
        Roots::Some(found) => {
            let mut rs: Vec<Id> = Vec::with_capacity(found.len());
            for r in found {
                if !rs.contains(&r) {
                    rs.push(r);
                }
            }
            if field == Field::R {
                rs.sort_by(|&x, &y| a.eval(x, C::re(0.0)).re.total_cmp(&a.eval(y, C::re(0.0)).re));
            }
            Roots::Some(rs)
        }
    };
    Ok(roots)
}

fn solve_poly(a: &mut Arena, p: &[Rat], field: Field, steps: &mut Vec<Step>) -> Result<Roots, MathError> {
    match p.len() - 1 {
        0 => {
            if p[0].is_zero() {
                steps.push(Step::new("s.identity", vec![]));
                Ok(Roots::All)
            } else {
                let c = a.num(p[0]);
                steps.push(Step::new("s.impossible", vec![Arg::E(c)]));
                Ok(Roots::Some(vec![]))
            }
        }
        1 => {
            let r = a.num(-p[0] / p[1]);
            let (k, m) = (a.num(p[1]), a.num(-p[0]));
            if p[1] == Rat::ONE {
                steps.push(Step::new("s.linear1", vec![Arg::E(r)]));
            } else {
                steps.push(Step::new("s.linear", vec![Arg::E(k), Arg::E(m), Arg::E(r)]));
            }
            Ok(Roots::Some(vec![r]))
        }
        2 => Ok(Roots::Some(quadratic(a, p[2], p[1], p[0], field, steps))),
        n => {
            // ax⁴ + bx² + c: substitute X = x².
            if n == 4 && p[1].is_zero() && p[3].is_zero() {
                return Ok(Roots::Some(biquadratic(a, p, field, steps)));
            }
            // An obvious (rational) root, then factor and go down one degree.
            if let Some(r) = rational_root(p) {
                let rn = a.num(r);
                steps.push(Step::new("s.root", vec![Arg::E(rn)]));
                let q = divide_root(p, r);
                let x = a.x();
                let nr = a.num(-r);
                let lin = a.add(&[x, nr]);
                let qe = a.from_poly(&q);
                steps.push(Step::new("s.factor", vec![Arg::E(lin), Arg::E(qe)]));
                let mut rs = vec![rn];
                if let Roots::Some(more) = solve_poly(a, &q, field, steps)? {
                    rs.extend(more);
                }
                return Ok(Roots::Some(rs));
            }
            if field == Field::C {
                return Err(MathError::Unsupported);
            }
            // No exact method left: approximate the real roots.
            let roots = crate::real::poly_real_roots_numeric(p);
            let ids: Vec<Id> = roots.iter().map(|&v| a.approx(v)).collect();
            if ids.is_empty() {
                let pe = a.from_poly(p);
                steps.push(Step::new("s.numeric_none", vec![Arg::E(pe)]));
            } else {
                steps.push(Step::new("s.numeric", vec![Arg::List(ids.clone())]));
            }
            Ok(Roots::Some(ids))
        }
    }
}

fn quadratic(a: &mut Arena, ca: Rat, cb: Rat, cc: Rat, field: Field, steps: &mut Vec<Step>) -> Vec<Id> {
    let (na, nb, nc) = (a.num(ca), a.num(cb), a.num(cc));
    steps.push(Step::new("s.quad", vec![Arg::E(na), Arg::E(nb), Arg::E(nc)]));
    let delta = cb * cb - Rat::int(4) * ca * cc;
    let dn = a.num(delta);
    steps.push(Step::new("s.delta", vec![Arg::E(dn)]));
    let inv2a = a.num((Rat::int(2) * ca).recip());
    let mb = a.num(-cb);
    if delta.is_zero() {
        let r = a.mul(&[mb, inv2a]);
        steps.push(Step::new("s.delta_zero", vec![Arg::E(r)]));
        return vec![r];
    }
    if delta.is_neg() && field == Field::R {
        steps.push(Step::new("s.delta_neg_r", vec![]));
        return vec![];
    }
    // √Δ, or i√(-Δ) when Δ < 0.
    let sd = a.sqrt(dn);
    let (x1, x2) = (root_form(a, cb, ca, sd, -1), root_form(a, cb, ca, sd, 1));
    let key = if delta.is_neg() { "s.delta_neg_c" } else { "s.delta_pos" };
    steps.push(Step::new(key, vec![Arg::E(x1), Arg::E(x2)]));
    vec![x1, x2]
}

/// A rational root of a cubic, by the rational root theorem (`p/q` with `p | a₀`, `q | a₃`).
pub fn rational_root(p: &[Rat]) -> Option<Rat> {
    if p[0].is_zero() {
        return Some(Rat::ZERO);
    }
    // Integer coefficients: multiply by the lcm of the denominators.
    let l = p.iter().fold(1i128, |l, c| l / gcd(l, c.den()) * c.den());
    let ints: Vec<i128> = p.iter().map(|c| (*c * Rat::int(l)).num()).collect();
    let divisors = |n: i128| -> Vec<i128> {
        let n = n.abs();
        (1..=n.min(100_000)).filter(|d| n % d == 0).collect()
    };
    let (ps, qs) = (divisors(ints[0]), divisors(*ints.last().unwrap()));
    let eval = |r: Rat| p.iter().rev().fold(Rat::ZERO, |acc, &c| acc * r + c);
    for &pp in &ps {
        for &qq in &qs {
            for r in [Rat::new(pp, qq), Rat::new(-pp, qq)] {
                if eval(r).is_zero() {
                    return Some(r);
                }
            }
        }
    }
    None
}

/// `(-b ± √Δ)/(2a)` the way it is written by hand: `1 - √2` or `1 + 2i` when 2a divides
/// everything, `(-3 - √5)/2` otherwise.
fn root_form(a: &mut Arena, b: Rat, ca: Rat, sd: Id, sign: i128) -> Id {
    let two_a = Rat::int(2) * ca;
    let (k, rest) = a.split_coeff(sd);
    let k = k * Rat::int(sign);
    let (c0, c1) = (-b / two_a, k / two_a);
    if c0.is_int() && c1.is_int() {
        let (n0, n1) = (a.num(c0), a.num(c1));
        let t = a.mul(&[n1, rest]);
        return a.add(&[n0, t]);
    }
    // Integers B, K, A with (-b + k·√…)/(2a) = (B + K·√…)/A, then divide by their gcd.
    let l = [b, k, two_a].iter().fold(1i128, |l, c| l / gcd(l, c.den()) * c.den());
    let (bb, kk, aa) = ((-b * Rat::int(l)).num(), (k * Rat::int(l)).num(), (two_a * Rat::int(l)).num());
    let g = gcd(gcd(bb, kk), aa) * aa.signum();
    let (mb, kn) = (a.int(bb / g), a.int(kk / g));
    let t = a.mul(&[kn, rest]);
    let s = a.add(&[mb, t]);
    let inv = a.num(Rat::new(1, aa / g));
    a.mul(&[inv, s])
}

/// p(x) / (x - r) for a root r (synthetic division).
pub fn divide_root(p: &[Rat], r: Rat) -> Vec<Rat> {
    let mut q = vec![Rat::ZERO; p.len() - 1];
    let mut carry = Rat::ZERO;
    for i in (1..p.len()).rev() {
        carry = p[i] + carry * r;
        q[i - 1] = carry;
    }
    q
}

/// ax⁴ + bx² + c = 0 through X = x².
fn biquadratic(a: &mut Arena, p: &[Rat], field: Field, steps: &mut Vec<Step>) -> Vec<Id> {
    let (na, nb, nc) = (a.num(p[4]), a.num(p[2]), a.num(p[0]));
    steps.push(Step::new("s.biquad", vec![Arg::E(na), Arg::E(nb), Arg::E(nc)]));
    let xs = quadratic(a, p[4], p[2], p[0], Field::C, steps);
    let mut out = Vec::new();
    for xx in xs {
        // x² = X: X > 0 gives ±√X; X < 0 gives ±i√(-X) in ℂ only.
        let v = a.eval(xx, crate::expr::C::re(0.0));
        if v.im.abs() > 1e-12 {
            if field == Field::C {
                // Square roots of a non-real number: not in the bac syllabus at this degree.
                continue;
            }
            continue;
        }
        if v.re < 0.0 && field == Field::R {
            continue;
        }
        let r = a.sqrt(xx);
        let r = a.rationalize(r);
        let nr = a.neg(r);
        if v.re == 0.0 {
            out.push(r);
        } else {
            out.extend([nr, r]);
        }
    }
    let list = out.clone();
    steps.push(Step::new("s.biquad_back", vec![Arg::List(list)]));
    out
}
