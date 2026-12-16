//! Exact computations of the discrete chapters: arithmetic (Série C), counting and
//! probability, two-variable statistics (Série D), linear systems.

use crate::expr::{Arena, Id, Node};
use crate::rat::Rat;
use crate::steps::{Arg, Step};
use crate::MathError;

fn r(n: i128) -> Arg {
    Arg::R(Rat::int(n))
}

// ---- arithmetic ---------------------------------------------------------------------------

/// gcd(a, b) by Euclid, one step per division.
pub fn euclid(a: i128, b: i128, steps: &mut Vec<Step>) -> i128 {
    // The larger number first, as written by hand.
    let (mut x, mut y) = (a.abs().max(b.abs()), a.abs().min(b.abs()));
    while y != 0 {
        let (q, rem) = (x / y, x % y);
        steps.push(Step::new("ar.div", vec![r(x), r(y), r(q), r(rem)]));
        (x, y) = (y, rem);
    }
    steps.push(Step::new("ar.gcd", vec![r(a), r(b), r(x)]));
    x
}

/// (d, u, v) with a·u + b·v = d = gcd(a, b).
pub fn bezout(a: i128, b: i128) -> (i128, i128, i128) {
    let (mut r0, mut r1, mut u0, mut u1, mut v0, mut v1) = (a, b, 1i128, 0i128, 0i128, 1i128);
    while r1 != 0 {
        let q = r0.div_euclid(r1);
        (r0, r1) = (r1, r0 - q * r1);
        (u0, u1) = (u1, u0 - q * u1);
        (v0, v1) = (v1, v0 - q * v1);
    }
    if r0 < 0 { (-r0, -u0, -v0) } else { (r0, u0, v0) }
}

pub fn bezout_steps(a: i128, b: i128, steps: &mut Vec<Step>) -> (i128, i128, i128) {
    euclid(a, b, steps);
    let (d, u, v) = bezout(a, b);
    steps.push(Step::new("ar.bezout", vec![r(a), r(u), r(b), r(v), r(d)]));
    (d, u, v)
}

/// a·x + b·y = c in ℤ²: (x₀, y₀, b/d, a/d) for x = x₀ + (b/d)k, y = y₀ - (a/d)k.
pub fn diophantine(a: i128, b: i128, c: i128, steps: &mut Vec<Step>) -> Option<(i128, i128, i128, i128)> {
    let (d, u, v) = bezout_steps(a, b, steps);
    if c % d != 0 {
        steps.push(Step::new("ar.dio_none", vec![r(d), r(c)]));
        return None;
    }
    let k = c / d;
    let (x0, y0) = (u * k, v * k);
    steps.push(Step::new("ar.dio_part", vec![r(x0), r(y0), r(a), r(b), r(c)]));
    let (bd, ad) = (b / d, a / d);
    steps.push(Step::new("ar.dio_gen", vec![r(x0), r(bd), r(y0), r(ad)]));
    Some((x0, y0, bd, ad))
}

/// aⁿ mod m, through the period of the powers of a modulo m.
pub fn powmod(a: i128, n: i128, m: i128, steps: &mut Vec<Step>) -> Result<i128, MathError> {
    if m <= 0 || n < 0 {
        return Err(MathError::Domain);
    }
    let a = a.rem_euclid(m);
    // Powers a^1, a^2… until one comes back to 1 (or repeats).
    let mut p = a;
    let mut period = None;
    let mut table = vec![a];
    for k in 1..=m {
        if p == 1 && a != 0 {
            period = Some(k);
            break;
        }
        p = p * a % m;
        table.push(p);
        if table.len() > 40 {
            break;
        }
    }
    let res = if let Some(t) = period {
        let shown: Vec<String> = (1..=t).map(|k| format!("{a}^{k} ≡ {}", table[k as usize - 1])).collect();
        steps.push(Step::new("ar.period", vec![Arg::S(shown.join(", ")), r(t), r(m)]));
        let rem = n % t;
        steps.push(Step::new("ar.reduce", vec![r(n), r(t), r(n / t), r(rem)]));
        if rem == 0 { 1 % m } else { table[rem as usize - 1] }
    } else {
        // Square-and-multiply.
        let (mut base, mut e, mut acc) = (a, n, 1 % m);
        while e > 0 {
            if e & 1 == 1 {
                acc = acc * base % m;
            }
            base = base * base % m;
            e >>= 1;
        }
        acc
    };
    steps.push(Step::new("ar.powmod", vec![r(a), r(n), r(res), r(m)]));
    Ok(res)
}

