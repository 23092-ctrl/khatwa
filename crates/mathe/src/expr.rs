//! Expressions in one arena, hash-consed: equal subtrees share one `Id`, so
//! "same term" is an integer comparison. Nodes never own heap memory; the children
//! of sums and products live in one shared `kids` vector.
//!
//! The constructors (`add`, `mul`, `pow`, `fun`) simplify as they build, so every
//! `Id` is already in canonical form.

use crate::rat::{Rat, sqrt_split};
use std::collections::HashMap;

pub type Id = u32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fun {
    Exp,
    Ln,
    Sin,
    Cos,
    Tan,
    Abs,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Node {
    Num(Rat),
    /// The unknown of the problem (printed as `Arena::var`: x, z, n, t…).
    X,
    /// Another letter, treated as a constant: a parameter `m`, a coordinate `y`…
    Sym(u8),
    Pi,
    /// Imaginary unit.
    I,
    /// Children are `kids[start..start + len]`.
    Add(u32, u32),
    Mul(u32, u32),
    Pow(Id, Id),
    Fun(Fun, Id),
}

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Leaf(Node),
    Add(Box<[Id]>),
    Mul(Box<[Id]>),
}

pub struct Arena {
    /// How the unknown is written.
    pub var: char,
    /// Numbers that are decimal approximations (printed with `≈`).
    pub approx: Vec<Id>,
    nodes: Vec<Node>,
    kids: Vec<Id>,
    map: HashMap<Key, Id>,
}

impl Default for Arena {
    fn default() -> Self {
        Self::new()
    }
}

impl Arena {
    pub fn new() -> Arena {
        Arena { var: 'x', approx: Vec::new(), nodes: Vec::with_capacity(256), kids: Vec::with_capacity(512), map: HashMap::new() }
    }

    pub fn node(&self, id: Id) -> Node {
        self.nodes[id as usize]
    }

    /// Terms of a sum or factors of a product; empty for other nodes.
    pub fn kids(&self, id: Id) -> &[Id] {
        match self.node(id) {
            Node::Add(s, l) | Node::Mul(s, l) => &self.kids[s as usize..(s + l) as usize],
            _ => &[],
        }
    }

    fn intern(&mut self, key: Key) -> Id {
        if let Some(&id) = self.map.get(&key) {
            return id;
        }
        let node = match &key {
            Key::Leaf(n) => *n,
            Key::Add(ks) | Key::Mul(ks) => {
                let start = self.kids.len() as u32;
                self.kids.extend_from_slice(ks);
                if matches!(key, Key::Add(_)) { Node::Add(start, ks.len() as u32) } else { Node::Mul(start, ks.len() as u32) }
            }
        };
        let id = self.nodes.len() as Id;
        self.nodes.push(node);
        self.map.insert(key, id);
        id
    }

    pub fn num(&mut self, r: Rat) -> Id {
        self.intern(Key::Leaf(Node::Num(r)))
    }
    pub fn int(&mut self, n: i128) -> Id {
        self.num(Rat::int(n))
    }
    pub fn x(&mut self) -> Id {
        self.intern(Key::Leaf(Node::X))
    }
    pub fn i(&mut self) -> Id {
        self.intern(Key::Leaf(Node::I))
    }
    /// A decimal approximation of `v` (4 decimals), marked as approximate.
    pub fn approx(&mut self, v: f64) -> Id {
        let r = Rat::new((v * 10_000.0).round() as i128, 10_000);
        let id = self.num(r);
        if !self.approx.contains(&id) {
            self.approx.push(id);
        }
        id
    }

    pub fn pi(&mut self) -> Id {
        self.intern(Key::Leaf(Node::Pi))
    }
    pub fn sym(&mut self, c: u8) -> Id {
        self.intern(Key::Leaf(Node::Sym(c)))
    }

    /// A new arena whose unknown is written `var`.
    pub fn with_var(var: char) -> Arena {
        Arena { var, ..Arena::new() }
    }

    pub fn as_num(&self, id: Id) -> Option<Rat> {
        match self.node(id) {
            Node::Num(r) => Some(r),
            _ => None,
        }
    }

