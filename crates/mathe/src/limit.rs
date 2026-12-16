//! Limits, by dominant terms. Every point is brought back to u → +∞
//! (x → a⁺ becomes x = a + 1/u, x → -∞ becomes x = -u). Each subexpression then gets
//! its leading behaviour `c · e^(λ·u^m) · u^p · (ln u)^q`, which settles
//! comparative growth (eˣ ≫ xⁿ ≫ ln x) and indeterminate forms the bac way.

use crate::expr::{Arena, C, Fun, Id, Node};
use crate::rat::Rat;
use crate::steps::{Arg, Step};
use crate::MathError;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Point {
    PosInf,
    NegInf,
    /// `a`, from both sides.
    At(Id),
    Right(Id),
    Left(Id),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limit {
    Finite(Id),
    PosInf,
    NegInf,
    /// Oscillates, or left and right limits differ.
    None,
}

/// `c · e^(λ·u^m) · u^p · (ln u)^q`, as u → +∞.
#[derive(Clone, Copy, Debug)]
struct Asym {
    /// Exact constant, when known (always known when the limit is finite).
    c: Option<Id>,
    sign: i8,
    lam: f64,
    lam_id: Option<Id>,
    m: Rat,
    p: Rat,
    q: i64,
    /// Bounded and oscillating (sin u, cos u): no limit of its own.
    osc: bool,
}

#[derive(Clone, Copy, Debug)]
enum Lead {
    Zero,
    A(Asym),
}

/// Leading terms cancel: the caller must rewrite and try again.
struct Cancel;

type R<T> = Result<T, Cancel>;

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Tend {
    Inf,
    Zero,
    Const,
}

impl Asym {
    fn constant(a: &Arena, c: Id) -> Option<Asym> {
        let v = a.eval(c, C::re(0.0));
        if v.im.abs() > 1e-12 || !v.re.is_finite() || v.re == 0.0 {
            return None;
        }
        Some(Asym { c: Some(c), sign: if v.re > 0.0 { 1 } else { -1 }, lam: 0.0, lam_id: None, m: Rat::ZERO, p: Rat::ZERO, q: 0, osc: false })
    }

    fn tend(&self) -> Tend {
        if self.lam > 0.0 {
            Tend::Inf
        } else if self.lam < 0.0 {
            Tend::Zero
        } else if self.p != Rat::ZERO {
            if self.p.is_neg() { Tend::Zero } else { Tend::Inf }
        } else if self.q != 0 {
            if self.q < 0 { Tend::Zero } else { Tend::Inf }
        } else {
            Tend::Const
        }
    }

    fn growth_cmp(&self, o: &Asym) -> Ordering {
        let k = |x: &Asym| if x.lam > 0.0 { 1 } else if x.lam < 0.0 { -1 } else { 0 };
        let (ka, kb) = (k(self), k(o));
        if ka != kb {
            return ka.cmp(&kb);
        }
        let e = match ka {
            1 => self.m.cmp(&o.m).then(self.lam.total_cmp(&o.lam)),
            -1 => o.m.cmp(&self.m).then(o.lam.abs().total_cmp(&self.lam.abs())),
            _ => Ordering::Equal,
        };
        e.then(self.p.cmp(&o.p)).then(self.q.cmp(&o.q))
    }

    fn same_scale(&self, o: &Asym) -> bool {
        self.growth_cmp(o) == Ordering::Equal && (self.lam - o.lam).abs() < 1e-12
    }
}

struct Ctx<'a> {
    a: &'a mut Arena,
    /// Rewrites tried so far inside this computation (bounded, to stay finite).
    rewrites: u8,
}

