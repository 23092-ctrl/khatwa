//! Training data for the misconception model. Each template writes a step three ways: the line
//! before, a correct next line, and the next line a student with one specific misconception
//! writes. The engine keeps a sample only when the correct line is valid and the wrong one is
//! not, so every label is a real, checked mistake.
//!
//! Templates whose name ends in `_h` are held out: they appear only in the test split, so the
//! test measures step shapes the model has never seen.

use crate::analyze::analyze;
use crate::check::Verdict;
use crate::labels::{ALL, Label};
use crate::line::normalize;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform in [lo, hi].
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
    /// Non-zero, in [-9, 9].
    pub fn nz(&mut self) -> i64 {
        loop {
            let v = self.range(-9, 9);
            if v != 0 {
                return v;
            }
        }
    }
    pub fn pos(&mut self, lo: i64, hi: i64) -> i64 {
        self.range(lo, hi)
    }
    pub fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[(self.next() % xs.len() as u64) as usize]
    }
}

/// A sum of terms `(coefficient, unknown part)`, written the way students do: `3x - 2`, `-x + 5`.
fn sum(terms: &[(i64, &str)]) -> String {
    let mut s = String::new();
    for &(c, v) in terms {
        if c == 0 {
            continue;
        }
        let sign = if c < 0 { "-" } else { "+" };
        let mag = c.abs();
        let body = if v.is_empty() {
            mag.to_string()
        } else if mag == 1 {
            v.to_string()
        } else {
            format!("{mag}{v}")
        };
        s.push_str(sign);
        s.push_str(&body);
    }
    let s = s.strip_prefix('+').map(str::to_string).unwrap_or(s);
    if s.is_empty() { "0".into() } else { s }
}

