//! Série C geometry and algebra: barycentres, analytic geometry of the plane (lines,
//! circles, conics), matrices (determinant, inverse, powers, eigenvalues) and affine
//! maps of the plane.

use crate::diff;
use crate::expr::{Arena, C, Id, Node};
use crate::rat::Rat;
use crate::real;
use crate::steps::{Arg, Step};
use crate::MathError;

fn tidy(a: &mut Arena, id: Id) -> Id {
    let s = diff::simplest(a, id);
    a.rationalize(s)
}

fn val(a: &Arena, id: Id) -> f64 {
    a.eval(id, C::re(0.0)).re
}

pub fn pt_text(a: &Arena, p: &[Id]) -> String {
    let parts: Vec<String> = p.iter().map(|&c| crate::print::text(a, c)).collect();
    format!("({})", parts.join(" ; "))
}

// ---- barycentres --------------------------------------------------------------------------

/// G = Σ aᵢAᵢ / Σ aᵢ.
pub fn barycentre(a: &mut Arena, pts: &[(Vec<Id>, Id)], steps: &mut Vec<Step>) -> Result<Vec<Id>, MathError> {
    let ws: Vec<Id> = pts.iter().map(|p| p.1).collect();
    let total = a.add(&ws);
    let total = tidy(a, total);
    if a.as_num(total) == Some(Rat::ZERO) {
        steps.push(Step::new("ba.zero", vec![]));
        return Err(MathError::Domain);
    }
    steps.push(Step::new("ba.sum", vec![Arg::E(total)]));
    let dim = pts[0].0.len();
    let mut g = Vec::with_capacity(dim);
    for k in 0..dim {
        let t: Vec<Id> = pts.iter().map(|(p, w)| a.mul(&[*w, p[k]])).collect();
        let s = a.add(&t);
        let c = a.div(s, total);
        g.push(tidy(a, c));
    }
    steps.push(Step::new("ba.g", vec![Arg::S(pt_text(a, &g))]));
    Ok(g)
}

/// Σ aᵢ·MAᵢ² = k ⇔ (Σaᵢ)·MG² = k - Σ aᵢ·GAᵢ²: a circle, a point or nothing.
pub fn bary_locus(a: &mut Arena, pts: &[(Vec<Id>, Id)], k: Id, steps: &mut Vec<Step>) -> Result<Option<(Vec<Id>, Id)>, MathError> {
    let g = barycentre(a, pts, steps)?;
    let ws: Vec<Id> = pts.iter().map(|p| p.1).collect();
    let total = a.add(&ws);
    let mut terms = Vec::new();
    for (p, w) in pts {
        let d2 = dist2(a, p, &g);
        terms.push(a.mul(&[*w, d2]));
    }
    let s = a.add(&terms);
    let s = tidy(a, s);
    steps.push(Step::new("ba.reduce", vec![Arg::E(total), Arg::E(s)]));
    let rhs = a.sub(k, s);
    let r2 = a.div(rhs, total);
    let r2 = tidy(a, r2);
    steps.push(Step::new("ba.mg2", vec![Arg::E(r2)]));
    let v = val(a, r2);
    if v < 0.0 {
        steps.push(Step::new("ba.empty", vec![]));
        return Ok(None);
    }
    let r = a.sqrt(r2);
    let r = tidy(a, r);
    let key = if v == 0.0 { "ba.point" } else { "ba.circle" };
    steps.push(Step::new(key, vec![Arg::S(pt_text(a, &g)), Arg::E(r)]));
    Ok(Some((g, r)))
}

fn dist2(a: &mut Arena, p: &[Id], q: &[Id]) -> Id {
    let two = a.int(2);
    let t: Vec<Id> = p.iter().zip(q).map(|(&x, &y)| {
        let d = a.sub(x, y);
        a.pow(d, two)
    }).collect();
    let s = a.add(&t);
    tidy(a, s)
}

// ---- lines and circles ---------------------------------------------------------------------

