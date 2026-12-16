//! Complex numbers: algebraic form, modulus, argument, trigonometric and exponential
//! forms, square roots, equations with complex coefficients, nth roots, and the plane
//! transformation z ↦ az + b.

use crate::diff;
use crate::expr::{Arena, C, Fun, Id, Node};
use crate::rat::Rat;
use crate::steps::{Arg, Step};
use crate::MathError;

/// `re + i·im`, both real expressions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cx {
    pub re: Id,
    pub im: Id,
}

fn tidy(a: &mut Arena, id: Id) -> Id {
    let s = diff::simplest(a, id);
    a.rationalize(s)
}

impl Cx {
    pub fn real(a: &mut Arena, r: Id) -> Cx {
        Cx { re: r, im: a.int(0) }
    }
    pub fn add(self, a: &mut Arena, o: Cx) -> Cx {
        Cx { re: a.add(&[self.re, o.re]), im: a.add(&[self.im, o.im]) }
    }
    pub fn mul(self, a: &mut Arena, o: Cx) -> Cx {
        let (ac, bd) = (a.mul(&[self.re, o.re]), a.mul(&[self.im, o.im]));
        let (ad, bc) = (a.mul(&[self.re, o.im]), a.mul(&[self.im, o.re]));
        let re = a.sub(ac, bd);
        let im = a.add(&[ad, bc]);
        let (re, im) = (a.expand(re), a.expand(im));
        Cx { re, im }
    }
    /// 1/(a + bi) = (a - bi)/(a² + b²)
    pub fn inv(self, a: &mut Arena) -> Result<Cx, MathError> {
        let two = a.int(2);
        let (r2, i2) = (a.pow(self.re, two), a.pow(self.im, two));
        let n = a.add(&[r2, i2]);
        let n = a.expand(n);
        if a.as_num(n) == Some(Rat::ZERO) {
            return Err(MathError::DivZero);
        }
        let ni = a.neg(self.im);
        Ok(Cx { re: a.div(self.re, n), im: a.div(ni, n) })
    }
    pub fn tidy(self, a: &mut Arena) -> Cx {
        Cx { re: tidy(a, self.re), im: tidy(a, self.im) }
    }
    /// The expression re + i·im.
    pub fn expr(self, a: &mut Arena) -> Id {
        let i = a.i();
        let t = a.mul(&[self.im, i]);
        a.add(&[self.re, t])
    }
    pub fn value(self, a: &Arena) -> C {
        let (r, i) = (a.eval(self.re, C::re(0.0)), a.eval(self.im, C::re(0.0)));
        C { re: r.re, im: i.re }
    }
}

/// The algebraic form of an expression built from numbers and i (no unknown).
pub fn algebraic(a: &mut Arena, id: Id) -> Result<Cx, MathError> {
    if a.has_x(id) {
        return Err(MathError::Unsupported);
    }
    let r = match a.node(id) {
        Node::I => Cx { re: a.int(0), im: a.int(1) },
        Node::Num(_) | Node::Pi | Node::Sym(_) => Cx::real(a, id),
        Node::Add(..) => {
            let ks = a.kids(id).to_vec();
            let z = a.int(0);
            let mut acc = Cx { re: z, im: z };
            for k in ks {
                let c = algebraic(a, k)?;
                acc = acc.add(a, c);
            }
            acc
        }
        Node::Mul(..) => {
            let ks = a.kids(id).to_vec();
            let one = a.int(1);
            let mut acc = Cx::real(a, one);
            for k in ks {
                let c = algebraic(a, k)?;
                acc = acc.mul(a, c);
            }
            acc
        }
        Node::Pow(b, e) => {
            let base = algebraic(a, b)?;
            match a.as_num(e) {
                Some(q) if q.is_int() && q.num().abs() <= 24 => {
                    let one = a.int(1);
                    let mut acc = Cx::real(a, one);
                    for _ in 0..q.num().abs() {
                        acc = acc.mul(a, base);
                    }
                    if q.is_neg() { acc.inv(a)? } else { acc }
                }
                _ if a.as_num(base.im) == Some(Rat::ZERO) => Cx::real(a, id),
                _ => return Err(MathError::Unsupported),
            }
        }
        // e^(a + ib) = e^a (cos b + i sin b)
        Node::Fun(Fun::Exp, u) => {
            let c = algebraic(a, u)?;
            let m = a.fun(Fun::Exp, c.re);
            let (co, si) = (a.fun(Fun::Cos, c.im), a.fun(Fun::Sin, c.im));
            Cx { re: a.mul(&[m, co]), im: a.mul(&[m, si]) }
        }
        Node::Fun(Fun::Abs, u) => {
            let c = algebraic(a, u)?;
            let m = modulus(a, c);
            Cx::real(a, m)
        }
        Node::Fun(..) => Cx::real(a, id),
        Node::X => unreachable!(),
    };
    Ok(r.tidy(a))
}