impl Ctx<'_> {
    fn lead(&mut self, id: Id) -> Result<R<Lead>, MathError> {
        let a = &mut *self.a;
        Ok(Ok(match a.node(id) {
            Node::Num(r) if r.is_zero() => Lead::Zero,
            Node::Num(_) | Node::Pi => Lead::A(Asym::constant(a, id).ok_or(MathError::Unsupported)?),
            Node::Sym(_) | Node::I => return Err(MathError::Unsupported),
            Node::X => Lead::A(Asym { c: Some(a.int(1)), sign: 1, lam: 0.0, lam_id: None, m: Rat::ZERO, p: Rat::ONE, q: 0, osc: false }),
            Node::Add(..) => return self.lead_sum(id),
            Node::Mul(..) => {
                let ks = a.kids(id).to_vec();
                let mut acc: Option<Asym> = None;
                for k in ks {
                    match self.lead(k)? {
                        Err(c) => return Ok(Err(c)),
                        Ok(Lead::Zero) => return Ok(Ok(Lead::Zero)),
                        Ok(Lead::A(l)) => acc = Some(match acc { None => l, Some(x) => self.times(x, l) }),
                    }
                }
                Lead::A(acc.expect("a product has factors"))
            }
            Node::Pow(b, e) => match a.as_num(e) {
                Some(q) => match self.lead(b)? {
                    Err(c) => return Ok(Err(c)),
                    Ok(Lead::Zero) if q.is_neg() => return Err(MathError::DivZero),
                    Ok(Lead::Zero) => Lead::Zero,
                    Ok(Lead::A(l)) => Lead::A(self.power(l, q)?),
                },
                None => {
                    // b^e = e^(e·ln b)
                    let lb = a.fun(Fun::Ln, b);
                    let ex = a.mul(&[e, lb]);
                    let w = a.fun(Fun::Exp, ex);
                    return self.lead(w);
                }
            },
            Node::Fun(f, u) => return self.lead_fun(f, u),
        }))
    }

    fn times(&mut self, x: Asym, y: Asym) -> Asym {
        let c = match (x.c, y.c) {
            (Some(p), Some(q)) => Some(self.a.mul(&[p, q])),
            _ => None,
        };
        // e^(λ₁u^m₁)·e^(λ₂u^m₂): when the powers of u differ only the larger one counts,
        // and the constant is no longer exact.
        let (lam, lam_id, m, c) = if x.lam == 0.0 {
            (y.lam, y.lam_id, y.m, c)
        } else if y.lam == 0.0 {
            (x.lam, x.lam_id, x.m, c)
        } else if x.m == y.m {
            let li = match (x.lam_id, y.lam_id) {
                (Some(p), Some(q)) => Some(self.a.add(&[p, q])),
                _ => None,
            };
            (x.lam + y.lam, li, x.m, c)
        } else if x.m > y.m {
            (x.lam, x.lam_id, x.m, None)
        } else {
            (y.lam, y.lam_id, y.m, None)
        };
        let lam = if lam.abs() < 1e-12 { 0.0 } else { lam };
        let m = if lam == 0.0 { Rat::ZERO } else { m };
        Asym { c, sign: x.sign * y.sign, lam, lam_id, m, p: x.p + y.p, q: x.q + y.q, osc: x.osc || y.osc }
    }

    fn power(&mut self, l: Asym, k: Rat) -> Result<Asym, MathError> {
        if l.osc && k.is_neg() {
            return Err(MathError::Unsupported);
        }
        let odd = k.num() % 2 != 0;
        if l.sign < 0 && k.den() % 2 == 0 {
            return Err(MathError::Domain);
        }
        let qk = Rat::int(l.q as i128) * k;
        if !qk.is_int() {
            return Err(MathError::Unsupported);
        }
        let kn = self.a.num(k);
        let c = l.c.map(|c| self.a.pow(c, kn));
        let lam_id = l.lam_id.map(|li| self.a.mul(&[li, kn]));
        Ok(Asym {
            c,
            sign: if l.sign < 0 && odd { -1 } else { 1 },
            lam: l.lam * k.to_f64(),
            lam_id,
            m: l.m,
            p: l.p * k,
            q: qk.num() as i64,
            osc: l.osc,
        })
    }

    fn lead_sum(&mut self, id: Id) -> Result<R<Lead>, MathError> {
        let ks = self.a.kids(id).to_vec();
        let mut ls: Vec<Asym> = Vec::with_capacity(ks.len());
        for k in ks {
            match self.lead(k)? {
                Err(c) => return Ok(Err(c)),
                Ok(Lead::Zero) => {}
                Ok(Lead::A(l)) => ls.push(l),
            }
        }
        if ls.is_empty() {
            return Ok(Ok(Lead::Zero));
        }
        // Oscillating bounded terms only matter when nothing else dominates them.
        let top = ls.iter().copied().max_by(|x, y| x.growth_cmp(y)).expect("non-empty");
        let dom: Vec<Asym> = ls.iter().copied().filter(|l| l.same_scale(&top)).collect();
        if dom.iter().any(|l| l.osc) {
            return Ok(Ok(Lead::A(Asym { c: None, ..top })));
        }
        if dom.len() == 1 {
            return Ok(Ok(Lead::A(top)));
        }
        // Several terms at the same scale: add their constants.
        if dom.iter().all(|l| l.c.is_some()) {
            let cs: Vec<Id> = dom.iter().map(|l| l.c.unwrap()).collect();
            let c = self.a.add(&cs);
            let c = self.a.collect(c);
            return match Asym::constant(self.a, c) {
                Some(k) => Ok(Ok(Lead::A(Asym { c: Some(c), sign: k.sign, ..top }))),
                None => self.rewrite_sum(id),
            };
        }
        if dom.iter().all(|l| l.sign == top.sign) {
            return Ok(Ok(Lead::A(Asym { c: None, ..top })));
        }
        self.rewrite_sum(id)
    }

    /// The dominant terms of a sum cancel: expand, then put over one denominator, then
    /// try the conjugate or merge logarithms, and look again.
    fn rewrite_sum(&mut self, id: Id) -> Result<R<Lead>, MathError> {
        if self.rewrites >= 6 {
            return Ok(Err(Cancel));
        }
        self.rewrites += 1;
        let e = self.a.expand(id);
        let t = self.a.together(e);
        let ty = self.taylor(id)?;
        let ty = self.a.expand(ty);
        let mut cands = vec![e, t, ty];
        if let Some(c) = conjugate(self.a, id) {
            cands.push(c);
        }
        if let Some(l) = merge_logs(self.a, id) {
            cands.push(l);
        }
        for c in cands {
            if c != id
                && let Ok(l) = self.lead(c)?
            {
                return Ok(Ok(l));
            }
        }
        Ok(Err(Cancel))
    }

    /// Replaces functions of a vanishing argument by their Taylor expansion (order 3):
    /// e^v → 1 + v + v²/2 + v³/6, sin v → v - v³/6, ln(1 + ε) → ε - ε²/2 + ε³/3…
    fn taylor(&mut self, id: Id) -> Result<Id, MathError> {
        let a = &mut *self.a;
        Ok(match a.node(id) {
            Node::Add(..) | Node::Mul(..) => {
                let ks = a.kids(id).to_vec();
                let is_add = matches!(a.node(id), Node::Add(..));
                let mut v = Vec::with_capacity(ks.len());
                for k in ks {
                    v.push(self.taylor(k)?);
                }
                if is_add { self.a.add(&v) } else { self.a.mul(&v) }
            }
            Node::Fun(f, v) => {
                let tv = self.taylor(v)?;
                let vanishing = matches!(self.lead(v)?, Ok(Lead::Zero)) || matches!(self.lead(v)?, Ok(Lead::A(l)) if l.tend() == Tend::Zero);
                let a = &mut *self.a;
                let pw = |a: &mut Arena, b: Id, k: i128| {
                    let kn = a.int(k);
                    a.pow(b, kn)
                };
                let term = |a: &mut Arena, c: Rat, b: Id| {
                    let cn = a.num(c);
                    a.mul(&[cn, b])
                };
                match f {
                    Fun::Exp | Fun::Sin | Fun::Cos | Fun::Tan if vanishing => {
                        let (v2, v3) = (pw(a, tv, 2), pw(a, tv, 3));
                        let one = a.int(1);
                        let ts = match f {
                            Fun::Exp => vec![one, tv, term(a, Rat::HALF, v2), term(a, Rat::new(1, 6), v3)],
                            Fun::Sin => vec![tv, term(a, Rat::new(-1, 6), v3)],
                            Fun::Tan => vec![tv, term(a, Rat::new(1, 3), v3)],
                            _ => vec![one, term(a, Rat::new(-1, 2), v2)],
                        };
                        a.add(&ts)
                    }
                    Fun::Ln => {
                        let one = a.int(1);
                        let eps = a.sub(tv, one);
                        let eps = a.expand(eps);
                        let small = matches!(self.lead(eps)?, Ok(Lead::Zero)) || matches!(self.lead(eps)?, Ok(Lead::A(l)) if l.tend() == Tend::Zero);
                        let a = &mut *self.a;
                        if small {
                            let (e2, e3) = (pw(a, eps, 2), pw(a, eps, 3));
                            let ts = [eps, term(a, Rat::new(-1, 2), e2), term(a, Rat::new(1, 3), e3)];
                            a.add(&ts)
                        } else {
                            a.fun(Fun::Ln, tv)
                        }
                    }
                    _ => a.fun(f, tv),
                }
            }
            Node::Pow(b, e) => {
                let tb = self.taylor(b)?;
                let a = &mut *self.a;
                match a.as_num(e) {
                    // (1 + ε)^k → 1 + kε + k(k-1)/2·ε² when k is not an integer.
                    Some(k) if !k.is_int() => {
                        let one = a.int(1);
                        let eps = a.sub(tb, one);
                        let eps = a.expand(eps);
                        let small = matches!(self.lead(eps)?, Ok(Lead::A(l)) if l.tend() == Tend::Zero);
                        let a = &mut *self.a;
                        if small {
                            let e2 = { let two = a.int(2); a.pow(eps, two) };
                            let k1 = a.num(k);
                            let t1 = a.mul(&[k1, eps]);
                            let k2 = a.num(k * (k - Rat::ONE) * Rat::HALF);
                            let t2 = a.mul(&[k2, e2]);
                            let one = a.int(1);
                            a.add(&[one, t1, t2])
                        } else {
                            a.pow(tb, e)
                        }
                    }
                    _ => a.pow(tb, e),
                }
            }
            _ => id,
        })
    }

    fn lead_fun(&mut self, f: Fun, u: Id) -> Result<R<Lead>, MathError> {
        let lu = match self.lead(u)? {
            Err(c) => return Ok(Err(c)),
            Ok(l) => l,
        };
        let a = &mut *self.a;
        let konst = |a: &mut Arena, v: Id| -> Result<R<Lead>, MathError> {
            if a.as_num(v) == Some(Rat::ZERO) {
                return Ok(Ok(Lead::Zero));
            }
            Ok(Ok(Lead::A(Asym::constant(a, v).ok_or(MathError::Unsupported)?)))
        };
        let l = match lu {
            Lead::Zero => {
                let z = a.int(0);
                let v = a.fun(f, z);
                return konst(a, v);
            }
            Lead::A(l) => l,
        };
        if l.osc {
            return match f {
                Fun::Exp | Fun::Sin | Fun::Cos | Fun::Abs if l.tend() != Tend::Inf => {
                    let one = a.int(1);
                    Ok(Ok(Lead::A(Asym { c: None, sign: 1, osc: true, ..Asym::constant(a, one).unwrap() })))
                }
                _ => Err(MathError::Unsupported),
            };
        }
        match (f, l.tend()) {
            (_, Tend::Const) => {
                let c = l.c.ok_or(MathError::Unsupported)?;
                if f == Fun::Ln && a.as_num(c) == Some(Rat::ONE) {
                    // ln(1 + ε) ~ ε
                    let one = a.int(1);
                    let eps = a.sub(u, one);
                    let eps = a.expand(eps);
                    return self.lead(eps);
                }
                if f == Fun::Ln && l.sign < 0 {
                    return Err(MathError::Domain);
                }
                let v = a.fun(f, c);
                konst(a, v)
            }
            (Fun::Exp, Tend::Zero) | (Fun::Cos, Tend::Zero) => {
                let one = a.int(1);
                konst(a, one)
            }
            (Fun::Sin | Fun::Tan, Tend::Zero) => Ok(Ok(Lead::A(l))),
            (Fun::Abs, _) => Ok(Ok(Lead::A(Asym { c: l.c.map(|c| a.fun(Fun::Abs, c)), sign: 1, ..l }))),
            (Fun::Sin | Fun::Cos, Tend::Inf) => {
                let one = a.int(1);
                Ok(Ok(Lead::A(Asym { c: None, sign: 1, osc: true, ..Asym::constant(a, one).unwrap() })))
            }
            (Fun::Tan, Tend::Inf) => Err(MathError::Unsupported),
            (Fun::Ln, _) => {
                if l.sign < 0 {
                    return Err(MathError::Domain);
                }
                // ln(c·e^(λu^m)·u^p·(ln u)^q) = λu^m + p·ln u + …: keep the largest.
                if l.lam != 0.0 {
                    let c = l.lam_id;
                    Ok(Ok(Lead::A(Asym { c, sign: if l.lam > 0.0 { 1 } else { -1 }, lam: 0.0, lam_id: None, m: Rat::ZERO, p: l.m, q: 0, osc: false })))
                } else if l.p != Rat::ZERO {
                    let c = a.num(l.p);
                    Ok(Ok(Lead::A(Asym { c: Some(c), sign: if l.p.is_neg() { -1 } else { 1 }, lam: 0.0, lam_id: None, m: Rat::ZERO, p: Rat::ZERO, q: 1, osc: false })))
                } else {
                    Err(MathError::Unsupported)
                }
            }
            (Fun::Exp, Tend::Inf) => self.lead_exp_inf(u),
        }
    }

    /// e^u with u → ±∞: e^(Σ tᵢ) = Π e^(tᵢ), each term giving an exponential scale,
    /// a power of u (from k·ln u) or a constant.
    fn lead_exp_inf(&mut self, u: Id) -> Result<R<Lead>, MathError> {
        let terms: Vec<Id> = match self.a.node(u) {
            Node::Add(..) => self.a.kids(u).to_vec(),
            _ => vec![u],
        };
        let mut acc: Option<Asym> = None;
        for t in terms {
            let piece = self.exp_term(t)?;
            let piece = match piece {
                Err(c) => return Ok(Err(c)),
                Ok(p) => p,
            };
            acc = Some(match acc { None => piece, Some(x) => self.times(x, piece) });
        }
        Ok(Ok(Lead::A(acc.expect("a sum has terms"))))
    }

    fn exp_term(&mut self, t: Id) -> Result<R<Asym>, MathError> {
        let (k, rest) = self.a.split_coeff(t);
        // k·ln(g) → g^k
        if let Node::Fun(Fun::Ln, g) = self.a.node(rest) {
            return Ok(match self.lead(g)? {
                Err(c) => Err(c),
                Ok(Lead::Zero) => return Err(MathError::Domain),
                Ok(Lead::A(l)) => Ok(self.power(l, k)?),
            });
        }
        let lt = match self.lead(t)? {
            Err(c) => return Ok(Err(c)),
            Ok(Lead::Zero) => {
                let one = self.a.int(1);
                return Ok(Ok(Asym::constant(self.a, one).unwrap()));
            }
            Ok(Lead::A(l)) => l,
        };
        match lt.tend() {
            Tend::Zero => {
                let one = self.a.int(1);
                Ok(Ok(Asym::constant(self.a, one).unwrap()))
            }
            Tend::Const => {
                let c = lt.c.ok_or(MathError::Unsupported)?;
                let v = self.a.fun(Fun::Exp, c);
                Ok(Ok(Asym::constant(self.a, v).unwrap()))
            }
            Tend::Inf if lt.lam == 0.0 && lt.q == 0 && !lt.osc => {
                // e^(c·u^p): exact only when the term is exactly c·u^p.
                let c = lt.c.ok_or(MathError::Unsupported)?;
                let cv = self.a.eval(c, C::re(0.0)).re;
                let exact = self.a.monomial_degree(t).is_some();
                let one = self.a.int(1);
                Ok(Ok(Asym {
                    c: if exact { Some(one) } else { None },
                    sign: 1,
                    lam: cv,
                    lam_id: Some(c),
                    m: lt.p,
                    p: Rat::ZERO,
                    q: 0,
                    osc: false,
                }))
            }
            Tend::Inf => Err(MathError::Unsupported),
        }
    }
}