/// ax + by + c = 0 through two points.
pub fn line_through(a: &mut Arena, p: &[Id], q: &[Id], steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let (dx, dy) = (a.sub(q[0], p[0]), a.sub(q[1], p[1]));
    let (dx, dy) = (tidy(a, dx), tidy(a, dy));
    if a.as_num(dx) == Some(Rat::ZERO) && a.as_num(dy) == Some(Rat::ZERO) {
        return Err(MathError::Domain);
    }
    steps.push(Step::new("an.dir", vec![Arg::S(pt_text(a, &[dx, dy]))]));
    // dy·(x - x₀) - dx·(y - y₀) = 0
    let (x, y) = (a.x(), a.sym(b'y'));
    let (xm, ym) = (a.sub(x, p[0]), a.sub(y, p[1]));
    let t1 = a.mul(&[dy, xm]);
    let t2 = a.mul(&[dx, ym]);
    let e = a.sub(t1, t2);
    let e = a.expand(e);
    let e = tidy(a, e);
    steps.push(Step::new("an.line", vec![Arg::E(e)]));
    if a.as_num(dx) != Some(Rat::ZERO) {
        let m = a.div(dy, dx);
        let m = tidy(a, m);
        steps.push(Step::new("an.slope", vec![Arg::E(m)]));
    }
    Ok(e)
}

/// Coefficients of A x² + B xy + C y² + D x + E y + F.
pub fn quad_coeffs(a: &mut Arena, id: Id) -> Option<[Rat; 6]> {
    let e = a.expand(id);
    let terms: Vec<Id> = match a.node(e) {
        Node::Add(..) => a.kids(e).to_vec(),
        _ => vec![e],
    };
    let y = a.sym(b'y');
    let x = a.x();
    let two = a.int(2);
    let (x2, y2) = (a.pow(x, two), a.pow(y, two));
    let xy = a.mul(&[x, y]);
    let mut c = [Rat::ZERO; 6];
    for t in terms {
        let (k, rest) = a.split_coeff(t);
        let i = if let Some(v) = a.as_num(t) {
            c[5] = c[5] + v;
            continue;
        } else if rest == x2 {
            0
        } else if rest == xy {
            1
        } else if rest == y2 {
            2
        } else if rest == x {
            3
        } else if rest == y {
            4
        } else {
            return None;
        };
        c[i] = c[i] + k;
    }
    Some(c)
}

/// Intersection and relative position of two lines.
pub fn two_lines(a: &mut Arena, l1: Id, l2: Id, steps: &mut Vec<Step>) -> Result<Option<Vec<Id>>, MathError> {
    let (c1, c2) = (quad_coeffs(a, l1).ok_or(MathError::Unsupported)?, quad_coeffs(a, l2).ok_or(MathError::Unsupported)?);
    let det = c1[3] * c2[4] - c1[4] * c2[3];
    let dotn = c1[3] * c2[3] + c1[4] * c2[4];
    if dotn.is_zero() {
        steps.push(Step::new("an.perp", vec![]));
    }
    if det.is_zero() {
        steps.push(Step::new("an.parallel", vec![]));
        return Ok(None);
    }
    // Cramer: a₁x + b₁y = -c₁, a₂x + b₂y = -c₂
    let x = (-c1[5] * c2[4] + c2[5] * c1[4]) / det;
    let y = (-c1[3] * c2[5] + c2[3] * c1[5]) / det;
    let p = vec![a.num(x), a.num(y)];
    steps.push(Step::new("an.inter", vec![Arg::R(det), Arg::S(pt_text(a, &p))]));
    Ok(Some(p))
}

/// Distance from (x₀, y₀) to ax + by + c = 0.
pub fn dist_line(a: &mut Arena, p: &[Id], l: Id, steps: &mut Vec<Step>) -> Result<Id, MathError> {
    let c = quad_coeffs(a, l).ok_or(MathError::Unsupported)?;
    let (an, bn, cn) = (a.num(c[3]), a.num(c[4]), a.num(c[5]));
    let (t1, t2) = (a.mul(&[an, p[0]]), a.mul(&[bn, p[1]]));
    let top = a.add(&[t1, t2, cn]);
    let top = a.fun(crate::expr::Fun::Abs, top);
    let top = tidy(a, top);
    let n2 = a.num(c[3] * c[3] + c[4] * c[4]);
    let n = a.sqrt(n2);
    let d = a.div(top, n);
    let d = tidy(a, d);
    steps.push(Step::new("an.dist", vec![Arg::E(top), Arg::E(n), Arg::E(d)]));
    Ok(d)
}