    /// Whether a letter other than the variable appears (a parameter like a, k, y).
    pub fn has_sym(&self, id: Id) -> bool {
        match self.node(id) {
            Node::Sym(_) => true,
            Node::X | Node::Num(_) | Node::I | Node::Pi => false,
            Node::Add(..) | Node::Mul(..) => self.kids(id).iter().any(|&k| self.has_sym(k)),
            Node::Pow(b, e) => self.has_sym(b) || self.has_sym(e),
            Node::Fun(_, u) => self.has_sym(u),
        }
    }

    pub fn has_x(&self, id: Id) -> bool {
        match self.node(id) {
            Node::X => true,
            Node::Num(_) | Node::I | Node::Pi | Node::Sym(_) => false,
            Node::Add(..) | Node::Mul(..) => self.kids(id).iter().any(|&k| self.has_x(k)),
            Node::Pow(b, e) => self.has_x(b) || self.has_x(e),
            Node::Fun(_, u) => self.has_x(u),
        }
    }

    // ---- sums -------------------------------------------------------------------------

    pub fn add(&mut self, terms: &[Id]) -> Id {
        let mut flat = Vec::with_capacity(terms.len());
        for &t in terms {
            match self.node(t) {
                Node::Add(..) => flat.extend_from_slice(self.kids(t)),
                _ => flat.push(t),
            }
        }
        let mut c = Rat::ZERO;
        let mut groups: Vec<(Id, Rat)> = Vec::with_capacity(flat.len());
        for t in flat {
            if let Node::Num(r) = self.node(t) {
                c = c + r;
                continue;
            }
            let (k, rest) = self.split_coeff(t);
            match groups.iter_mut().find(|g| g.0 == rest) {
                Some(g) => g.1 = g.1 + k,
                None => groups.push((rest, k)),
            }
        }
        let mut out: Vec<Id> = Vec::with_capacity(groups.len() + 1);
        for (rest, k) in groups {
            if !k.is_zero() {
                let n = self.num(k);
                out.push(self.mul(&[n, rest]));
            }
        }
        if !c.is_zero() {
            out.push(self.num(c));
        }
        out.sort_by_key(|&t| self.add_key(t));
        match out.len() {
            0 => self.num(Rat::ZERO),
            1 => out[0],
            _ => self.intern(Key::Add(out.into())),
        }
    }

    pub fn sub(&mut self, a: Id, b: Id) -> Id {
        let nb = self.neg(b);
        self.add(&[a, nb])
    }

    pub fn neg(&mut self, a: Id) -> Id {
        let m = self.num(Rat::MINUS_ONE);
        self.mul(&[m, a])
    }

    /// `t = k · rest` with `k` the numeric coefficient.
    pub fn split_coeff(&mut self, t: Id) -> (Rat, Id) {
        if let Node::Mul(..) = self.node(t) {
            let ks = self.kids(t);
            if let Node::Num(k) = self.node(ks[0]) {
                let rest: Vec<Id> = ks[1..].to_vec();
                let r = if rest.len() == 1 { rest[0] } else { self.intern(Key::Mul(rest.into())) };
                return (k, r);
            }
        }
        (Rat::ONE, t)
    }

    /// Order inside a sum: terms in x by decreasing degree, then the rational
    /// constant, then other constants (√5, 2i): `x² - 3x + 1`, `-3 - √5`, `1 + 2i`.
    fn add_key(&self, t: Id) -> (u8, Rat, Id) {
        if let Node::Num(_) = self.node(t) {
            return (2, Rat::ZERO, 0);
        }
        if !self.has_x(t) {
            // A power of another letter (X² - 3X + 2 after a substitution) sorts like x.
            if let Some(d) = self.letter_degree(t) {
                return (1, -d, 0);
            }
            return (3, Rat::ZERO, t);
        }
        match self.monomial_degree(t) {
            Some(d) => (1, -d, 0),
            None => (0, Rat::ZERO, t),
        }
    }

    /// `n` if `t = k·Lⁿ` for a letter L other than the unknown.
    fn letter_degree(&self, t: Id) -> Option<Rat> {
        match self.node(t) {
            Node::Sym(_) => Some(Rat::ONE),
            Node::Pow(b, e) if matches!(self.node(b), Node::Sym(_)) => self.as_num(e),
            Node::Mul(..) => match self.kids(t) {
                [k, m] if self.as_num(*k).is_some() => self.letter_degree(*m),
                _ => None,
            },
            _ => None,
        }
    }