/// The leading behaviour of `g` as u → +∞, rewriting on cancellations:
/// expand, then one fraction, then the conjugate for square roots.
fn lead_with_rewrites(a: &mut Arena, g: Id) -> Result<(Lead, Id), MathError> {
    let mut cands = vec![g];
    let e = a.expand(g);
    cands.push(e);
    cands.push(a.together(e));
    if let Some(c) = conjugate(a, g) {
        cands.push(c);
    }
    if let Some(l) = merge_logs(a, g) {
        cands.push(l);
    }
    for c in cands {
        if let Ok(l) = (Ctx { a, rewrites: 0 }).lead(c)? {
            return Ok((l, c));
        }
    }
    Err(MathError::Unsupported)
}

/// `A - B` with a square root → `(A² - B²)/(A + B)`.
fn conjugate(a: &mut Arena, g: Id) -> Option<Id> {
    let ks = match a.node(g) {
        Node::Add(..) => a.kids(g).to_vec(),
        _ => return None,
    };
    if ks.len() != 2 || !ks.iter().any(|&k| has_sqrt(a, k)) {
        return None;
    }
    let (p, q) = (ks[0], ks[1]);
    let two = a.int(2);
    let (p2, q2) = (a.pow(p, two), a.pow(q, two));
    let num = a.sub(p2, q2);
    let num = a.expand(num);
    let den = a.sub(p, q);
    Some(a.div(num, den))
}