/// k·(v - c)² as an expression (v = x or y).
fn sq_term(a: &mut Arena, k: Rat, v: Id, c: Rat) -> Id {
    let cn = a.num(-c);
    let d = a.add(&[v, cn]);
    let two = a.int(2);
    let p = a.pow(d, two);
    let kn = a.num(k);
    a.mul(&[kn, p])
}

/// Reduced form of a conic A x² + C y² + D x + E y + F = 0 (no xy term), by completing
/// the squares: circle, ellipse, hyperbola or parabola, with its elements.
pub fn conic(a: &mut Arena, id: Id, steps: &mut Vec<Step>) -> Result<&'static str, MathError> {
    let c = quad_coeffs(a, id).ok_or(MathError::Unsupported)?;
    let [ca, cb, cc, cd, ce, cf] = c;
    if !cb.is_zero() {
        return Err(MathError::Unsupported);
    }
    let two = Rat::int(2);
    let four = Rat::int(4);
    let n = |a: &mut Arena, r: Rat| a.num(r);
    if !ca.is_zero() && !cc.is_zero() {
        let (x0, y0) = (-cd / (two * ca), -ce / (two * cc));
        let k = cd * cd / (four * ca) + ce * ce / (four * cc) - cf;
        let (x0n, y0n) = (n(a, x0), n(a, y0));
        let ctr = pt_text(a, &[x0n, y0n]);
        let (x, y) = (a.x(), a.sym(b'y'));
        let (t1, t2) = (sq_term(a, ca, x, x0), sq_term(a, cc, y, y0));
        let lhs = a.add(&[t1, t2]);
        let kn = n(a, k);
        steps.push(Step::new("co.square", vec![Arg::E(lhs), Arg::E(kn)]));
        if k.is_zero() {
            steps.push(Step::new("co.degenerate", vec![]));
            return Ok("degenerate");
        }
        let (p, q) = (k / ca, k / cc);
        if p < Rat::ZERO && q < Rat::ZERO {
            steps.push(Step::new("co.empty", vec![]));
            return Ok("empty");
        }
        if p == q {
            let r = { let pn = n(a, p); let s = a.sqrt(pn); tidy(a, s) };
            steps.push(Step::new("co.circle", vec![Arg::S(ctr), Arg::E(r)]));
            return Ok("circle");
        }
        let sq = |a: &mut Arena, r: Rat| { let v = a.num(r); let s = a.sqrt(v); tidy(a, s) };
        if p > Rat::ZERO && q > Rat::ZERO {
            // X²/p + Y²/q = 1
            let (pa, qb) = (sq(a, p), sq(a, q));
            let big = if p > q { p - q } else { q - p };
            let cfoc = sq(a, big);
            let major = if p > q { p } else { q };
            let e = { let m = sq(a, major); let d = a.div(cfoc, m); tidy(a, d) };
            let red = reduced(a, p, q);
            steps.push(Step::new("co.ellipse", vec![Arg::E(red), Arg::S(ctr.clone()), Arg::E(pa), Arg::E(qb)]));
            let axis = if p > q { "x" } else { "y" };
            steps.push(Step::new("co.ellipse_foci", vec![Arg::E(cfoc), Arg::E(e), Arg::T(axis)]));
            return Ok("ellipse");
        }
        // Hyperbola: the positive one is the transverse axis.
        let (tp, tq, axis) = if p > Rat::ZERO { (p, -q, "x") } else { (q, -p, "y") };
        let (ta, tb) = (sq(a, tp), sq(a, tq));
        let cfoc = sq(a, tp + tq);
        let e = { let d = a.div(cfoc, ta); tidy(a, d) };
        let slope = { let d = a.div(tb, ta); tidy(a, d) };
        let red = reduced(a, p, q);
        steps.push(Step::new("co.hyperbola", vec![Arg::E(red), Arg::S(ctr), Arg::E(ta), Arg::E(tb)]));
        steps.push(Step::new("co.hyp_foci", vec![Arg::E(cfoc), Arg::E(e), Arg::T(axis), Arg::E(slope)]));
        return Ok("hyperbola");
    }
    // Parabola: one square only.
    if !cc.is_zero() && !cd.is_zero() {
        // C(y - y₀)² = -D(x - x₀) ⇒ (y - y₀)² = 2p(x - x₀)
        let y0 = -ce / (two * cc);
        let x0 = (ce * ce / (four * cc) - cf) / cd;
        let p = -cd / (two * cc);
        let (x0n, y0n, pn) = (n(a, x0), n(a, y0), n(a, p));
        let v = pt_text(a, &[x0n, y0n]);
        let f = { let fx = n(a, x0 + p / two); pt_text(a, &[fx, y0n]) };
        let dir = n(a, x0 - p / two);
        let (x, y) = (a.x(), a.sym(b'y'));
        let l = sq_term(a, Rat::ONE, y, y0);
        let r = linear_part(a, two * p, x, x0, l);
        let _ = pn;
        steps.push(Step::new("co.parabola", vec![Arg::E(l), Arg::E(r), Arg::S(v), Arg::S(f), Arg::T("x"), Arg::E(dir)]));
        return Ok("parabola");
    }
    if !ca.is_zero() && !ce.is_zero() {
        let x0 = -cd / (two * ca);
        let y0 = (cd * cd / (four * ca) - cf) / ce;
        let p = -ce / (two * ca);
        let (x0n, y0n, pn) = (n(a, x0), n(a, y0), n(a, p));
        let v = pt_text(a, &[x0n, y0n]);
        let f = { let fy = n(a, y0 + p / two); pt_text(a, &[x0n, fy]) };
        let dir = n(a, y0 - p / two);
        let (x, y) = (a.x(), a.sym(b'y'));
        let l = sq_term(a, Rat::ONE, x, x0);
        let r = linear_part(a, two * p, y, y0, l);
        let _ = pn;
        steps.push(Step::new("co.parabola", vec![Arg::E(l), Arg::E(r), Arg::S(v), Arg::S(f), Arg::T("y"), Arg::E(dir)]));
        return Ok("parabola");
    }
    Err(MathError::Unsupported)
}