/// a·x ≡ b (mod m): x ≡ x₀ (mod m/d), or no solution.
pub fn congruence(a: i128, b: i128, m: i128, steps: &mut Vec<Step>) -> Option<(i128, i128)> {
    let (d, u, _) = bezout(a.rem_euclid(m), m);
    if b.rem_euclid(d) != 0 {
        steps.push(Step::new("ar.congr_none", vec![r(d), r(b)]));
        return None;
    }
    let m2 = m / d;
    let x0 = (u * (b / d)).rem_euclid(m2);
    steps.push(Step::new("ar.congr_inv", vec![r(a), r(m), r(u.rem_euclid(m2)), r(m2)]));
    steps.push(Step::new("ar.congr", vec![r(x0), r(m2)]));
    Some((x0, m2))
}

/// Prime factorization as (p, k) pairs.
pub fn factor(n: i128) -> Vec<(i128, u32)> {
    let mut n = n.abs();
    let mut out = Vec::new();
    let mut p = 2;
    while p * p <= n {
        let mut k = 0;
        while n % p == 0 {
            n /= p;
            k += 1;
        }
        if k > 0 {
            out.push((p, k));
        }
        p += if p == 2 { 1 } else { 2 };
    }
    if n > 1 {
        out.push((n, 1));
    }
    out
}

pub fn factor_steps(n: i128, steps: &mut Vec<Step>) -> Vec<(i128, u32)> {
    let f = factor(n);
    let txt: Vec<String> = f.iter().map(|(p, k)| if *k == 1 { p.to_string() } else { format!("{p}^{k}") }).collect();
    let count: u32 = f.iter().map(|(_, k)| k + 1).product();
    steps.push(Step::new("ar.factor", vec![r(n), Arg::S(txt.join(" × ")), r(count as i128)]));
    if f.len() == 1 && f[0].1 == 1 {
        steps.push(Step::new("ar.prime", vec![r(n)]));
    }
    f
}

// ---- counting and probability ---------------------------------------------------------------

pub fn comb(n: i128, k: i128) -> Rat {
    if k < 0 || k > n {
        return Rat::ZERO;
    }
    let k = k.min(n - k);
    (0..k).fold(Rat::ONE, |acc, i| acc * Rat::new(n - i, i + 1))
}

pub fn arrangements(n: i128, k: i128) -> Rat {
    if k < 0 || k > n {
        return Rat::ZERO;
    }
    (0..k).fold(Rat::ONE, |acc, i| acc * Rat::int(n - i))
}

pub fn counting(n: i128, k: i128, steps: &mut Vec<Step>) {
    steps.push(Step::new("pr.comb", vec![r(n), r(k), Arg::R(comb(n, k))]));
    steps.push(Step::new("pr.arr", vec![r(n), r(k), Arg::R(arrangements(n, k))]));
    steps.push(Step::new("pr.lists", vec![r(n), r(k), Arg::R(Rat::int(n).pow_i(k as i64))]));
}

/// X ~ B(n, p): P(X = k), P(X ≤ k), P(X ≥ k), E(X), V(X).
pub fn binomial(n: i128, p: Rat, k: i128, steps: &mut Vec<Step>) -> Rat {
    let q = Rat::ONE - p;
    let pk = |j: i128| comb(n, j) * p.pow_i(j as i64) * q.pow_i((n - j) as i64);
    let exact = pk(k);
    steps.push(Step::new("pr.binom", vec![r(n), Arg::R(p), r(k), Arg::R(comb(n, k)), Arg::R(exact)]));
    let le = (0..=k).fold(Rat::ZERO, |s, j| s + pk(j));
    steps.push(Step::new("pr.binom_le", vec![r(k), Arg::R(le), Arg::R(Rat::ONE - le + exact)]));
    steps.push(Step::new("pr.binom_ev", vec![Arg::R(Rat::int(n) * p), Arg::R(Rat::int(n) * p * q)]));
    exact
}