fn has_sqrt(a: &Arena, id: Id) -> bool {
    match a.node(id) {
        Node::Pow(_, e) if a.as_num(e).is_some_and(|q| !q.is_int()) => true,
        Node::Add(..) | Node::Mul(..) => a.kids(id).iter().any(|&k| has_sqrt(a, k)),
        _ => false,
    }
}

/// `ln A - ln B` → `ln(A/B)`.
fn merge_logs(a: &mut Arena, g: Id) -> Option<Id> {
    let ks = match a.node(g) {
        Node::Add(..) => a.kids(g).to_vec(),
        _ => return None,
    };
    let (mut inside, mut rest) = (Vec::new(), Vec::new());
    for k in ks {
        let (c, r) = a.split_coeff(k);
        match a.node(r) {
            Node::Fun(Fun::Ln, u) if c.is_int() => {
                let cn = a.num(c);
                inside.push(a.pow(u, cn));
            }
            _ => rest.push(k),
        }
    }
    if inside.len() < 2 {
        return None;
    }
    let prod = a.mul(&inside);
    let prod = a.together(prod);
    rest.push(a.fun(Fun::Ln, prod));
    Some(a.add(&rest))
}

/// The limit of `f` (in the unknown x) at `pt`, with the steps of the reasoning.
pub fn limit(a: &mut Arena, f: Id, pt: Point, steps: &mut Vec<Step>) -> Result<Limit, MathError> {
    if let Point::At(p) = pt {
        let r = limit_side(a, f, Point::Right(p), &mut Vec::new())?;
        let l = limit_side(a, f, Point::Left(p), &mut Vec::new())?;
        if r != l {
            let (rl, ll) = (limit_arg(r), limit_arg(l));
            steps.push(Step::new("l.sides", vec![Arg::E(p), ll, rl]));
            return Ok(Limit::None);
        }
        let mut st = Vec::new();
        let res = limit_side(a, f, Point::Right(p), &mut st)?;
        // Same limit on both sides: show the point without a side.
        for mut s in st {
            for arg in &mut s.args {
                if *arg == Arg::Side(p, '+') {
                    *arg = Arg::E(p);
                }
            }
            steps.push(s);
        }
        return Ok(res);
    }
    limit_side(a, f, pt, steps)
}