pub fn modulus(a: &mut Arena, z: Cx) -> Id {
    let two = a.int(2);
    let (r2, i2) = (a.pow(z.re, two), a.pow(z.im, two));
    let s = a.add(&[r2, i2]);
    let s = a.expand(s);
    let s = diff::simplest(a, s);
    let m = a.sqrt(s);
    tidy(a, m)
}

/// The argument in (-π, π], exact for the angles of the unit circle.
pub fn argument(a: &mut Arena, z: Cx) -> Result<Id, MathError> {
    let v = z.value(a);
    if v.re == 0.0 && v.im == 0.0 {
        return Err(MathError::Domain);
    }
    // With a parameter (a + ib) the angle is not a number.
    if a.has_sym(z.re) || a.has_sym(z.im) {
        return Err(MathError::Unsupported);
    }
    let t = v.im.atan2(v.re);
    // Multiples of π/12 cover π/6, π/4, π/3, π/2…
    let k = (t / std::f64::consts::PI * 12.0).round();
    let km = (k as i64).rem_euclid(12);
    if (k * std::f64::consts::PI / 12.0 - t).abs() < 1e-9 && (km % 2 == 0 || km % 3 == 0) {
        let q = a.num(Rat::new(k as i128, 12));
        let pi = a.pi();
        return Ok(a.mul(&[q, pi]));
    }
    Ok(a.approx(t))
}

/// Algebraic, trigonometric and exponential forms, with the steps.
pub fn forms(a: &mut Arena, id: Id, steps: &mut Vec<Step>) -> Result<(Cx, Id, Id), MathError> {
    let z = algebraic(a, id)?;
    let ze = z.expr(a);
    steps.push(Step::new("c.alg", vec![Arg::E(id), Arg::E(ze), Arg::E(z.re), Arg::E(z.im)]));
    let r = modulus(a, z);
    steps.push(Step::new("c.mod", vec![Arg::E(r)]));
    let th = argument(a, z)?;
    let (cr, ci) = {
        let (re_r, im_r) = (a.div(z.re, r), a.div(z.im, r));
        (tidy(a, re_r), tidy(a, im_r))
    };
    steps.push(Step::new("c.arg", vec![Arg::E(cr), Arg::E(ci), Arg::E(th)]));
    let i = a.i();
    let ith = a.mul(&[i, th]);
    let ex = a.fun(Fun::Exp, ith);
    steps.push(Step::new("c.forms", vec![Arg::E(r), Arg::E(th), Arg::E(r), Arg::E(ith)]));
    let _ = ex;
    Ok((z, r, th))
}

/// δ with δ² = d (d = p + iq): from x² - y² = p, 2xy = q, x² + y² = |d|.
pub fn sqrt_c(a: &mut Arena, d: Cx, steps: &mut Vec<Step>) -> Result<Cx, MathError> {
    let m = modulus(a, d);
    let two = a.int(2);
    let half = a.num(Rat::HALF);
    let xp = a.add(&[m, d.re]);
    let x2 = a.mul(&[half, xp]);
    let nre = a.neg(d.re);
    let yp = a.add(&[m, nre]);
    let y2 = a.mul(&[half, yp]);
    let (x2, y2) = (tidy(a, x2), tidy(a, y2));
    let x = a.sqrt(x2);
    let x = tidy(a, x);
    let mut y = a.sqrt(y2);
    y = tidy(a, y);
    // sign(y) = sign(q) when x > 0
    if a.eval(d.im, C::re(0.0)).re < 0.0 {
        y = a.neg(y);
    }
    let _ = two;
    let delta = Cx { re: x, im: y };
    let de = delta.expr(a);
    let dd = d.expr(a);
    steps.push(Step::new("c.sqrt", vec![Arg::E(dd), Arg::E(de)]));
    Ok(delta)
}