/// X²/p + Y²/q with X, Y the shifted coordinates.
fn reduced(a: &mut Arena, p: Rat, q: Rat) -> Id {
    let two = a.int(2);
    let (xx, yy) = (a.sym(b'X'), a.sym(b'Y'));
    let (x2, y2) = (a.pow(xx, two), a.pow(yy, two));
    let (ip, iq) = (a.num(p.recip()), a.num(q.recip()));
    let (t1, t2) = (a.mul(&[ip, x2]), a.mul(&[iq, y2]));
    a.add(&[t1, t2])
}

/// k·(v - c), the right side of a parabola's equation.
fn linear_part(a: &mut Arena, k: Rat, v: Id, c: Rat, _unused: Id) -> Id {
    let cn = a.num(-c);
    let d = a.add(&[v, cn]);
    let kn = a.num(k);
    a.mul(&[kn, d])
}

// ---- matrices ---------------------------------------------------------------------------------

pub type Mat = Vec<Vec<Id>>;

pub fn mat_text(a: &Arena, m: &Mat) -> String {
    let rows: Vec<String> = m.iter().map(|r| r.iter().map(|&c| crate::print::text(a, c)).collect::<Vec<_>>().join(" ")).collect();
    format!("[{}]", rows.join(" ; "))
}

pub fn mat_mul(a: &mut Arena, m: &Mat, n: &Mat) -> Result<Mat, MathError> {
    if m[0].len() != n.len() {
        return Err(MathError::Domain);
    }
    let mut out = Vec::new();
    for row in m {
        let mut r = Vec::new();
        for j in 0..n[0].len() {
            let t: Vec<Id> = (0..n.len()).map(|k| a.mul(&[row[k], n[k][j]])).collect();
            let s = a.add(&t);
            r.push(tidy(a, s));
        }
        out.push(r);
    }
    Ok(out)
}