pub fn limit_arg(l: Limit) -> Arg {
    match l {
        Limit::Finite(v) => Arg::E(v),
        Limit::PosInf => Arg::T("+∞"),
        Limit::NegInf => Arg::T("-∞"),
        Limit::None => Arg::T("∄"),
    }
}

fn limit_side(a: &mut Arena, f: Id, pt: Point, steps: &mut Vec<Step>) -> Result<Limit, MathError> {
    let x = a.x();
    let m1 = a.int(-1);
    let inv = a.pow(x, m1);
    let g = match pt {
        Point::PosInf => f,
        Point::NegInf => {
            let nx = a.neg(x);
            a.subst(f, nx)
        }
        Point::Right(p) => {
            let by = a.add(&[p, inv]);
            a.subst(f, by)
        }
        Point::Left(p) => {
            let ni = a.neg(inv);
            let by = a.add(&[p, ni]);
            a.subst(f, by)
        }
        Point::At(_) => unreachable!("split into sides"),
    };
    // Direct substitution when f is defined and continuous there.
    if let Point::Right(p) | Point::Left(p) = pt
        && let Some(v) = direct_value(a, f, p)
    {
        steps.push(Step::new("l.direct", vec![Arg::E(v)]));
        return Ok(Limit::Finite(v));
    }
    let (l, _) = lead_with_rewrites(a, g)?;
    let res = match l {
        Lead::Zero => Limit::Finite(a.int(0)),
        Lead::A(l) => match l.tend() {
            _ if l.osc && l.tend() != Tend::Zero => Limit::None,
            Tend::Zero => Limit::Finite(a.int(0)),
            Tend::Inf => {
                if l.sign > 0 { Limit::PosInf } else { Limit::NegInf }
            }
            Tend::Const => Limit::Finite(l.c.ok_or(MathError::Unsupported)?),
        },
    };
    explain(a, f, pt, res, steps)?;
    Ok(res)
}