/// Drawing n balls at once from an urn of `good` + `other`: P(exactly k good) =
/// C(good, k)·C(other, n - k)/C(good + other, n).
pub fn draw(good: i128, other: i128, n: i128, k: i128, steps: &mut Vec<Step>) -> Result<Rat, MathError> {
    if good < 0 || other < 0 || n < 0 || k < 0 || k > n || n > good + other || good + other > 200 {
        return Err(MathError::Unsupported);
    }
    let total = comb(good + other, n);
    let fav = comb(good, k) * comb(other, n - k);
    let p = fav / total;
    steps.push(Step::new("pr.draw_total", vec![r(good + other), r(n), Arg::R(total)]));
    steps.push(Step::new("pr.draw_fav", vec![r(good), r(k), r(other), r(n - k), Arg::R(fav)]));
    steps.push(Step::new("pr.draw_p", vec![Arg::R(fav), Arg::R(total), Arg::R(p)]));
    Ok(p)
}

/// Law of a random variable: E(X), V(X) = E(X²) - E(X)².
pub fn law(xs: &[Rat], ps: &[Rat], steps: &mut Vec<Step>) -> Result<(Rat, Rat), MathError> {
    if xs.len() != ps.len() || xs.is_empty() {
        return Err(MathError::Parse(0));
    }
    let total = ps.iter().fold(Rat::ZERO, |s, &p| s + p);
    if total != Rat::ONE {
        steps.push(Step::new("pr.not_law", vec![Arg::R(total)]));
        return Err(MathError::Domain);
    }
    let e = xs.iter().zip(ps).fold(Rat::ZERO, |s, (&x, &p)| s + x * p);
    let e2 = xs.iter().zip(ps).fold(Rat::ZERO, |s, (&x, &p)| s + x * x * p);
    let v = e2 - e * e;
    steps.push(Step::new("pr.expect", vec![Arg::R(e)]));
    steps.push(Step::new("pr.var", vec![Arg::R(e2), Arg::R(v)]));
    Ok((e, v))
}

// ---- two-variable statistics ---------------------------------------------------------------

/// Means, variances, covariance, least-squares line y = ax + b and r² (r involves a root).
pub fn regression(a: &mut Arena, xs: &[Rat], ys: &[Rat], steps: &mut Vec<Step>) -> Result<(Rat, Rat, Id), MathError> {
    if xs.len() != ys.len() || xs.len() < 2 {
        return Err(MathError::Parse(0));
    }
    let n = Rat::int(xs.len() as i128);
    let mean = |v: &[Rat]| v.iter().fold(Rat::ZERO, |s, &x| s + x) / n;
    let (mx, my) = (mean(xs), mean(ys));
    let vx = xs.iter().fold(Rat::ZERO, |s, &x| s + (x - mx) * (x - mx)) / n;
    let vy = ys.iter().fold(Rat::ZERO, |s, &y| s + (y - my) * (y - my)) / n;
    let cov = xs.iter().zip(ys).fold(Rat::ZERO, |s, (&x, &y)| s + (x - mx) * (y - my)) / n;
    if vx.is_zero() {
        return Err(MathError::DivZero);
    }
    steps.push(Step::new("st2.means", vec![Arg::R(mx), Arg::R(my)]));
    steps.push(Step::new("st2.var", vec![Arg::R(vx), Arg::R(vy), Arg::R(cov)]));
    let slope = cov / vx;
    let b = my - slope * mx;
    steps.push(Step::new("st2.line", vec![Arg::R(slope), Arg::R(b)]));
    // r = cov/(σx σy) = cov/√(vx·vy)
    let rr = if vy.is_zero() {
        a.int(0)
    } else {
        let c = a.num(cov);
        let p = a.num(vx * vy);
        let s = a.sqrt(p);
        let q = a.div(c, s);
        a.rationalize(q)
    };
    steps.push(Step::new("st2.r", vec![Arg::E(rr)]));
    Ok((slope, b, rr))
}

// ---- linear systems -------------------------------------------------------------------------

/// Coefficients of a linear expression in the given letters (the unknown x is b'x').
pub fn linear_coeffs(a: &mut Arena, id: Id, vars: &[u8]) -> Option<(Vec<Rat>, Rat)> {
    let e = a.expand(id);
    let terms: Vec<Id> = match a.node(e) {
        Node::Add(..) => a.kids(e).to_vec(),
        _ => vec![e],
    };
    let mut cs = vec![Rat::ZERO; vars.len()];
    let mut k = Rat::ZERO;
    for t in terms {
        let (c, rest) = a.split_coeff(t);
        let letter = match a.node(rest) {
            Node::X => b'x',
            Node::Sym(s) => s,
            Node::Num(v) => {
                k = k + v;
                continue;
            }
            _ => return None,
        };
        let i = vars.iter().position(|&v| v == letter)?;
        cs[i] = cs[i] + c;
    }
    Some((cs, k))
}