/// A coefficient in front of a bracket: `3`, `-`, `` for 1.
fn co(c: i64) -> String {
    match c {
        1 => String::new(),
        -1 => "-".into(),
        c => c.to_string(),
    }
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// `p/q` reduced, as text: `5/3`, `-2`, `(-5/3)` when `paren`.
fn frac(p: i64, q: i64, paren: bool) -> String {
    let g = gcd(p, q).max(1);
    let (mut p, mut q) = (p / g, q / g);
    if q < 0 {
        p = -p;
        q = -q;
    }
    if q == 1 {
        return p.to_string();
    }
    if paren { format!("({p}/{q})") } else { format!("{p}/{q}") }
}

type Triple = (String, String, String);

pub struct Template {
    pub name: &'static str,
    pub label: Label,
    pub make: fn(&mut Rng) -> Option<Triple>,
}

fn t(b: String, c: String, w: String) -> Option<Triple> {
    Some((b, c, w))
}

macro_rules! tpl {
    ($name:expr, $label:ident, $f:expr) => {
        Template { name: $name, label: Label::$label, make: $f }
    };
}

pub const TEMPLATES: &[Template] = &[
    // a(x+b) = c  →  ax + ab = c, not ax + b = c
    tpl!("distrib_eq", DistribFirst, |r| {
        let (a, b, c) = (r.nz(), r.nz(), r.nz());
        let br = sum(&[(1, "x"), (b, "")]);
        t(format!("{}({br})={c}", co(a)), format!("{}={c}", sum(&[(a, "x"), (a * b, "")])), format!("{}={c}", sum(&[(a, "x"), (b, "")])))
    }),
    tpl!("distrib_expr", DistribFirst, |r| {
        let (a, b, c, d) = (r.nz(), r.nz(), r.nz(), r.nz());
        let br = sum(&[(b, "x"), (c, "")]);
        t(format!("{}({br}){d:+}", co(a)),
          format!("={}", sum(&[(a * b, "x"), (a * c + d, "")])),
          format!("={}", sum(&[(a * b, "x"), (c + d, "")])))
    }),
    tpl!("distrib_minus", DistribFirst, |r| {
        let (b, c) = (r.nz(), r.nz());
        let br = sum(&[(1, "x"), (b, "")]);
        t(format!("-({br})={c}"), format!("{}={c}", sum(&[(-1, "x"), (-b, "")])), format!("{}={c}", sum(&[(-1, "x"), (b, "")])))
    }),
    tpl!("distrib_right", DistribFirst, |r| {
        let (a, b, c) = (r.pos(2, 9), r.nz(), r.nz());
        let br = sum(&[(1, "x"), (b, "")]);
        t(format!("{c}={a}({br})"), format!("{c}={}", sum(&[(a, "x"), (a * b, "")])), format!("{c}={}", sum(&[(a, "x"), (b, "")])))
    }),
    tpl!("distrib_coef_x", DistribFirst, |r| {
        let (a, b, c, d) = (r.pos(2, 9), r.pos(2, 9), r.nz(), r.nz());
        let br = sum(&[(b, "x"), (c, "")]);
        t(format!("{a}({br})={d}"), format!("{}={d}", sum(&[(a * b, "x"), (a * c, "")])), format!("{}={d}", sum(&[(a * b, "x"), (c, "")])))
    }),
    tpl!("distrib_two_h", DistribFirst, |r| {
        let (a, b, c, d, e) = (r.nz(), r.nz(), r.nz(), r.nz(), r.nz());
        let (p, q) = (sum(&[(1, "x"), (b, "")]), sum(&[(1, "x"), (d, "")]));
        let rhs = |k: i64| sum(&[(a, "x"), (a * b, ""), (c, "x"), (k, "")]);
        t(format!("{}({p}){}{}({q})={e}", co(a), if c > 0 { "+" } else { "" }, co(c)), format!("{}={e}", rhs(c * d)), format!("{}={e}", rhs(d)))
    }),
    // ax + b = c  →  ax = c - b, not ax = c + b
    tpl!("move_const", SignMove, |r| {
        let (a, b, c) = (r.nz(), r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(a, "x"), (b, "")])), format!("{}={}", sum(&[(a, "x")]), c - b), format!("{}={}", sum(&[(a, "x")]), c + b))
    }),
    tpl!("move_x", SignMove, |r| {
        let (a, b, c) = (r.nz(), r.nz(), r.nz());
        t(format!("{}={}", sum(&[(a, "x")]), sum(&[(b, "x"), (c, "")])), format!("{}={c}", sum(&[(a - b, "x")])), format!("{}={c}", sum(&[(a + b, "x")])))
    }),
    tpl!("move_both", SignMove, |r| {
        let (a, b, c, d) = (r.nz(), r.nz(), r.nz(), r.nz());
        let wrong = if r.next() % 2 == 0 { (a + c, d - b) } else { (a - c, d + b) };
        t(format!("{}={}", sum(&[(a, "x"), (b, "")]), sum(&[(c, "x"), (d, "")])),
          format!("{}={}", sum(&[(a - c, "x")]), d - b),
          format!("{}={}", sum(&[(wrong.0, "x")]), wrong.1))
    }),
    tpl!("move_square", SignMove, |r| {
        let (a, b, c) = (r.nz(), r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(a, "x^2"), (b, "")])), format!("{}={}", sum(&[(a, "x^2")]), c - b), format!("{}={}", sum(&[(a, "x^2")]), c + b))
    }),
    tpl!("move_const_minus_x", SignMove, |r| {
        let (a, c) = (r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(a, ""), (-1, "x")])), format!("-x={}", c - a), format!("-x={}", c + a))
    }),
    tpl!("move_const_left_h", SignMove, |r| {
        let (a, b, c) = (r.nz(), r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(b, ""), (a, "x")])), format!("{}={}", sum(&[(a, "x")]), c - b), format!("{}={}", sum(&[(a, "x")]), c + b))
    }),
    // ax + b = c  →  x + b/a = c/a, not x + b = c/a
    tpl!("divide_lin", DivideOneTerm, |r| {
        let (a, b, c) = (r.pos(2, 9) * r.pick(&[1, -1]), r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(a, "x"), (b, "")])), format!("x+{}={}", frac(b, a, true), frac(c, a, true)), format!("x+{}={}", b, frac(c, a, true)))
    }),
    tpl!("divide_factor", DivideOneTerm, |r| {
        let (a, b, c) = (r.pos(2, 9), r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(a, "x"), (a * b, "")])), format!("{}={}", sum(&[(1, "x"), (b, "")]), frac(c, a, false)), format!("{}={}", sum(&[(1, "x"), (a * b, "")]), frac(c, a, false)))
    }),
    tpl!("divide_quad", DivideOneTerm, |r| {
        let (a, b, c) = (r.pos(2, 9), r.nz(), r.nz());
        t(format!("{}={c}", sum(&[(a, "x^2"), (b, "x")])), format!("x^2+{}x={}", frac(b, a, true), frac(c, a, true)), format!("{}={}", sum(&[(1, "x^2"), (b, "x")]), frac(c, a, true)))
    }),
    tpl!("divide_minus", DivideOneTerm, |r| {
        let (a, b, c) = (r.pos(2, 9), r.pos(1, 9), r.nz());
        t(format!("{}={c}", sum(&[(a, "x"), (-a * b, "")])), format!("{}={}", sum(&[(1, "x"), (-b, "")]), frac(c, a, false)), format!("{}={}", sum(&[(1, "x"), (-a * b, "")]), frac(c, a, false)))
    }),
    tpl!("divide_x_right_h", DivideOneTerm, |r| {
        let (a, b, c) = (r.pos(2, 9), r.nz(), r.nz());
        t(format!("{}={}", sum(&[(a, "x"), (b, "")]), sum(&[(c, "x")])), format!("x+{}={}x", frac(b, a, true), frac(c, a, true)), format!("x+{}={}x", b, frac(c, a, true)))
    }),
    // (x + a)² = x² + 2ax + a², not x² + a²
    tpl!("square_expr", SquareSum, |r| {
        let a = r.nz();
        t(format!("({})^2", sum(&[(1, "x"), (a, "")])), format!("={}", sum(&[(1, "x^2"), (2 * a, "x"), (a * a, "")])), format!("={}", sum(&[(1, "x^2"), (a * a, "")])))
    }),
    tpl!("square_eq", SquareSum, |r| {
        let (a, c) = (r.nz(), r.nz());
        let k = if r.next() % 2 == 0 { a * a } else { -(a * a) };
        t(format!("({})^2={c}", sum(&[(1, "x"), (a, "")])), format!("{}={c}", sum(&[(1, "x^2"), (2 * a, "x"), (a * a, "")])), format!("{}={c}", sum(&[(1, "x^2"), (k, "")])))
    }),
    tpl!("square_coef", SquareSum, |r| {
        let (a, b) = (r.pos(2, 6), r.nz());
        t(format!("({})^2", sum(&[(a, "x"), (b, "")])), format!("={}", sum(&[(a * a, "x^2"), (2 * a * b, "x"), (b * b, "")])), format!("={}", sum(&[(a * a, "x^2"), (b * b, "")])))
    }),
    tpl!("square_minus_expr", SquareSum, |r| {
        let a = r.pos(1, 9);
        t(format!("(x-{a})^2"), format!("={}", sum(&[(1, "x^2"), (-2 * a, "x"), (a * a, "")])), format!("={}", sum(&[(1, "x^2"), (-(a * a), "")])))
    }),
    tpl!("square_const_first_h", SquareSum, |r| {
        let a = r.pos(1, 9);
        t(format!("({a}+x)^2"), format!("={}", sum(&[(a * a, ""), (2 * a, "x"), (1, "x^2")])), format!("={}", sum(&[(a * a, ""), (1, "x^2")])))
    }),
    // √(a + b) = √a + √b
    tpl!("sqrt_numbers", SqrtSum, |r| {
        let (a, b) = (r.pos(1, 9), r.pos(1, 9));
        t(format!("sqrt({}+{})", a * a, b * b), format!("=sqrt({})", a * a + b * b), format!("={}", a + b))
    }),
    tpl!("sqrt_x", SqrtSum, |r| {
        let a = r.pos(1, 9);
        t(format!("sqrt(x^2+{})", a * a), format!("=sqrt({}+x^2)", a * a), format!("=x+{a}"))
    }),
    tpl!("sqrt_eq", SqrtSum, |r| {
        // b > a, so the wrong line still has a solution (a different one), not none at all.
        let a = r.pos(1, 9);
        let b = a + r.pos(1, 8);
        t(format!("sqrt(x+{})={b}", a * a), format!("x+{}={}", a * a, b * b), format!("sqrt(x)+{a}={b}"))
    }),
    tpl!("sqrt_eq_numbers", SqrtSum, |r| {
        let (a, b) = (r.pos(1, 9), r.pos(1, 9));
        let n = a * a + b * b;
        t(format!("x=sqrt({}+{})", a * a, b * b), format!("x=sqrt({n})"), format!("x={}", a + b))
    }),
    tpl!("sqrt_coef_h", SqrtSum, |r| {
        let (a, b) = (r.pos(2, 9), r.pos(1, 9));
        t(format!("sqrt({}x^2+{})", a * a, b * b), format!("=sqrt({}+{}x^2)", b * b, a * a), format!("={a}x+{b}"))
    }),
    // a/b + c/d = (a + c)/(b + d)
    tpl!("frac_numbers", FracAdd, |r| {
        let (a, b, c, d) = (r.pos(1, 9), r.pos(2, 9), r.pos(1, 9), r.pos(2, 9));
        t(format!("{a}/{b}+{c}/{d}"), format!("={}", frac(a * d + b * c, b * d, false)), format!("={}/{}", a + c, b + d))
    }),
    tpl!("frac_unit_x", FracAdd, |r| {
        let a = r.pos(2, 9);
        t(format!("1/x+1/{a}"), format!("=(x+{a})/({a}x)"), format!("=2/(x+{a})"))
    }),
    tpl!("frac_same_den", FracAdd, |r| {
        let (a, b) = (r.pos(1, 9), r.pos(1, 9));
        t(format!("{a}/x+{b}/x"), format!("={}/x", a + b), format!("={}/(2x)", a + b))
    }),
    tpl!("frac_x_over", FracAdd, |r| {
        let (a, b) = (r.pos(2, 9), r.pos(2, 9));
        if a == b {
            return None;
        }
        t(format!("x/{a}+x/{b}"), format!("={}x/{}", a + b, a * b), format!("=2x/{}", a + b))
    }),
    tpl!("frac_binomial_h", FracAdd, |r| {
        let (a, b) = (r.pos(1, 9), r.pos(1, 9));
        t(format!("{a}/(x+1)+{b}/(x+2)"), format!("=({}x+{})/((x+1)(x+2))", a + b, 2 * a + b), format!("={}/(2x+3)", a + b))
    }),
    // xᵃ·xᵇ = xᵃᵇ, (xᵃ)ᵇ = xᵃ⁺ᵇ
    tpl!("exp_product", Exponent, |r| {
        let (a, b) = (r.pos(2, 6), r.pos(2, 6));
        t(format!("x^{a}*x^{b}"), format!("=x^{}", a + b), format!("=x^{}", a * b))
    }),
    tpl!("exp_power", Exponent, |r| {
        let (a, b) = (r.pos(2, 6), r.pos(2, 6));
        t(format!("(x^{a})^{b}"), format!("=x^{}", a * b), format!("=x^{}", a + b))
    }),
    tpl!("exp_quotient", Exponent, |r| {
        let (b, k) = (r.pos(2, 4), r.pos(2, 3));
        let a = b * k;
        t(format!("x^{a}/x^{b}"), format!("=x^{}", a - b), format!("=x^{k}"))
    }),
    tpl!("exp_times_x", Exponent, |r| {
        let a = r.pos(2, 7);
        t(format!("x^{a}*x"), format!("=x^{}", a + 1), format!("=x^{a}"))
    }),
    tpl!("exp_e_h", Exponent, |r| {
        let (a, b) = (r.pos(2, 6), r.pos(2, 6));
        t(format!("e^({a}x)*e^({b}x)"), format!("=e^({}x)", a + b), format!("=e^({}x)", a * b))
    }),
    // (x + a)/(x + b) = a/b: cancelling a term, not a factor
    tpl!("cancel_binomials", CancelTerm, |r| {
        let (a, b) = (r.pos(1, 9), r.pos(2, 9));
        t(format!("(x+{a})/(x+{b})"), format!("=({a}+x)/({b}+x)"), format!("={}", frac(a, b, false)))
    }),
    tpl!("cancel_x", CancelTerm, |r| {
        let a = r.pos(2, 9);
        t(format!("(x+{a})/x"), format!("=1+{a}/x"), format!("={}", 1 + a))
    }),
    tpl!("cancel_square", CancelTerm, |r| {
        let a = r.pos(2, 9);
        t(format!("(x^2+{a})/x^2"), format!("=1+{a}/x^2"), format!("={a}"))
    }),
    tpl!("cancel_squares", CancelTerm, |r| {
        let (a, b) = (r.pos(1, 9), r.pos(2, 9));
        if a == b {
            return None;
        }
        t(format!("(x^2+{a})/(x^2+{b})"), format!("=({a}+x^2)/({b}+x^2)"), format!("={}", frac(a, b, false)))
    }),
    tpl!("cancel_coef_h", CancelTerm, |r| {
        let (a, b, c) = (r.pos(2, 9), r.pos(1, 9), r.pos(1, 9));
        if b == c {
            return None;
        }
        t(format!("({a}x+{b})/({a}x+{c})"), format!("=({b}+{a}x)/({c}+{a}x)"), format!("={}", frac(b, c, false)))
    }),
    // Chain rule forgotten: the inner derivative is missing.
    tpl!("chain_power", ChainRule, |r| {
        let (a, b, n) = (r.pos(2, 9) * r.pick(&[1, -1]), r.nz(), r.pos(2, 5));
        let u = sum(&[(a, "x"), (b, "")]);
        t(format!("f(x)=({u})^{n}"), format!("f'(x)={}({u})^{}", n * a, n - 1), format!("f'(x)={n}({u})^{}", n - 1))
    }),
    tpl!("chain_exp", ChainRule, |r| {
        let a = r.pos(2, 9) * r.pick(&[1, -1]);
        t(format!("f(x)=e^({a}x)"), format!("f'(x)={a}e^({a}x)"), format!("f'(x)=e^({a}x)"))
    }),
    tpl!("chain_ln", ChainRule, |r| {
        let (a, b) = (r.pos(2, 9), r.nz());
        let u = sum(&[(a, "x"), (b, "")]);
        t(format!("f(x)=ln({u})"), format!("f'(x)={a}/({u})"), format!("f'(x)=1/({u})"))
    }),
    tpl!("chain_sin", ChainRule, |r| {
        let a = r.pos(2, 9);
        t(format!("f(x)=sin({a}x)"), format!("f'(x)={a}cos({a}x)"), format!("f'(x)=cos({a}x)"))
    }),
    tpl!("chain_exp_linear", ChainRule, |r| {
        let (a, b) = (r.pos(2, 9), r.nz());
        let u = sum(&[(a, "x"), (b, "")]);
        t(format!("f(x)=e^({u})"), format!("f'(x)={a}e^({u})"), format!("f'(x)=e^({u})"))
    }),
    tpl!("chain_sqrt_h", ChainRule, |r| {
        let (a, b) = (r.pos(2, 9), r.pos(1, 9));
        let u = sum(&[(a, "x"), (b, "")]);
        t(format!("f(x)=sqrt({u})"), format!("f'(x)={a}/(2sqrt({u}))"), format!("f'(x)=1/(2sqrt({u}))"))
    }),
    // (uv)' = u'v'
    tpl!("product_exp", ProductRule, |r| {
        let (a, b) = (r.pos(2, 9), r.nz());
        let u = sum(&[(a, "x"), (b, "")]);
        t(format!("f(x)=({u})e^x"), format!("f'(x)={a}e^x+({u})e^x"), format!("f'(x)={a}e^x"))
    }),
    tpl!("product_xln", ProductRule, |r| {
        let a = r.pos(1, 9);
        t(format!("f(x)={}xln(x)", co(a)), format!("f'(x)={}ln(x)+{a}", co(a)), format!("f'(x)={a}/x"))
    }),
    tpl!("product_binomials", ProductRule, |r| {
        let (a, b, c, d) = (r.pos(1, 9), r.nz(), r.pos(1, 9), r.nz());
        let (u, v) = (sum(&[(a, "x"), (b, "")]), sum(&[(c, "x"), (d, "")]));
        t(format!("f(x)=({u})({v})"), format!("f'(x)={a}({v})+{c}({u})"), format!("f'(x)={}", a * c))
    }),
    tpl!("product_x_exp_neg", ProductRule, |r| {
        let a = r.pos(2, 9);
        t(format!("f(x)=xe^({a}x)"), format!("f'(x)=e^({a}x)+{a}xe^({a}x)"), format!("f'(x)={a}e^({a}x)"))
    }),
    tpl!("product_x2exp_h", ProductRule, |r| {
        let a = r.pos(1, 9);
        t(format!("f(x)={}x^2e^x", co(a)), format!("f'(x)={}xe^x+{}x^2e^x", 2 * a, co(a)), format!("f'(x)={}xe^x", 2 * a))
    }),
    // Basic rules: power, constants, 1/x.
    tpl!("deriv_power", BasicDeriv, |r| {
        let (a, n) = (r.nz(), r.pos(2, 6));
        let wrong = if r.next() % 2 == 0 { format!("{}x^{n}", n * a) } else { format!("{}x^{}", a, n - 1) };
        t(format!("f(x)={}x^{n}", co(a)), format!("f'(x)={}x^{}", n * a, n - 1).replace("x^1", "x"), format!("f'(x)={wrong}"))
    }),
    tpl!("deriv_constant", BasicDeriv, |r| {
        let (a, b, c) = (r.nz(), r.nz(), r.nz());
        t(format!("f(x)={}", sum(&[(a, "x^2"), (b, "x"), (c, "")])), format!("f'(x)={}", sum(&[(2 * a, "x"), (b, "")])), format!("f'(x)={}", sum(&[(2 * a, "x"), (b, ""), (c, "")])))
    }),
    tpl!("deriv_inverse", BasicDeriv, |r| {
        let a = r.nz();
        t(format!("f(x)={a}/x"), format!("f'(x)={}/x^2", -a), format!("f'(x)={a}/x^2"))
    }),
    tpl!("deriv_cubic", BasicDeriv, |r| {
        let (a, b) = (r.nz(), r.nz());
        t(format!("f(x)={}", sum(&[(a, "x^3"), (b, "x")])), format!("f'(x)={}", sum(&[(3 * a, "x^2"), (b, "")])), format!("f'(x)={}", sum(&[(3 * a, "x^3"), (b, "")])))
    }),
    tpl!("deriv_sqrt_h", BasicDeriv, |r| {
        let a = r.pos(2, 9);
        t(format!("f(x)={a}sqrt(x)"), format!("f'(x)={a}/(2sqrt(x))"), format!("f'(x)={a}/sqrt(x)"))
    }),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub before: String,
    pub after: String,
    /// The engine's correction of `after`: what the model compares the student's line with.
    pub fix: String,
    pub label: Label,
    pub template: &'static str,
}