/// f(p), when every piece of f is defined and continuous at p.
fn direct_value(a: &mut Arena, f: Id, p: Id) -> Option<Id> {
    let pv = a.eval(p, C::re(0.0));
    let n = a.eval(f, pv);
    if !(n.re.is_finite() && n.im.abs() < 1e-12) || has_singular(a, f, pv) {
        return None;
    }
    let v = a.subst(f, p);
    Some(a.rationalize(v))
}

/// Whether some denominator vanishes or some ln / √ argument reaches 0 at p
/// (checked numerically, so nothing is divided by zero).
fn has_singular(a: &Arena, f: Id, p: C) -> bool {
    let at = |u: Id| a.eval(u, p).abs() < 1e-12;
    match a.node(f) {
        Node::Pow(b, e) => {
            let neg_or_frac = a.as_num(e).is_none_or(|q| q.is_neg() || !q.is_int());
            (neg_or_frac && at(b)) || has_singular(a, b, p) || has_singular(a, e, p)
        }
        Node::Fun(Fun::Ln, u) => at(u) || has_singular(a, u, p),
        Node::Fun(_, u) => has_singular(a, u, p),
        Node::Add(..) | Node::Mul(..) => a.kids(f).iter().any(|&k| has_singular(a, k, p)),
        _ => false,
    }
}