    /// `n` if `t = k·xⁿ`.
    pub fn monomial_degree(&self, t: Id) -> Option<Rat> {
        match self.node(t) {
            Node::X => Some(Rat::ONE),
            Node::Pow(b, e) if self.node(b) == Node::X => self.as_num(e),
            Node::Mul(..) => match self.kids(t) {
                [k, m] if self.as_num(*k).is_some() => self.monomial_degree(*m),
                _ => None,
            },
            _ => None,
        }
    }

    // ---- products ---------------------------------------------------------------------

    pub fn mul(&mut self, factors: &[Id]) -> Id {
        let mut c = Rat::ONE;
        let mut groups: Vec<(Id, Id)> = Vec::with_capacity(factors.len());
        let mut stack: Vec<Id> = factors.to_vec();
        // eᵃ·eᵇ = eᵃ⁺ᵇ
        let mut exps: Vec<Id> = Vec::new();
        let mut roots = Rat::ONE;
        while let Some(f) = stack.pop() {
            match self.node(f) {
                Node::Num(r) => c = c * r,
                Node::Mul(..) => stack.extend_from_slice(self.kids(f)),
                Node::Fun(Fun::Exp, u) => exps.push(u),
                // √a·√b = √(ab) for numbers.
                Node::Pow(b, e) if self.as_num(e) == Some(Rat::HALF) && matches!(self.node(b), Node::Num(_)) => {
                    roots = roots * self.as_num(b).unwrap();
                }
                _ => {
                    let (b, e) = match self.node(f) {
                        Node::Pow(b, e) => (b, e),
                        _ => (f, self.num(Rat::ONE)),
                    };
                    match groups.iter_mut().position(|g| g.0 == b) {
                        Some(i) => {
                            let e2 = groups[i].1;
                            groups[i].1 = self.add(&[e2, e]);
                        }
                        None => groups.push((b, e)),
                    }
                }
            }
        }
        if c.is_zero() {
            return self.num(Rat::ZERO);
        }
        if roots != Rat::ONE {
            let h = self.num(Rat::HALF);
            let rn = self.num(roots);
            groups.push((rn, h));
        }
        if !exps.is_empty() {
            let sum = if exps.len() == 1 { exps[0] } else { self.add(&exps) };
            let ex = self.fun(Fun::Exp, sum);
            match self.node(ex) {
                Node::Num(r) => c = c * r,
                _ => groups.push((ex, self.num(Rat::ONE))),
            }
        }
        let mut out: Vec<Id> = Vec::with_capacity(groups.len() + 1);
        for (b, e) in groups {
            let p = self.pow(b, e);
            match self.node(p) {
                Node::Num(r) => c = c * r,
                // e.g. i³ = -i or 12^(1/2) = 2√3: fold the number in, keep the rest.
                Node::Mul(..) => {
                    for &k in self.kids(p).to_vec().iter() {
                        match self.node(k) {
                            Node::Num(r) => c = c * r,
                            _ => out.push(k),
                        }
                    }
                }
                _ => out.push(p),
            }
        }
        if c.is_zero() {
            return self.num(Rat::ZERO);
        }
        // Folding may have produced equal bases again (√3·√3 via 2√3·√3): merge once more.
        if out.len() > 1 && has_dup_base(self, &out) {
            let n = self.num(c);
            out.push(n);
            return self.mul(&out);
        }
        out.sort_by_key(|&f| self.mul_key(f));
        if out.is_empty() {
            return self.num(c);
        }
        if c != Rat::ONE {
            out.insert(0, self.num(c));
        }
        if out.len() == 1 { out[0] } else { self.intern(Key::Mul(out.into())) }
    }

    /// Order inside a product: i, √n, powers of x, sums, then the rest:
    /// `i√3`, `2x(x + 1)`, `(x + 1)e^x`.
    fn mul_key(&self, f: Id) -> (u8, Id) {
        match self.node(f) {
            Node::I => (0, 0),
            Node::Pow(b, _) if matches!(self.node(b), Node::Num(_)) => (1, f),
            Node::X => (2, 0),
            Node::Pow(b, _) if self.node(b) == Node::X => (2, 0),
            Node::Add(..) => (3, f),
            _ => (4, f),
        }
    }