/// The step is wrong and the engine says so: line 1 is the first wrong step.
fn engine_wrong(b: &str, w: &str) -> bool {
    analyze(&[b, w]).first_wrong == Some(1)
}

fn engine_right(b: &str, c: &str) -> bool {
    let r = analyze(&[b, c]);
    r.first_wrong.is_none() && r.lines.get(1).is_some_and(|l| l.verdict == Verdict::Valid)
}

/// One number of `s` changed by ±1 or ±2. Exponents are left alone: changing one is a different mistake.
fn slip(r: &mut Rng, s: &str) -> Option<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let st = i;
            while i < cs.len() && cs[i].is_ascii_digit() {
                i += 1;
            }
            if st == 0 || cs[st - 1] != '^' {
                runs.push((st, i));
            }
        } else {
            i += 1;
        }
    }
    if runs.is_empty() {
        return None;
    }
    let (st, en) = runs[(r.next() % runs.len() as u64) as usize];
    let v: i64 = cs[st..en].iter().collect::<String>().parse().ok()?;
    let nv = v + r.pick(&[-2, -1, 1, 2]);
    if nv < 0 || nv == v {
        return None;
    }
    let head: String = cs[..st].iter().collect();
    let tail: String = cs[en..].iter().collect();
    Some(format!("{head}{nv}{tail}"))
}