/// The bac explanation: the limits of the parts, the indeterminate form if any, how it
/// is lifted.
fn explain(a: &mut Arena, f: Id, pt: Point, res: Limit, steps: &mut Vec<Step>) -> Result<(), MathError> {
    let parts: Vec<Id> = match a.node(f) {
        Node::Add(..) => a.kids(f).to_vec(),
        Node::Mul(..) => {
            let (n, d) = a.num_den(f);
            if a.as_num(d) == Some(Rat::ONE) { a.kids(f).to_vec() } else { vec![n, d] }
        }
        _ => vec![],
    };
    let mut lims = Vec::new();
    for &p in &parts {
        let l = limit_side(a, p, pt, &mut Vec::new()).unwrap_or(Limit::None);
        lims.push(l);
    }
    let form = if parts.len() >= 2 {
        let inf = |l: &Limit| matches!(l, Limit::PosInf | Limit::NegInf);
        let zero = |a: &Arena, l: &Limit| matches!(l, Limit::Finite(v) if a.as_num(*v) == Some(Rat::ZERO));
        match a.node(f) {
            Node::Add(..) if lims.contains(&Limit::PosInf) && lims.contains(&Limit::NegInf) => Some("∞ - ∞"),
            Node::Mul(..) if parts.len() == 2 && a.num_den(f).1 != a.int(1) => {
                if inf(&lims[0]) && inf(&lims[1]) {
                    Some("∞/∞")
                } else if zero(a, &lims[0]) && zero(a, &lims[1]) {
                    Some("0/0")
                } else {
                    None
                }
            }
            Node::Mul(..) if lims.iter().any(inf) && lims.iter().any(|l| zero(a, l)) => Some("0 × ∞"),
            _ => None,
        }
    } else {
        None
    };
    for (&p, &l) in parts.iter().zip(&lims) {
        if l != Limit::None && a.has_x(p) {
            let la = limit_arg(l);
            steps.push(Step::new("l.part", vec![Arg::P(p), point_arg(pt), la]));
        }
    }
    let la = limit_arg(res);
    match form {
        Some(fi) => {
            steps.push(Step::new("l.fi", vec![Arg::T(fi)]));
            let (how, args) = technique(a, f, pt);
            steps.push(Step::new(how, args));
        }
        None if !parts.is_empty() => {
            let key = match a.node(f) {
                Node::Add(..) => "l.by_sum",
                _ => "l.by_product",
            };
            steps.push(Step::new(key, vec![]));
        }
        None => steps.push(Step::new("l.compose", vec![])),
    }
    let pa = point_arg(pt);
    steps.push(Step::new("l.result", vec![Arg::E(f), pa, la]));
    Ok(())
}