    pub fn div(&mut self, a: Id, b: Id) -> Id {
        let m = self.num(Rat::MINUS_ONE);
        let inv = self.pow(b, m);
        self.mul(&[a, inv])
    }

    // ---- powers -----------------------------------------------------------------------

    pub fn pow(&mut self, b: Id, e: Id) -> Id {
        let q = self.as_num(e);
        if q == Some(Rat::ZERO) {
            return self.num(Rat::ONE);
        }
        if q == Some(Rat::ONE) {
            return b;
        }
        match (self.node(b), q) {
            (Node::Num(r), _) if r == Rat::ONE => b,
            (Node::Num(r), Some(q)) if q.is_int() => {
                let v = r.pow_i(i64::try_from(q.num()).expect(crate::rat::OVERFLOW));
                self.num(v)
            }
            (Node::Num(r), Some(q)) if q.den() == 2 => {
                if r.is_zero() {
                    return b;
                }
                // r^(k/2) = r^((k-1)/2) · √r, with √r = out·√inside (or i·√|r| if r < 0).
                let k = i64::try_from(q.num()).expect(crate::rat::OVERFLOW);
                let root = self.sqrt_num(r);
                if k == 1 {
                    return root;
                }
                let whole = self.num(r.pow_i((k - 1) / 2));
                self.mul(&[whole, root])
            }
            (Node::I, Some(q)) if q.is_int() => match q.num().rem_euclid(4) {
                0 => self.num(Rat::ONE),
                1 => b,
                2 => self.num(Rat::MINUS_ONE),
                _ => {
                    let m = self.num(Rat::MINUS_ONE);
                    self.intern(Key::Mul([m, b].into()))
                }
            },
            (Node::Pow(b2, e2), Some(q)) if q.is_int() => {
                let ne = self.mul(&[e2, e]);
                self.pow(b2, ne)
            }
            (Node::Mul(..), Some(q)) if q.is_int() => {
                let ks = self.kids(b).to_vec();
                let ps: Vec<Id> = ks.iter().map(|&k| self.pow(k, e)).collect();
                self.mul(&ps)
            }
            (Node::Fun(Fun::Exp, u), Some(q)) if q.is_int() => {
                let nu = self.mul(&[u, e]);
                self.fun(Fun::Exp, nu)
            }
            _ => self.intern(Key::Leaf(Node::Pow(b, e))),
        }
    }

    pub fn sqrt(&mut self, a: Id) -> Id {
        let h = self.num(Rat::HALF);
        self.pow(a, h)
    }

    /// √r for a rational r. Returns the raw node `Pow(r, 1/2)` when r is square-free,
    /// so `pow` knows to stop there.
    fn sqrt_num(&mut self, r: Rat) -> Id {
        if r.is_neg() {
            let pos = self.sqrt_num(-r);
            let i = self.i();
            return self.mul(&[i, pos]);
        }
        // √(n/d) = √(n·d) / d
        let nd = r.num().checked_mul(r.den()).expect(crate::rat::OVERFLOW);
        let (out, inside) = sqrt_split(nd);
        let coef = self.num(Rat::new(out, r.den()));
        if inside == 1 {
            return coef;
        }
        let ins = self.int(inside);
        let h = self.num(Rat::HALF);
        let root = self.intern(Key::Leaf(Node::Pow(ins, h)));
        if out == 1 && r.den() == 1 {
            return root;
        }
        self.mul(&[coef, root])
    }

    // ---- functions --------------------------------------------------------------------

    pub fn fun(&mut self, f: Fun, u: Id) -> Id {
        let un = self.as_num(u);
        match (f, self.node(u)) {
            (Fun::Exp, _) if un == Some(Rat::ZERO) => self.num(Rat::ONE),
            (Fun::Exp, Node::Fun(Fun::Ln, v)) => v,
            // e^(k·ln a) = a^k: e^(2ln 2) = 4.
            (Fun::Exp, Node::Mul(..)) if {
                let (_, rest) = self.split_coeff(u);
                matches!(self.node(rest), Node::Fun(Fun::Ln, _))
            } => {
                let (k, rest) = self.split_coeff(u);
                let Node::Fun(Fun::Ln, v) = self.node(rest) else { unreachable!() };
                let k = self.num(k);
                self.pow(v, k)
            }
            (Fun::Ln, _) if un == Some(Rat::ONE) => self.num(Rat::ZERO),
            (Fun::Ln, Node::Fun(Fun::Exp, v)) => v,
            (Fun::Abs, Node::Num(r)) => self.num(r.abs()),
            (Fun::Abs, _) if self.is_positive(u) => u,
            (Fun::Abs, Node::Pi) => u,
            (Fun::Sin | Fun::Cos | Fun::Tan, _) => match self.pi_multiple(u).and_then(|k| self.trig_exact(f, k)) {
                Some(v) => v,
                None => self.intern(Key::Leaf(Node::Fun(f, u))),
            },
            _ => self.intern(Key::Leaf(Node::Fun(f, u))),
        }
    }