/// Mistakes outside the taught list. `drop` is held out.
fn unnamed(r: &mut Rng, c: &str, heldout: bool) -> Option<String> {
    let op = if heldout { "drop" } else { r.pick(&["scale", "swap"]) };
    match op {
        "scale" => {
            let (l, rhs) = c.split_once('=')?;
            let k = r.pos(2, 5);
            if l.is_empty() {
                Some(format!("={k}({rhs})"))
            } else if l.contains("(x)") {
                None
            } else {
                Some(format!("{k}({l})={rhs}"))
            }
        }
        "swap" => {
            let nums: Vec<(usize, char)> = c.char_indices().filter(|(i, ch)| ch.is_ascii_digit() && (*i == 0 || !c[..*i].ends_with('^'))).collect();
            if nums.len() < 2 {
                return None;
            }
            let (i, a) = nums[0];
            let (j, b) = nums[nums.len() - 1];
            if a == b {
                return None;
            }
            let mut v: Vec<char> = c.chars().collect();
            let (ci, cj) = (c[..i].chars().count(), c[..j].chars().count());
            v[ci] = b;
            v[cj] = a;
            Some(v.into_iter().collect())
        }
        _ => {
            // Drop the last term of the right side (or of the expression).
            let (l, rhs) = c.split_once('=').unwrap_or(("", c));
            let cut = rhs.rfind(['+', '-']).filter(|&p| p > 0)?;
            let depth: i32 = rhs[..cut].chars().map(|ch| match ch {
                '(' => 1,
                ')' => -1,
                _ => 0,
            }).sum();
            if depth != 0 {
                return None;
            }
            Some(format!("{l}={}", &rhs[..cut]))
        }
    }
}