/// Which bac technique lifts the indeterminate form, with what it gives.
fn technique(a: &mut Arena, f: Id, pt: Point) -> (&'static str, Vec<Arg>) {
    let (n, d) = a.num_den(f);
    let (pn, pd) = (a.to_poly(n), a.to_poly(d));
    match (pt, pn, pd) {
        (Point::PosInf | Point::NegInf, Some(pn), Some(pd)) => {
            // Quotient of the terms of highest degree.
            let x = a.x();
            let lt = |a: &mut Arena, p: &[Rat]| {
                let c = a.num(*p.last().unwrap());
                let k = a.int(p.len() as i128 - 1);
                let xk = a.pow(x, k);
                a.mul(&[c, xk])
            };
            let (tn, td) = (lt(a, &pn), lt(a, &pd));
            let q = a.div(tn, td);
            let q2 = q;
            if a.as_num(td) == Some(Rat::ONE) {
                return ("l.t_highest_poly", vec![Arg::E(tn)]);
            }
            ("l.t_highest", vec![Arg::E(tn), Arg::E(td), Arg::E(q2)])
        }
        (Point::Right(p) | Point::Left(p) | Point::At(p), Some(mut pn), Some(mut pd)) if a.as_num(p).is_some() => {
            // Divide both by (x - a) while both vanish at a.
            let r = a.as_num(p).unwrap();
            let root = |q: &[Rat]| q.iter().rev().fold(Rat::ZERO, |acc, &c| acc * r + c).is_zero();
            while pn.len() > 1 && pd.len() > 1 && root(&pn) && root(&pd) {
                pn = divide_root(&pn, r);
                pd = divide_root(&pd, r);
            }
            let (en, ed) = (a.from_poly(&pn), a.from_poly(&pd));
            let g = a.div(en, ed);
            let x = a.x();
            let nr = a.num(-r);
            let lin = a.add(&[x, nr]);
            ("l.t_factor", vec![Arg::P(lin), Arg::E(g)])
        }
        (Point::PosInf | Point::NegInf, _, _) if has_sqrt(a, f) => ("l.t_conjugate", vec![]),
        (Point::PosInf | Point::NegInf, _, _) => ("l.t_growth", vec![]),
        _ if has_sqrt(a, f) => ("l.t_conjugate", vec![]),
        _ => ("l.t_usual", vec![]),
    }
}

/// p(x) / (x - r) when r is a root (synthetic division).
fn divide_root(p: &[Rat], r: Rat) -> Vec<Rat> {
    let mut q = vec![Rat::ZERO; p.len() - 1];
    let mut carry = Rat::ZERO;
    for i in (1..p.len()).rev() {
        carry = p[i] + carry * r;
        q[i - 1] = carry;
    }
    q
}

pub fn point_arg(pt: Point) -> Arg {
    match pt {
        Point::PosInf => Arg::T("+∞"),
        Point::NegInf => Arg::T("-∞"),
        Point::At(p) => Arg::E(p),
        Point::Right(p) => Arg::Side(p, '+'),
        Point::Left(p) => Arg::Side(p, '-'),
    }
}

/// Numeric check: f approaches the limit along the way to the point.
pub fn check(a: &Arena, f: Id, pt: Point, l: Limit) -> bool {
    let xs: Vec<f64> = match pt {
        Point::PosInf => (0..21).map(|k| 10.0 * 2f64.powi(k)).collect(),
        Point::NegInf => (0..21).map(|k| -10.0 * 2f64.powi(k)).collect(),
        Point::Right(p) | Point::Left(p) | Point::At(p) => {
            let p = a.eval(p, C::re(0.0)).re;
            let s = if matches!(pt, Point::Left(_)) { -1.0 } else { 1.0 };
            (1..40).map(|k| p + s * 0.5f64.powi(k)).collect()
        }
    };
    let vals: Vec<f64> = xs
        .iter()
        .map(|&x| a.eval(f, C::re(x)))
        .filter(|v| v.re.is_finite() && v.im.abs() < 1e-9 * (1.0 + v.re.abs()))
        .map(|v| v.re)
        .collect();
    if vals.len() < 3 {
        return false;
    }
    let vals: &[f64] = if matches!(l, Limit::Finite(_)) { &vals } else { &vals[vals.len().saturating_sub(5)..] };
    let last = vals[vals.len() - 1];
    match l {
        Limit::Finite(v) => {
            let t = a.eval(v, C::re(0.0)).re;
            // The closest probe, since floating point cancels badly very near the point.
            let best = vals.iter().map(|y| (y - t).abs()).fold(f64::INFINITY, f64::min);
            best < 1e-3 * (1.0 + t.abs())
        }
        Limit::PosInf => last > 10.0 && vals.windows(2).rev().take(2).all(|w| w[1] > w[0]),
        Limit::NegInf => last < -10.0 && vals.windows(2).rev().take(2).all(|w| w[1] < w[0]),
        Limit::None => true,
    }
}