pub fn det(a: &mut Arena, m: &Mat) -> Result<Id, MathError> {
    let n = m.len();
    if m.iter().any(|r| r.len() != n) {
        return Err(MathError::Domain);
    }
    let d = match n {
        1 => m[0][0],
        2 => {
            let (p, q) = (a.mul(&[m[0][0], m[1][1]]), a.mul(&[m[0][1], m[1][0]]));
            a.sub(p, q)
        }
        3 => {
            let mut t = Vec::new();
            for j in 0..3 {
                let minor: Mat = (1..3).map(|i| (0..3).filter(|&k| k != j).map(|k| m[i][k]).collect()).collect();
                let md = det(a, &minor)?;
                let s = a.int(if j % 2 == 0 { 1 } else { -1 });
                t.push(a.mul(&[s, m[0][j], md]));
            }
            a.add(&t)
        }
        _ => return Err(MathError::Unsupported),
    };
    Ok(tidy(a, d))
}

/// A⁻¹ = adj(A)ᵀ / det A.
pub fn inverse(a: &mut Arena, m: &Mat, steps: &mut Vec<Step>) -> Result<Mat, MathError> {
    let d = det(a, m)?;
    steps.push(Step::new("ma.det", vec![Arg::E(d)]));
    if a.as_num(d) == Some(Rat::ZERO) {
        steps.push(Step::new("ma.singular", vec![]));
        return Err(MathError::Domain);
    }
    let n = m.len();
    let mut out = vec![vec![a.int(0); n]; n];
    for i in 0..n {
        for j in 0..n {
            let cof = if n == 2 {
                m[1 - i][1 - j]
            } else {
                let minor: Mat = (0..n).filter(|&r| r != i).map(|r| (0..n).filter(|&c| c != j).map(|c| m[r][c]).collect()).collect();
                det(a, &minor)?
            };
            let s = a.int(if (i + j) % 2 == 0 { 1 } else { -1 });
            let v = a.mul(&[s, cof]);
            let v = a.div(v, d);
            out[j][i] = tidy(a, v);
        }
    }
    steps.push(Step::new("ma.inv", vec![Arg::S(mat_text(a, &out))]));
    Ok(out)
}

fn identity(a: &mut Arena, n: usize) -> Mat {
    (0..n).map(|i| (0..n).map(|j| a.int(i128::from(i == j))).collect()).collect()
}

/// Characteristic polynomial (constant first) of a 2×2 or 3×3 matrix with rational entries.
fn char_poly(a: &mut Arena, m: &Mat) -> Result<Vec<Rat>, MathError> {
    let r = |a: &Arena, id: Id| a.as_num(id).ok_or(MathError::Unsupported);
    match m.len() {
        2 => {
            let (p, q, s, t) = (r(a, m[0][0])?, r(a, m[0][1])?, r(a, m[1][0])?, r(a, m[1][1])?);
            Ok(vec![p * t - q * s, -(p + t), Rat::ONE])
        }
        3 => {
            let e: Vec<Vec<Rat>> = m.iter().map(|row| row.iter().map(|&c| r(a, c)).collect::<Result<_, _>>()).collect::<Result<_, _>>()?;
            let tr = e[0][0] + e[1][1] + e[2][2];
            let minors = e[0][0] * e[1][1] - e[0][1] * e[1][0] + e[0][0] * e[2][2] - e[0][2] * e[2][0] + e[1][1] * e[2][2] - e[1][2] * e[2][1];
            let dv = det(a, m)?;
            let d = r(a, dv)?;
            // det(λI - A) = λ³ - tr λ² + minors λ - det
            Ok(vec![-d, minors, -tr, Rat::ONE])
        }
        _ => Err(MathError::Unsupported),
    }
}

/// Eigenvalues (real, exact when possible) and, for rational ones, an eigenvector.
pub fn eigen(a: &mut Arena, m: &Mat, steps: &mut Vec<Step>) -> Result<Vec<Id>, MathError> {
    let p = char_poly(a, m)?;
    let pe = {
        let e = a.from_poly(&p);
        let l = a.sym(b'l');
        a.subst(e, l)
    };
    steps.push(Step::new("ma.char", vec![Arg::E(pe)]));
    let vals = real::poly_roots(a, &p)?;
    steps.push(Step::new("ma.eigen", vec![Arg::List(vals.clone())]));
    for &l in &vals {
        if let Some(lr) = a.as_num(l)
            && let Some(v) = kernel_vector(a, m, lr)
        {
            let vn: Vec<Id> = v.iter().map(|&c| a.num(c)).collect();
            steps.push(Step::new("ma.vector", vec![Arg::E(l), Arg::S(pt_text(a, &vn))]));
        }
    }
    Ok(vals)
}