    /// Positive for every x by its form: e^u, even powers, sums of those with
    /// positive coefficients and a positive constant (x² + 1, e^x + 1).
    pub fn is_positive(&self, u: Id) -> bool {
        match self.node(u) {
            Node::Num(r) => r > Rat::ZERO,
            Node::Pi => true,
            Node::Fun(Fun::Exp, _) => true,
            Node::Pow(_, e) => self.as_num(e).is_some_and(|q| q.is_int() && q.num() % 2 == 0),
            Node::Mul(..) => self.kids(u).iter().all(|&k| self.is_positive(k)),
            Node::Add(..) => {
                let ks = self.kids(u);
                ks.iter().all(|&k| self.is_positive(k) || self.is_nonneg(k)) && ks.iter().any(|&k| self.is_positive(k))
            }
            _ => false,
        }
    }

    fn is_nonneg(&self, u: Id) -> bool {
        match self.node(u) {
            Node::Num(r) => !r.is_neg(),
            Node::Pow(_, e) => self.as_num(e).is_some_and(|q| q.is_int() && q.num() % 2 == 0 || q.den() == 2),
            Node::Fun(Fun::Abs | Fun::Exp, _) => true,
            Node::Mul(..) => self.kids(u).iter().all(|&k| self.is_nonneg(k)),
            Node::Add(..) => self.kids(u).iter().all(|&k| self.is_nonneg(k)),
            _ => self.is_positive(u),
        }
    }

    /// `k` if `u = k·π` (k rational), 0 for `u = 0`.
    pub fn pi_multiple(&self, u: Id) -> Option<Rat> {
        match self.node(u) {
            Node::Num(r) if r.is_zero() => Some(Rat::ZERO),
            Node::Pi => Some(Rat::ONE),
            Node::Mul(..) => match self.kids(u) {
                [k, p] if self.node(*p) == Node::Pi => self.as_num(*k),
                _ => None,
            },
            _ => None,
        }
    }

    /// cos, sin, tan of k·π for the angles of the unit circle (multiples of π/6 and π/4).
    fn trig_exact(&mut self, f: Fun, k: Rat) -> Option<Id> {
        let deg = k * Rat::int(180);
        if !deg.is_int() {
            return None;
        }
        let d = (deg.num() % 360 + 360) % 360;
        match f {
            Fun::Cos => self.cos_deg(d),
            Fun::Sin => self.cos_deg((450 - d) % 360),
            _ => {
                let (s, c) = (self.cos_deg((450 - d) % 360)?, self.cos_deg(d)?);
                if self.as_num(c) == Some(Rat::ZERO) {
                    return None;
                }
                let q = self.div(s, c);
                Some(self.rationalize(q))
            }
        }
    }

    fn cos_deg(&mut self, d: i128) -> Option<Id> {
        // Reduce to [0°, 90°] with the sign.
        let (d, sign) = if d > 180 { (360 - d, 1) } else { (d, 1) };
        let (d, sign) = if d > 90 { (180 - d, -sign) } else { (d, sign) };
        let v = match d {
            0 => self.num(Rat::ONE),
            90 => self.num(Rat::ZERO),
            60 => self.num(Rat::HALF),
            30 | 45 => {
                let n = self.int(if d == 30 { 3 } else { 2 });
                let r = self.sqrt(n);
                let h = self.num(Rat::HALF);
                self.mul(&[h, r])
            }
            _ => return None,
        };
        let sg = self.int(sign);
        Some(self.mul(&[sg, v]))
    }