/// Gaussian elimination on equations `lhs = rhs` in the letters `vars`.
/// `None` when the system has no unique solution (zero determinant).
pub fn system(a: &mut Arena, eqs: &[(Id, Id)], vars: &[u8], steps: &mut Vec<Step>) -> Result<Option<Vec<Rat>>, MathError> {
    let n = vars.len();
    let mut m: Vec<Vec<Rat>> = Vec::new();
    for &(l, rh) in eqs {
        let d = a.sub(l, rh);
        let (cs, k) = linear_coeffs(a, d, vars).ok_or(MathError::Unsupported)?;
        let mut row = cs;
        row.push(-k);
        m.push(row);
    }
    if m.len() != n {
        return Err(MathError::Unsupported);
    }
    let show = |a: &mut Arena, row: &[Rat]| -> String {
        let x = a.x();
        let terms: Vec<Id> = row[..n].iter().zip(vars).map(|(&c, &v)| {
            let cn = a.num(c);
            let var = if v == b'x' { x } else { a.sym(v) };
            a.mul(&[cn, var])
        }).collect();
        let l = a.add(&terms);
        format!("{} = {}", crate::print::text(a, l), row[n])
    };
    for col in 0..n {
        let Some(piv) = (col..n).find(|&i| !m[i][col].is_zero()) else {
            steps.push(Step::new("sy.singular", vec![]));
            return Ok(None);
        };
        m.swap(col, piv);
        for i in 0..n {
            if i != col && !m[i][col].is_zero() {
                let f = m[i][col] / m[col][col];
                for j in 0..=n {
                    let v = m[col][j];
                    m[i][j] = m[i][j] - f * v;
                }
                let txt = show(a, &m[i]);
                steps.push(Step::new("sy.elim", vec![r(i as i128 + 1), Arg::R(f), r(col as i128 + 1), Arg::S(txt)]));
            }
        }
    }
    let sol: Vec<Rat> = (0..n).map(|i| m[i][n] / m[i][i]).collect();
    Ok(Some(sol))
}

/// Solves a square linear system whose coefficients are numbers that may involve e, π,
/// √… (initial conditions of differential equations). Cramer's rule, sizes 1 and 2.
pub fn system_numeric_coeffs(a: &mut Arena, eqs: &[(Id, Id)], vars: &[u8]) -> Result<Vec<Id>, MathError> {
    // Coefficient of each letter: derivative-free extraction by substituting 0 and 1.
    let coef = |a: &mut Arena, e: Id, v: u8| -> Id {
        let s = a.sym(v);
        let zero = a.int(0);
        let one = a.int(1);
        let at = |a: &mut Arena, val: Id| {
            let mut r = e;
            for &w in vars {
                let sw = a.sym(w);
                let by = if sw == s { val } else { zero };
                r = subst_sym(a, r, sw, by);
            }
            r
        };
        let (e1, e0) = (at(a, one), at(a, zero));
        a.sub(e1, e0)
    };
    let mut m: Vec<Vec<Id>> = Vec::new();
    let mut rhs: Vec<Id> = Vec::new();
    for &(l, r) in eqs {
        let row: Vec<Id> = vars.iter().map(|&v| coef(a, l, v)).collect();
        let zero = a.int(0);
        let mut c0 = l;
        for &w in vars {
            let sw = a.sym(w);
            c0 = subst_sym(a, c0, sw, zero);
        }
        rhs.push(a.sub(r, c0));
        m.push(row);
    }
    let tidy = |a: &mut Arena, id: Id| {
        let s = crate::diff::simplest(a, id);
        a.rationalize(s)
    };
    match vars.len() {
        1 => {
            let v = a.div(rhs[0], m[0][0]);
            Ok(vec![tidy(a, v)])
        }
        2 => {
            let det = |a: &mut Arena, p: Id, q: Id, r: Id, s: Id| {
                let (ps, qr) = (a.mul(&[p, s]), a.mul(&[q, r]));
                a.sub(ps, qr)
            };
            let d = det(a, m[0][0], m[0][1], m[1][0], m[1][1]);
            let d = a.expand(d);
            if a.eval(d, crate::expr::C::re(0.0)).abs() < 1e-12 {
                return Err(MathError::Unsupported);
            }
            let dx = det(a, rhs[0], m[0][1], rhs[1], m[1][1]);
            let dy = det(a, m[0][0], rhs[0], m[1][0], rhs[1]);
            let (x, y) = (a.div(dx, d), a.div(dy, d));
            Ok(vec![tidy(a, x), tidy(a, y)])
        }
        _ => Err(MathError::Unsupported),
    }
}

