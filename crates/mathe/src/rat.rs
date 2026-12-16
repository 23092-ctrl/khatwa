//! Exact rationals on i128. Overflow panics with `OVERFLOW`; the public API turns
//! that panic into `MathError::Overflow`.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};

pub(crate) const OVERFLOW: &str = "mathe: overflow";

#[inline]
fn ck(v: Option<i128>) -> i128 {
    v.expect(OVERFLOW)
}

pub fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `n / d`, always reduced, `d > 0`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rat {
    n: i128,
    d: i128,
}

impl Rat {
    pub const ZERO: Rat = Rat { n: 0, d: 1 };
    pub const ONE: Rat = Rat { n: 1, d: 1 };
    pub const MINUS_ONE: Rat = Rat { n: -1, d: 1 };
    pub const HALF: Rat = Rat { n: 1, d: 2 };

    pub fn new(n: i128, d: i128) -> Rat {
        assert!(d != 0, "mathe: division by zero");
        let g = gcd(n, d);
        let s = if d < 0 { -1 } else { 1 };
        Rat { n: ck((n / g).checked_mul(s)), d: ck((d / g).checked_mul(s)) }
    }

    pub const fn int(n: i128) -> Rat {
        Rat { n, d: 1 }
    }

    /// Parses `12`, `2.5`, `0.125`.
    pub fn parse_decimal(s: &str) -> Option<Rat> {
        let (int, frac) = s.split_once('.').unwrap_or((s, ""));
        if int.len() + frac.len() > 30 || int.is_empty() && frac.is_empty() {
            return None;
        }
        let digits = format!("{int}{frac}");
        let n: i128 = if digits.is_empty() { 0 } else { digits.parse().ok()? };
        Some(Rat::new(n, 10i128.checked_pow(frac.len() as u32)?))
    }

    pub fn num(self) -> i128 {
        self.n
    }
    pub fn den(self) -> i128 {
        self.d
    }
    pub fn is_int(self) -> bool {
        self.d == 1
    }
    pub fn is_zero(self) -> bool {
        self.n == 0
    }
    pub fn is_neg(self) -> bool {
        self.n < 0
    }
    pub fn abs(self) -> Rat {
        Rat { n: self.n.abs(), d: self.d }
    }
    pub fn recip(self) -> Rat {
        Rat::new(self.d, self.n)
    }

    pub fn pow_i(self, e: i64) -> Rat {
        let base = if e < 0 { self.recip() } else { self };
        let e = u32::try_from(e.unsigned_abs()).expect(OVERFLOW);
        Rat { n: ck(base.n.checked_pow(e)), d: ck(base.d.checked_pow(e)) }
    }

    pub fn to_f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }
}

impl From<i128> for Rat {
    fn from(n: i128) -> Rat {
        Rat::int(n)
    }
}

impl Add for Rat {
    type Output = Rat;
    fn add(self, o: Rat) -> Rat {
        let g = gcd(self.d, o.d);
        let n = ck(ck(self.n.checked_mul(o.d / g)).checked_add(ck(o.n.checked_mul(self.d / g))));
        Rat::new(n, ck((self.d / g).checked_mul(o.d)))
    }
}
impl Sub for Rat {
    type Output = Rat;
    fn sub(self, o: Rat) -> Rat {
        self + -o
    }
}
impl Mul for Rat {
    type Output = Rat;
    fn mul(self, o: Rat) -> Rat {
        // Cross-reduce first to keep intermediate values small.
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        Rat::new(ck((self.n / g1).checked_mul(o.n / g2)), ck((self.d / g2).checked_mul(o.d / g1)))
    }
}
#[allow(clippy::suspicious_arithmetic_impl)]
impl Div for Rat {
    type Output = Rat;
    fn div(self, o: Rat) -> Rat {
        self * o.recip()
    }
}
impl Neg for Rat {
    type Output = Rat;
    fn neg(self) -> Rat {
        Rat { n: ck(self.n.checked_neg()), d: self.d }
    }
}

impl Ord for Rat {
    fn cmp(&self, o: &Rat) -> Ordering {
        ck(self.n.checked_mul(o.d)).cmp(&ck(o.n.checked_mul(self.d)))
    }
}
impl PartialOrd for Rat {
    fn partial_cmp(&self, o: &Rat) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for Rat {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.d == 1 { write!(f, "{}", self.n) } else { write!(f, "{}/{}", self.n, self.d) }
    }
}

/// Exact integer square root, if `n` is a perfect square.
pub fn isqrt_exact(n: i128) -> Option<i128> {
    if n < 0 {
        return None;
    }
    let mut r = (n as f64).sqrt() as i128;
    while r * r > n {
        r -= 1;
    }
    while (r + 1) * (r + 1) <= n {
        r += 1;
    }
    (r * r == n).then_some(r)
}

/// `√n = out · √inside` with the largest square factor taken out (n > 0).
/// Trial division stops at 10⁶, which covers every number a bac exercise produces.
pub fn sqrt_split(n: i128) -> (i128, i128) {
    let (mut out, mut inside, mut p) = (1i128, n, 2i128);
    while p * p <= inside && p <= 1_000_000 {
        while inside % (p * p) == 0 {
            inside /= p * p;
            out *= p;
        }
        p += if p == 2 { 1 } else { 2 };
    }
    (out, inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_is_exact_and_reduced() {
        let a = Rat::new(6, -4);
        assert_eq!((a.num(), a.den()), (-3, 2));
        assert_eq!(Rat::new(1, 3) + Rat::new(1, 6), Rat::HALF);
        assert_eq!(Rat::new(2, 3) * Rat::new(9, 4), Rat::new(3, 2));
        assert_eq!(Rat::new(2, 3).pow_i(-2), Rat::new(9, 4));
        assert!(Rat::new(-1, 2) < Rat::new(-1, 3));
        assert_eq!(Rat::parse_decimal("2.25"), Some(Rat::new(9, 4)));
        assert_eq!(Rat::parse_decimal(".5"), Some(Rat::HALF));
    }

    #[test]
    fn square_roots() {
        assert_eq!(isqrt_exact(144), Some(12));
        assert_eq!(isqrt_exact(145), None);
        assert_eq!(sqrt_split(12), (2, 3));
        assert_eq!(sqrt_split(72), (6, 2));
        assert_eq!(sqrt_split(7), (1, 7));
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn overflow_panics() {
        let _ = Rat::int(i128::MAX) + Rat::ONE;
    }
}