    /// `a/√b` → `a√b/b`, so tan(π/6) prints as √3/3.
    pub fn rationalize(&mut self, id: Id) -> Id {
        if let Node::Mul(..) = self.node(id) {
            let ks = self.kids(id).to_vec();
            for &k in &ks {
                if let Node::Pow(b, e) = self.node(k)
                    && self.as_num(e) == Some(-Rat::HALF)
                    && let Some(r) = self.as_num(b)
                {
                    let others: Vec<Id> = ks.iter().copied().filter(|&o| o != k).collect();
                    let rest = self.mul(&others);
                    let root = self.sqrt(b);
                    let inv = self.num(r.recip());
                    return self.mul(&[rest, root, inv]);
                }
            }
        }
        id
    }

    // ---- expansion ----------------------------------------------------------------------

    /// Distributes products over sums and expands small integer powers of sums.
    /// Gives up (returns `id`) past 64 terms.
    pub fn expand(&mut self, id: Id) -> Id {
        const MAX_TERMS: usize = 64;
        match self.node(id) {
            Node::Add(..) => {
                let ks = self.kids(id).to_vec();
                let es: Vec<Id> = ks.iter().map(|&k| self.expand(k)).collect();
                self.add(&es)
            }
            Node::Mul(..) => {
                let ks = self.kids(id).to_vec();
                let mut acc: Vec<Id> = vec![self.num(Rat::ONE)];
                for k in ks {
                    let e = self.expand(k);
                    let parts: Vec<Id> = match self.node(e) {
                        Node::Add(..) => self.kids(e).to_vec(),
                        _ => vec![e],
                    };
                    if acc.len() * parts.len() > MAX_TERMS {
                        return id;
                    }
                    let mut next = Vec::with_capacity(acc.len() * parts.len());
                    for &t in &acc {
                        for &p in &parts {
                            next.push(self.mul(&[t, p]));
                        }
                    }
                    acc = next;
                }
                self.add(&acc)
            }
            Node::Pow(b, e) => {
                let eb = self.expand(b);
                match self.as_num(e) {
                    Some(q) if q.is_int() && (2..=6).contains(&q.num()) && matches!(self.node(eb), Node::Add(..)) => {
                        let reps = vec![eb; q.num() as usize];
                        let m = self.intern(Key::Mul(reps.into()));
                        self.expand(m)
                    }
                    _ => self.pow(eb, e),
                }
            }
            Node::Fun(f, u) => {
                let eu = self.expand(u);
                self.fun(f, eu)
            }
            _ => id,
        }
    }

    /// Expands, then groups the terms by their non-polynomial part:
    /// `x·e^x + x^2·e^x + e^x - 1` → `(x^2 + x + 1)e^x - 1`.
    pub fn collect(&mut self, id: Id) -> Id {
        let e = self.expand(id);
        let terms: Vec<Id> = match self.node(e) {
            Node::Add(..) => self.kids(e).to_vec(),
            _ => vec![e],
        };
        let mut groups: Vec<(Id, Vec<Id>)> = Vec::new();
        for t in terms {
            let fs: Vec<Id> = match self.node(t) {
                Node::Mul(..) => self.kids(t).to_vec(),
                _ => vec![t],
            };
            let (mut poly, mut rest) = (Vec::new(), Vec::new());
            for f in fs {
                if self.to_poly(f).is_some() { poly.push(f) } else { rest.push(f) }
            }
            let (p, r) = (self.mul(&poly), self.mul(&rest));
            match groups.iter_mut().find(|g| g.0 == r) {
                Some(g) => g.1.push(p),
                None => groups.push((r, vec![p])),
            }
        }
        let out: Vec<Id> = groups
            .into_iter()
            .map(|(r, ps)| {
                let p = self.add(&ps);
                self.mul(&[p, r])
            })
            .collect();
        self.add(&out)
    }