fn allowed(t: &Template, heldout: bool) -> bool {
    t.name.ends_with("_h") == heldout
}

/// `n` samples, labels in turn. `heldout` selects the held-out templates instead of the training ones.
pub fn generate(seed: u64, n: usize, heldout: bool) -> Vec<Sample> {
    let mut r = Rng::new(seed);
    let mut out = Vec::with_capacity(n);
    let mut k = 0usize;
    let mut tries = 0usize;
    while out.len() < n && tries < n * 50 {
        tries += 1;
        let label = ALL[k % ALL.len()];
        let base: Vec<&Template> = TEMPLATES
            .iter()
            .filter(|t| allowed(t, heldout))
            .filter(|t| match label {
                Label::ArithSlip | Label::Other => true,
                l => t.label == l,
            })
            .collect();
        let tpl = base[(r.next() % base.len() as u64) as usize];
        let Some((b, c, w)) = (tpl.make)(&mut r) else { continue };
        let (b, c) = (normalize(&b), normalize(&c));
        let w = match label {
            Label::ArithSlip => slip(&mut r, &c),
            Label::Other => unnamed(&mut r, &c, heldout),
            _ => Some(normalize(&w)),
        };
        let Some(w) = w else { continue };
        if w == c || !engine_right(&b, &c) || !engine_wrong(&b, &w) {
            continue;
        }
        let template = match label {
            Label::ArithSlip => "slip",
            Label::Other => if heldout { "unnamed_h" } else { "unnamed" },
            _ => tpl.name,
        };
        let fix = normalize(&analyze(&[&b, &w]).correction.unwrap_or_default());
        out.push(Sample { before: b, after: w, fix, label, template });
        k += 1;
    }
    out
}