/// A non-zero vector of ker(A - λI) (rational entries).
fn kernel_vector(a: &Arena, m: &Mat, l: Rat) -> Option<Vec<Rat>> {
    let n = m.len();
    let mut e: Vec<Vec<Rat>> = (0..n).map(|i| (0..n).map(|j| a.as_num(m[i][j]).map(|v| if i == j { v - l } else { v })).collect::<Option<Vec<_>>>()).collect::<Option<_>>()?;
    // Row echelon form, then set the free unknown to 1.
    let mut pivots = Vec::new();
    let mut row = 0;
    for col in 0..n {
        let Some(p) = (row..n).find(|&i| !e[i][col].is_zero()) else { continue };
        e.swap(row, p);
        let pv = e[row][col];
        for v in e[row].iter_mut() {
            *v = *v / pv;
        }
        for i in 0..n {
            if i != row && !e[i][col].is_zero() {
                let f = e[i][col];
                for j in 0..n {
                    let v = e[row][j];
                    e[i][j] = e[i][j] - f * v;
                }
            }
        }
        pivots.push(col);
        row += 1;
    }
    let free = (0..n).find(|c| !pivots.contains(c))?;
    let mut v = vec![Rat::ZERO; n];
    v[free] = Rat::ONE;
    for (r, &c) in pivots.iter().enumerate() {
        v[c] = -e[r][free];
    }
    // Integer entries.
    let l = v.iter().fold(1i128, |l, c| l / crate::rat::gcd(l, c.den()) * c.den());
    Some(v.iter().map(|&c| c * Rat::int(l)).collect())
}

/// Aⁿ: exact for a number n; for the letter n (2×2 with two distinct real eigenvalues),
/// Aⁿ = λ₁ⁿ·P₁ + λ₂ⁿ·P₂ with P₁ = (A - λ₂I)/(λ₁ - λ₂), P₂ = (A - λ₁I)/(λ₂ - λ₁).
pub fn power(a: &mut Arena, m: &Mat, n: Id, steps: &mut Vec<Step>) -> Result<Mat, MathError> {
    if let Some(k) = a.as_num(n).filter(|k| k.is_int() && !k.is_neg() && k.num() <= 1000) {
        let mut acc = identity(a, m.len());
        let mut base = m.clone();
        let mut e = k.num();
        while e > 0 {
            if e & 1 == 1 {
                acc = mat_mul(a, &acc, &base)?;
            }
            base = mat_mul(a, &base, &base)?;
            e >>= 1;
        }
        steps.push(Step::new("ma.pow", vec![Arg::E(n), Arg::S(mat_text(a, &acc))]));
        return Ok(acc);
    }
    if m.len() != 2 {
        return Err(MathError::Unsupported);
    }
    let vals = eigen(a, m, steps)?;
    if vals.len() != 2 {
        return Err(MathError::Unsupported);
    }
    let (l1, l2) = (vals[0], vals[1]);
    let id = identity(a, 2);
    let proj = |a: &mut Arena, li: Id, lj: Id| -> Mat {
        let d = a.sub(li, lj);
        (0..2).map(|i| (0..2).map(|j| {
            let lid = a.mul(&[lj, id[i][j]]);
            let t = a.sub(m[i][j], lid);
            let q = a.div(t, d);
            tidy(a, q)
        }).collect()).collect()
    };
    let (p1, p2) = (proj(a, l1, l2), proj(a, l2, l1));
    steps.push(Step::new("ma.proj", vec![Arg::S(mat_text(a, &p1)), Arg::S(mat_text(a, &p2))]));
    let (l1n, l2n) = (a.pow(l1, n), a.pow(l2, n));
    let out: Mat = (0..2).map(|i| (0..2).map(|j| {
        let (t1, t2) = (a.mul(&[l1n, p1[i][j]]), a.mul(&[l2n, p2[i][j]]));
        let s = a.add(&[t1, t2]);
        tidy(a, s)
    }).collect()).collect();
    steps.push(Step::new("ma.pow", vec![Arg::E(n), Arg::S(mat_text(a, &out))]));
    Ok(out)
}