fn subst_sym(a: &mut Arena, id: Id, s: Id, by: Id) -> Id {
    if id == s {
        return by;
    }
    match a.node(id) {
        Node::Add(..) | Node::Mul(..) => {
            let is_add = matches!(a.node(id), Node::Add(..));
            let ks = a.kids(id).to_vec();
            let v: Vec<Id> = ks.iter().map(|&k| subst_sym(a, k, s, by)).collect();
            if is_add { a.add(&v) } else { a.mul(&v) }
        }
        Node::Pow(b, e) => {
            let (nb, ne) = (subst_sym(a, b, s, by), subst_sym(a, e, s, by));
            a.pow(nb, ne)
        }
        Node::Fun(f, u) => {
            let nu = subst_sym(a, u, s, by);
            a.fun(f, nu)
        }
        _ => id,
    }
}

/// Total probability and Bayes: P(B) = P(A)P(B|A) + P(Ā)P(B|Ā), P(A|B) = P(A)P(B|A)/P(B).
pub fn bayes(pa: Rat, pba: Rat, pbna: Rat, steps: &mut Vec<Step>) -> Result<(Rat, Rat), MathError> {
    if [pa, pba, pbna].iter().any(|p| *p < Rat::ZERO || *p > Rat::ONE) {
        return Err(MathError::Domain);
    }
    let pna = Rat::ONE - pa;
    let pb = pa * pba + pna * pbna;
    steps.push(Step::new("pr.total", vec![Arg::R(pa), Arg::R(pba), Arg::R(pna), Arg::R(pbna), Arg::R(pb)]));
    if pb.is_zero() {
        return Err(MathError::DivZero);
    }
    let pab = pa * pba / pb;
    steps.push(Step::new("pr.bayes", vec![Arg::R(pab)]));
    Ok((pb, pab))
}

/// Asymptotic fluctuation interval at 95 % for a proportion p in samples of size n:
/// [p - 1.96·√(p(1-p)/n) ; p + 1.96·√(p(1-p)/n)], and the decision for an observed f.
pub fn fluctuation(p: Rat, n: i128, f: Option<Rat>, steps: &mut Vec<Step>) -> (f64, f64) {
    let np = Rat::int(n) * p;
    let nq = Rat::int(n) * (Rat::ONE - p);
    let ok = n >= 30 && np >= Rat::int(5) && nq >= Rat::int(5);
    steps.push(Step::new(if ok { "sa.cond" } else { "sa.cond_no" }, vec![r(n), Arg::R(np), Arg::R(nq)]));
    let pv = p.to_f64();
    let h = 1.96 * (pv * (1.0 - pv) / n as f64).sqrt();
    let (lo, hi) = (pv - h, pv + h);
    steps.push(Step::new("sa.fluct", vec![Arg::S(format!("[{lo:.4} ; {hi:.4}]"))]));
    if let Some(f) = f {
        let fv = f.to_f64();
        let key = if fv >= lo && fv <= hi { "sa.accept" } else { "sa.reject" };
        steps.push(Step::new(key, vec![Arg::R(f)]));
    }
    (lo, hi)
}

/// Confidence interval at 95 % for an unknown proportion: [f - 1/√n ; f + 1/√n].
pub fn confidence(f: Rat, n: i128, steps: &mut Vec<Step>) -> (f64, f64) {
    let fv = f.to_f64();
    let h = 1.0 / (n as f64).sqrt();
    steps.push(Step::new("sa.conf", vec![Arg::R(f), r(n), Arg::S(format!("[{:.4} ; {:.4}]", fv - h, fv + h))]));
    (fv - h, fv + h)
}