    /// `id` with the unknown replaced by `by`, rebuilt (and so simplified).
    pub fn subst(&mut self, id: Id, by: Id) -> Id {
        match self.node(id) {
            Node::X => by,
            Node::Num(_) | Node::Sym(_) | Node::Pi | Node::I => id,
            Node::Add(..) => {
                let ks = self.kids(id).to_vec();
                let v: Vec<Id> = ks.iter().map(|&k| self.subst(k, by)).collect();
                self.add(&v)
            }
            Node::Mul(..) => {
                let ks = self.kids(id).to_vec();
                let v: Vec<Id> = ks.iter().map(|&k| self.subst(k, by)).collect();
                self.mul(&v)
            }
            Node::Pow(b, e) => {
                let (nb, ne) = (self.subst(b, by), self.subst(e, by));
                self.pow(nb, ne)
            }
            Node::Fun(f, u) => {
                let nu = self.subst(u, by);
                self.fun(f, nu)
            }
        }
    }

    /// `(numerator, denominator)`: factors with a negative exponent go downstairs.
    pub fn num_den(&mut self, id: Id) -> (Id, Id) {
        let fs: Vec<Id> = match self.node(id) {
            Node::Mul(..) => self.kids(id).to_vec(),
            _ => vec![id],
        };
        let (mut top, mut bottom) = (Vec::new(), Vec::new());
        for f in fs {
            match self.node(f) {
                Node::Pow(b, e) if self.as_num(e).is_some_and(|q| q.is_neg()) => {
                    let ne = self.neg(e);
                    bottom.push(self.pow(b, ne));
                }
                Node::Num(r) if !r.is_int() => {
                    top.push(self.int(r.num()));
                    bottom.push(self.int(r.den()));
                }
                _ => top.push(f),
            }
        }
        (self.mul(&top), self.mul(&bottom))
    }

    /// One fraction over a common denominator, numerator expanded:
    /// `1/(x - 1) - 1/x` → `1/(x(x - 1))`.
    pub fn together(&mut self, id: Id) -> Id {
        let terms: Vec<Id> = match self.node(id) {
            Node::Add(..) => self.kids(id).to_vec(),
            _ => return id,
        };
        let parts: Vec<(Id, Id)> = terms.iter().map(|&t| self.num_den(t)).collect();
        let mut dens: Vec<Id> = Vec::new();
        for &(_, d) in &parts {
            if !dens.contains(&d) && self.as_num(d) != Some(Rat::ONE) {
                dens.push(d);
            }
        }
        let big = self.mul(&dens);
        let mut nums = Vec::with_capacity(parts.len());
        for &(n, d) in &parts {
            let others: Vec<Id> = dens.iter().copied().filter(|&o| o != d).collect();
            let o = self.mul(&others);
            nums.push(self.mul(&[n, o]));
        }
        let n = self.add(&nums);
        let n = self.expand(n);
        self.div(n, big)
    }

    // ---- polynomials ------------------------------------------------------------------

    /// Coefficients (constant first) if `id` is a polynomial in x with rational
    /// coefficients, of degree ≤ 12.
    pub fn to_poly(&self, id: Id) -> Option<Vec<Rat>> {
        const MAX: usize = 12;
        let p = match self.node(id) {
            Node::Num(r) => vec![r],
            Node::X => vec![Rat::ZERO, Rat::ONE],
            Node::I | Node::Pi | Node::Sym(_) | Node::Fun(..) => return None,
            Node::Add(..) => {
                let mut acc = vec![Rat::ZERO];
                for &k in self.kids(id) {
                    acc = poly_add(&acc, &self.to_poly(k)?);
                }
                acc
            }
            Node::Mul(..) => {
                let mut acc = vec![Rat::ONE];
                for &k in self.kids(id) {
                    acc = poly_mul(&acc, &self.to_poly(k)?);
                    if acc.len() > MAX + 1 {
                        return None;
                    }
                }
                acc
            }
            Node::Pow(b, e) => {
                let q = self.as_num(e)?;
                if !q.is_int() || q.is_neg() || q.num() > MAX as i128 {
                    return None;
                }
                let base = self.to_poly(b)?;
                let mut acc = vec![Rat::ONE];
                for _ in 0..q.num() {
                    acc = poly_mul(&acc, &base);
                    if acc.len() > MAX + 1 {
                        return None;
                    }
                }
                acc
            }
        };
        Some(trim(p))
    }