/// One JSON line: {"before":…,"after":…,"label":…,"template":…}.
pub fn to_json(s: &Sample) -> String {
    let esc = |t: &str| t.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "{{\"before\":\"{}\",\"after\":\"{}\",\"fix\":\"{}\",\"label\":\"{}\",\"template\":\"{}\"}}",
        esc(&s.before),
        esc(&s.after),
        esc(&s.fix),
        s.label.code(),
        s.template
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn gen_every_template_produces_checked_samples() {
        // Each template, on its own: the correct line is valid and the wrong one is caught.
        for tpl in TEMPLATES {
            let mut r = Rng::new(7);
            let mut ok = 0;
            for _ in 0..40 {
                let Some((b, c, w)) = (tpl.make)(&mut r) else { continue };
                let (b, c, w) = (normalize(&b), normalize(&c), normalize(&w));
                if engine_right(&b, &c) && engine_wrong(&b, &w) {
                    ok += 1;
                }
            }
            assert!(ok >= 20, "{}: only {ok}/40 usable", tpl.name);
        }
    }

    #[test]
    fn gen_samples_cover_labels_and_are_wrong() {
        let s = generate(1, 500, false);
        assert_eq!(s.len(), 500);
        let labels: HashSet<_> = s.iter().map(|x| x.label).collect();
        assert_eq!(labels.len(), ALL.len());
        for x in &s {
            assert_eq!(analyze(&[&x.before, &x.after]).first_wrong, Some(1), "{x:?}");
            assert!(!x.template.ends_with("_h"));
        }
    }

    #[test]
    fn gen_heldout_uses_only_heldout_templates() {
        let s = generate(2, 260, true);
        assert_eq!(s.len(), 260);
        assert!(s.iter().all(|x| x.template.ends_with("_h") || x.template == "slip"));
        let labels: HashSet<_> = s.iter().map(|x| x.label).collect();
        assert_eq!(labels.len(), ALL.len());
    }
}