/// az² + bz + c = 0 with complex a, b, c.
pub fn quadratic(a: &mut Arena, ca: Cx, cb: Cx, cc: Cx, steps: &mut Vec<Step>) -> Result<Vec<Cx>, MathError> {
    // Δ = b² - 4ac
    let b2 = cb.mul(a, cb);
    let m4 = a.int(-4);
    let m4c = Cx::real(a, m4);
    let ac = ca.mul(a, cc);
    let t = m4c.mul(a, ac);
    let d = b2.add(a, t).tidy(a);
    let de = d.expr(a);
    steps.push(Step::new("s.delta", vec![Arg::E(de)]));
    let delta = sqrt_c(a, d, steps)?;
    let two = a.int(2);
    let two_c = Cx::real(a, two);
    let inv = two_c.mul(a, ca).inv(a)?;
    let m1 = a.int(-1);
    let m1c = Cx::real(a, m1);
    let mb = m1c.mul(a, cb);
    let md = m1c.mul(a, delta);
    let z1 = mb.add(a, md).mul(a, inv).tidy(a);
    let z2 = mb.add(a, delta).mul(a, inv).tidy(a);
    let (e1, e2) = (z1.expr(a), z2.expr(a));
    steps.push(Step::new("c.quad_roots", vec![Arg::E(e1), Arg::E(e2)]));
    if z1 == z2 { Ok(vec![z1]) } else { Ok(vec![z1, z2]) }
}

/// The n solutions of zⁿ = w: r^(1/n)·e^(i(θ + 2kπ)/n).
pub fn nth_roots(a: &mut Arena, n: u32, w: Id, steps: &mut Vec<Step>) -> Result<Vec<Id>, MathError> {
    let z = algebraic(a, w)?;
    let r = modulus(a, z);
    let th = argument(a, z)?;
    let inv_n = a.num(Rat::new(1, n as i128));
    let rn = a.pow(r, inv_n);
    let rn = tidy(a, rn);
    let mut out = Vec::new();
    for k in 0..n {
        let pi = a.pi();
        let kk = a.num(Rat::new(2 * k as i128, 1));
        let two_k_pi = a.mul(&[kk, pi]);
        let s = a.add(&[th, two_k_pi]);
        let ang = a.mul(&[inv_n, s]);
        let ang = tidy(a, ang);
        let (co, si) = (a.fun(Fun::Cos, ang), a.fun(Fun::Sin, ang));
        let i = a.i();
        let isi = a.mul(&[i, si]);
        let cs = a.add(&[co, isi]);
        let root = a.mul(&[rn, cs]);
        let root = algebraic(a, root).map(|c| c.expr(a)).unwrap_or(root);
        out.push(root);
    }
    steps.push(Step::new("c.nth", vec![Arg::R(Rat::int(n as i128)), Arg::E(w), Arg::E(rn), Arg::E(th), Arg::List(out.clone())]));
    Ok(out)
}

/// The nature of z ↦ az + b.
pub fn transformation(a: &mut Arena, ca: Cx, cb: Cx, steps: &mut Vec<Step>) -> Result<&'static str, MathError> {
    let av = ca.value(a);
    let one = a.int(1);
    let one_c = Cx::real(a, one);
    if (av.re - 1.0).abs() < 1e-12 && av.im.abs() < 1e-12 {
        let be = cb.expr(a);
        steps.push(Step::new("c.translation", vec![Arg::E(be)]));
        return Ok("translation");
    }
    // Fixed point ω = b/(1 - a)
    let m1 = a.int(-1);
    let m1c = Cx::real(a, m1);
    let ma = m1c.mul(a, ca);
    let den = one_c.add(a, ma);
    let dinv = den.inv(a)?;
    let w = cb.mul(a, dinv).tidy(a);
    let we = w.expr(a);
    let r = modulus(a, ca);
    if av.im.abs() < 1e-12 {
        let ae = ca.re;
        steps.push(Step::new("c.homothety", vec![Arg::E(we), Arg::E(ae)]));
        return Ok("homothety");
    }
    let th = argument(a, ca)?;
    if (a.eval(r, C::re(0.0)).re - 1.0).abs() < 1e-12 {
        steps.push(Step::new("c.rotation", vec![Arg::E(we), Arg::E(th)]));
        return Ok("rotation");
    }
    steps.push(Step::new("c.similarity", vec![Arg::E(we), Arg::E(r), Arg::E(th)]));
    Ok("similarity")
}