    pub fn from_poly(&mut self, p: &[Rat]) -> Id {
        let x = self.x();
        let terms: Vec<Id> = p
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(i, &c)| {
                let n = self.num(c);
                let d = self.int(i as i128);
                let xi = self.pow(x, d);
                self.mul(&[n, xi])
            })
            .collect();
        self.add(&terms)
    }

    // ---- numeric evaluation (for self-checks) -------------------------------------------

    pub fn eval(&self, id: Id, x: C) -> C {
        match self.node(id) {
            Node::Num(r) => C::re(r.to_f64()),
            Node::X => x,
            Node::I => C { re: 0.0, im: 1.0 },
            Node::Pi => C::re(std::f64::consts::PI),
            Node::Sym(c) => C::re(sym_value(c)),
            Node::Add(..) => self.kids(id).iter().fold(C::re(0.0), |s, &k| s.add(self.eval(k, x))),
            Node::Mul(..) => self.kids(id).iter().fold(C::re(1.0), |s, &k| s.mul(self.eval(k, x))),
            Node::Pow(b, e) => self.eval(b, x).pow(self.eval(e, x)),
            Node::Fun(f, u) => {
                let v = self.eval(u, x);
                match f {
                    Fun::Exp => v.exp(),
                    Fun::Ln => v.ln(),
                    Fun::Sin => v.sin(),
                    Fun::Cos => v.cos(),
                    Fun::Tan => v.sin().div(v.cos()),
                    Fun::Abs => C::re(v.abs()),
                }
            }
        }
    }
}

/// Fixed values for the other letters when checking numerically (any generic values work).
pub fn sym_value(c: u8) -> f64 {
    0.61 + 0.173 * f64::from(c.wrapping_sub(b'a') % 26)
}

fn has_dup_base(a: &Arena, fs: &[Id]) -> bool {
    let base = |f: Id| match a.node(f) {
        Node::Pow(b, _) => b,
        _ => f,
    };
    fs.iter().enumerate().any(|(i, &f)| fs[i + 1..].iter().any(|&g| base(f) == base(g)))
}

pub fn trim(mut p: Vec<Rat>) -> Vec<Rat> {
    while p.len() > 1 && p.last().is_some_and(|c| c.is_zero()) {
        p.pop();
    }
    p
}

pub fn poly_add(a: &[Rat], b: &[Rat]) -> Vec<Rat> {
    (0..a.len().max(b.len()))
        .map(|i| *a.get(i).unwrap_or(&Rat::ZERO) + *b.get(i).unwrap_or(&Rat::ZERO))
        .collect()
}

pub fn poly_mul(a: &[Rat], b: &[Rat]) -> Vec<Rat> {
    let mut out = vec![Rat::ZERO; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            out[i + j] = out[i + j] + x * y;
        }
    }
    out
}

/// Complex f64, only used to check results numerically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

#[allow(clippy::should_implement_trait)]
impl C {
    pub fn re(re: f64) -> C {
        C { re, im: 0.0 }
    }
    pub fn add(self, o: C) -> C {
        C { re: self.re + o.re, im: self.im + o.im }
    }
    pub fn sub(self, o: C) -> C {
        C { re: self.re - o.re, im: self.im - o.im }
    }
    pub fn mul(self, o: C) -> C {
        C { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
    pub fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        C { re: (self.re * o.re + self.im * o.im) / d, im: (self.im * o.re - self.re * o.im) / d }
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn exp(self) -> C {
        let m = self.re.exp();
        C { re: m * self.im.cos(), im: m * self.im.sin() }
    }
    pub fn ln(self) -> C {
        C { re: self.abs().ln(), im: self.im.atan2(self.re) }
    }
    pub fn sin(self) -> C {
        C { re: self.re.sin() * self.im.cosh(), im: self.re.cos() * self.im.sinh() }
    }
    pub fn cos(self) -> C {
        C { re: self.re.cos() * self.im.cosh(), im: -self.re.sin() * self.im.sinh() }
    }
    pub fn pow(self, e: C) -> C {
        // Integer powers exactly, so (-2)³ stays real.
        if e.im == 0.0 && e.re.fract() == 0.0 && e.re.abs() <= 64.0 {
            let mut r = C::re(1.0);
            for _ in 0..e.re.abs() as u32 {
                r = r.mul(self);
            }
            return if e.re < 0.0 { C::re(1.0).div(r) } else { r };
        }
        if self.re == 0.0 && self.im == 0.0 {
            return C::re(0.0);
        }
        self.ln().mul(e).exp()
    }
}