/// AX = B for a square A.
pub fn solve_mat(a: &mut Arena, m: &Mat, b: &[Id], steps: &mut Vec<Step>) -> Result<Vec<Id>, MathError> {
    let inv = inverse(a, m, steps)?;
    let col: Mat = b.iter().map(|&v| vec![v]).collect();
    let x = mat_mul(a, &inv, &col)?;
    let x: Vec<Id> = x.into_iter().map(|r| r[0]).collect();
    steps.push(Step::new("ma.solve", vec![Arg::S(pt_text(a, &x))]));
    Ok(x)
}

// ---- affine maps of the plane ---------------------------------------------------------------------

/// x' = ax + by + e, y' = cx + dy + f: its nature from the matrix [a b ; c d].
pub fn affine(a: &mut Arena, ex: Id, ey: Id, steps: &mut Vec<Step>) -> Result<&'static str, MathError> {
    let (cx, cy) = (quad_coeffs(a, ex).ok_or(MathError::Unsupported)?, quad_coeffs(a, ey).ok_or(MathError::Unsupported)?);
    if [0, 1, 2].iter().any(|&i| !cx[i].is_zero() || !cy[i].is_zero()) {
        return Err(MathError::Unsupported);
    }
    let (p, q, r, s, e, f) = (cx[3], cx[4], cy[3], cy[4], cx[5], cy[5]);
    let n = |a: &mut Arena, v: Rat| a.num(v);
    let m: Mat = vec![vec![n(a, p), n(a, q)], vec![n(a, r), n(a, s)]];
    steps.push(Step::new("af.matrix", vec![Arg::S(mat_text(a, &m))]));
    let i = a.i();
    let complex = |a: &mut Arena, re: Rat, im: Rat| {
        let (rn, imn) = (a.num(re), a.num(im));
        let t = a.mul(&[imn, i]);
        a.add(&[rn, t])
    };
    if p == s && q == -r {
        // Direct similarity: z' = (p + ir)z + (e + if)
        let za = complex(a, p, r);
        let zb = complex(a, e, f);
        let z = a.sym(b'z');
        let az = a.mul(&[za, z]);
        let rhs = a.add(&[az, zb]);
        steps.push(Step::new("af.direct", vec![Arg::E(rhs)]));
        let (ca, cb) = (crate::complex::algebraic(a, za)?, crate::complex::algebraic(a, zb)?);
        return crate::complex::transformation(a, ca, cb, steps);
    }
    if p == -s && q == r {
        // Indirect: z' = (p + ir)·z̄ + (e + if)
        let k2 = p * p + r * r;
        let za = complex(a, p, r);
        steps.push(Step::new("af.indirect", vec![Arg::E(za)]));
        if k2 == Rat::ONE {
            // z' = a·z̄ + b with |a| = 1 has fixed points iff a·b̄ + b = 0: then it is the
            // reflection in the line through b/2 at angle θ/2 (θ = arg a); otherwise a
            // glide reflection.
            let (fr, fi) = (p * e + r * f + e, r * e - p * f + f);
            let ca = crate::complex::algebraic(a, za)?;
            let th = crate::complex::argument(a, ca)?;
            let h = a.num(Rat::HALF);
            let half = a.mul(&[h, th]);
            let half = tidy(a, half);
            if fr.is_zero() && fi.is_zero() {
                let (mx, my) = (n(a, e / Rat::int(2)), n(a, f / Rat::int(2)));
                steps.push(Step::new("af.reflection", vec![Arg::S(pt_text(a, &[mx, my])), Arg::E(half)]));
                return Ok("reflection");
            }
            steps.push(Step::new("af.glide", vec![Arg::E(half)]));
            return Ok("glide reflection");
        }
        let k = { let kn = a.num(k2); let s_ = a.sqrt(kn); tidy(a, s_) };
        steps.push(Step::new("af.anti", vec![Arg::E(k)]));
        return Ok("indirect similarity");
    }
    let d = det(a, &m)?;
    steps.push(Step::new("af.other", vec![Arg::E(d)]));
    Ok("affine")
}