/// Coefficients (constant first) of a polynomial in z with complex coefficients.
pub fn cpoly(a: &mut Arena, id: Id) -> Option<Vec<Cx>> {
    let e = a.expand(id);
    let terms: Vec<Id> = match a.node(e) {
        Node::Add(..) => a.kids(e).to_vec(),
        _ => vec![e],
    };
    let mut out: Vec<Cx> = Vec::new();
    for t in terms {
        let fs: Vec<Id> = match a.node(t) {
            Node::Mul(..) => a.kids(t).to_vec(),
            _ => vec![t],
        };
        let (mut deg, mut coef) = (0usize, Vec::new());
        for f in fs {
            match a.node(f) {
                Node::X => deg += 1,
                Node::Pow(b, e) if a.node(b) == Node::X => deg += usize::try_from(a.as_num(e)?.num()).ok()?,
                _ if !a.has_x(f) => coef.push(f),
                _ => return None,
            }
        }
        let c = a.mul(&coef);
        let c = algebraic(a, c).ok()?;
        while out.len() <= deg {
            let z = a.int(0);
            out.push(Cx::real(a, z));
        }
        out[deg] = out[deg].add(a, c).tidy(a);
    }
    Some(out)
}

/// A root a + bi (a, b integers in [-6, 6]) of a complex polynomial, tried exactly.
pub fn obvious_root(a: &mut Arena, p: &[Cx]) -> Option<Cx> {
    let mut cands: Vec<(i128, i128)> = Vec::new();
    for r in 0..=6i128 {
        for re in -r..=r {
            for im in -r..=r {
                if re.abs().max(im.abs()) == r {
                    cands.push((re, im));
                }
            }
        }
    }
    for (re, im) in cands {
        let z = Cx { re: a.int(re), im: a.int(im) };
        // Horner, exactly.
        let zero = a.int(0);
        let mut acc = Cx { re: zero, im: zero };
        for c in p.iter().rev() {
            acc = acc.mul(a, z).add(a, *c).tidy(a);
        }
        if a.as_num(acc.re) == Some(Rat::ZERO) && a.as_num(acc.im) == Some(Rat::ZERO) {
            return Some(z);
        }
    }
    None
}

/// p(z) / (z - r) for a root r (synthetic division, complex coefficients).
pub fn divide_root(a: &mut Arena, p: &[Cx], r: Cx) -> Vec<Cx> {
    let zero = a.int(0);
    let mut q = vec![Cx { re: zero, im: zero }; p.len() - 1];
    let mut carry = Cx { re: zero, im: zero };
    for i in (1..p.len()).rev() {
        carry = carry.mul(a, r).add(a, p[i]).tidy(a);
        q[i - 1] = carry;
    }
    q
}

pub fn conj(a: &mut Arena, z: Cx) -> Cx {
    Cx { re: z.re, im: a.neg(z.im) }
}

/// The map taking A to A' and B to B': direct (z' = az + b) or indirect (z' = a·z̄ + b).
pub fn map_two_points(a: &mut Arena, za: Cx, za2: Cx, zb: Cx, zb2: Cx, indirect: bool, steps: &mut Vec<Step>) -> Result<&'static str, MathError> {
    let m1 = a.int(-1);
    let m1c = Cx::real(a, m1);
    let (sa, sb) = if indirect { (conj(a, za), conj(a, zb)) } else { (za, zb) };
    let nb2 = m1c.mul(a, zb2);
    let num = za2.add(a, nb2);
    let nsb = m1c.mul(a, sb);
    let den = sa.add(a, nsb);
    let inv = den.inv(a)?;
    let ca = num.mul(a, inv).tidy(a);
    let casa = ca.mul(a, sa);
    let ncasa = m1c.mul(a, casa);
    let cb = za2.add(a, ncasa).tidy(a);
    let (ae, be) = (ca.expr(a), cb.expr(a));
    let z = a.sym(if indirect { b'w' } else { b'z' });
    let az = a.mul(&[ae, z]);
    let rhs = a.add(&[az, be]);
    steps.push(Step::new(if indirect { "c.map_indirect" } else { "c.map_direct" }, vec![Arg::E(ae), Arg::E(be), Arg::E(rhs)]));
    if !indirect {
        return transformation(a, ca, cb, steps);
    }
    // z' = a·z̄ + b: |a| = 1 → reflection or glide reflection, else indirect similarity.
    let r = modulus(a, ca);
    let rv = a.eval(r, C::re(0.0)).re;
    if (rv - 1.0).abs() < 1e-12 {
        // Fixed points iff a·b̄ + b = 0.
        let bb = conj(a, cb);
        let t = ca.mul(a, bb).add(a, cb).tidy(a);
        let fixed = a.as_num(t.re) == Some(Rat::ZERO) && a.as_num(t.im) == Some(Rat::ZERO);
        steps.push(Step::new(if fixed { "c.reflection" } else { "c.glide" }, vec![]));
        return Ok(if fixed { "reflection" } else { "glide reflection" });
    }
    steps.push(Step::new("c.indirect_sim", vec![Arg::E(r)]));
    Ok("indirect similarity")
}
