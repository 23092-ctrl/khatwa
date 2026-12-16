//! A line as the student wrote it, without simplification: `x^3*x^4` stays a product of two
//! powers and `3(x-2)` keeps its bracket. The buggy rules rewrite this tree, and the engine
//! then compares the result with what the student wrote.

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Num(String),
    X,
    /// `e`, `pi`
    Const(String),
    Neg(Box<T>),
    /// Terms of a sum; a subtraction is a `Neg` term.
    Add(Vec<T>),
    /// Factors of a product, explicit or implicit.
    Mul(Vec<T>),
    Div(Box<T>, Box<T>),
    Pow(Box<T>, Box<T>),
    /// `ln`, `exp`, `sqrt`, `sin`, `cos`, `tan`, `abs`
    Call(String, Box<T>),
    /// Brackets the student wrote.
    Group(Box<T>),
}

const FUNS: [&str; 8] = ["sqrt", "ln", "log", "exp", "sin", "cos", "tan", "abs"];

struct P {
    c: Vec<char>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn eat(&mut self, ch: char) -> bool {
        if self.peek() == Some(ch) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn word(&mut self) -> Option<String> {
        for f in FUNS {
            let w: Vec<char> = f.chars().collect();
            if self.c[self.i..].starts_with(&w) {
                self.i += w.len();
                return Some(f.to_string());
            }
        }
        None
    }

    fn expr(&mut self) -> Option<T> {
        let mut terms = vec![];
        let first_neg = self.eat('-');
        if !first_neg {
            self.eat('+');
        }
        let t = self.term()?;
        terms.push(if first_neg { T::Neg(Box::new(t)) } else { t });
        loop {
            if self.eat('+') {
                terms.push(self.term()?);
            } else if self.eat('-') {
                terms.push(T::Neg(Box::new(self.term()?)));
            } else {
                break;
            }
        }
        Some(if terms.len() == 1 { terms.pop()? } else { T::Add(terms) })
    }

    fn starts_base(&self) -> bool {
        matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '.' || c == 'x' || c == '(' || c == 'e' || c == 'p' || c == '√'
            || FUNS.iter().any(|f| self.c[self.i..].starts_with(&f.chars().collect::<Vec<_>>())))
    }

    fn term(&mut self) -> Option<T> {
        let mut acc = self.factor()?;
        loop {
            if self.eat('*') {
                let f = self.factor()?;
                acc = mul(acc, f);
            } else if self.eat('/') {
                let f = self.factor()?;
                acc = T::Div(Box::new(acc), Box::new(f));
            } else if self.starts_base() {
                let f = self.factor()?;
                acc = mul(acc, f);
            } else {
                return Some(acc);
            }
        }
    }

    fn factor(&mut self) -> Option<T> {
        if self.eat('-') {
            return Some(T::Neg(Box::new(self.factor()?)));
        }
        let b = self.base()?;
        if self.eat('^') {
            let e = if self.eat('-') { T::Neg(Box::new(self.factor()?)) } else { self.factor()? };
            return Some(T::Pow(Box::new(b), Box::new(e)));
        }
        Some(b)
    }

    fn base(&mut self) -> Option<T> {
        let c = self.peek()?;
        if c.is_ascii_digit() || c == '.' {
            let st = self.i;
            while matches!(self.peek(), Some(d) if d.is_ascii_digit() || d == '.') {
                self.i += 1;
            }
            return Some(T::Num(self.c[st..self.i].iter().collect()));
        }
        if self.eat('(') {
            let e = self.expr()?;
            self.eat(')').then_some(())?;
            return Some(T::Group(Box::new(e)));
        }
        if self.eat('√') {
            return Some(T::Call("sqrt".into(), Box::new(self.factor()?)));
        }
        if let Some(f) = self.word() {
            let arg = if self.peek() == Some('(') { self.base()? } else { self.factor()? };
            let arg = match arg {
                T::Group(inner) => *inner,
                a => a,
            };
            return Some(T::Call(f, Box::new(arg)));
        }
        if self.eat('x') {
            return Some(T::X);
        }
        if self.c[self.i..].starts_with(&['p', 'i']) {
            self.i += 2;
            return Some(T::Const("pi".into()));
        }
        if self.eat('e') {
            return Some(T::Const("e".into()));
        }
        None
    }
}

fn mul(a: T, b: T) -> T {
    match a {
        T::Mul(mut v) => {
            v.push(b);
            T::Mul(v)
        }
        a => T::Mul(vec![a, b]),
    }
}

/// Parses a normalized expression (see `line::normalize`).
pub fn parse(s: &str) -> Option<T> {
    let mut p = P { c: s.chars().collect(), i: 0 };
    let t = p.expr()?;
    (p.i == p.c.len()).then_some(t)
}

/// Prints with brackets wherever they could matter, for the engine to read back.
pub fn print(t: &T) -> String {
    match t {
        T::Num(n) => n.clone(),
        T::X => "x".into(),
        T::Const(c) => c.clone(),
        T::Neg(a) => format!("-({})", print(a)),
        T::Add(v) => v.iter().map(|x| format!("({})", print(x))).collect::<Vec<_>>().join("+"),
        T::Mul(v) => v.iter().map(|x| format!("({})", print(x))).collect::<Vec<_>>().join("*"),
        T::Div(a, b) => format!("({})/({})", print(a), print(b)),
        T::Pow(a, b) => format!("({})^({})", print(a), print(b)),
        T::Call(f, a) => format!("{f}({})", print(a)),
        T::Group(a) => format!("({})", print(a)),
    }
}

/// Without the brackets the student wrote around the whole thing.
pub fn ungroup(t: &T) -> &T {
    match t {
        T::Group(a) => ungroup(a),
        t => t,
    }
}

/// Top-level terms of a sum (one term when it is not a sum).
pub fn terms(t: &T) -> Vec<T> {
    match ungroup(t) {
        T::Add(v) => v.clone(),
        t => vec![t.clone()],
    }
}

pub fn sum(v: Vec<T>) -> T {
    match v.len() {
        0 => T::Num("0".into()),
        1 => v.into_iter().next().unwrap_or(T::Num("0".into())),
        _ => T::Add(v),
    }
}

pub fn neg(t: T) -> T {
    match t {
        T::Neg(a) => *a,
        t => T::Neg(Box::new(t)),
    }
}

/// Every way of replacing one node of `t` by one of `f(node)`'s results, depth first.
pub fn rewrite_one(t: &T, f: &dyn Fn(&T) -> Vec<T>) -> Vec<T> {
    let mut out = f(t);
    let wrap1 = |a: &T, k: &dyn Fn(T) -> T| rewrite_one(a, f).into_iter().map(k).collect::<Vec<_>>();
    match t {
        T::Neg(a) => out.extend(wrap1(a, &|x| T::Neg(Box::new(x)))),
        T::Group(a) => out.extend(wrap1(a, &|x| T::Group(Box::new(x)))),
        T::Call(n, a) => out.extend(wrap1(a, &|x| T::Call(n.clone(), Box::new(x)))),
        T::Pow(a, b) => {
            out.extend(wrap1(a, &|x| T::Pow(Box::new(x), b.clone())));
            out.extend(wrap1(b, &|x| T::Pow(a.clone(), Box::new(x))));
        }
        T::Div(a, b) => {
            out.extend(wrap1(a, &|x| T::Div(Box::new(x), b.clone())));
            out.extend(wrap1(b, &|x| T::Div(a.clone(), Box::new(x))));
        }
        T::Add(v) | T::Mul(v) => {
            for (i, k) in v.iter().enumerate() {
                for r in rewrite_one(k, f) {
                    let mut w = v.clone();
                    w[i] = r;
                    out.push(if matches!(t, T::Add(_)) { T::Add(w) } else { T::Mul(w) });
                }
            }
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Verdict, check_step};
    use crate::line::classify;

    fn same(a: &str, b: &str) -> bool {
        check_step(&classify(a), &classify(&format!("={b}")), &Default::default()) == Verdict::Valid
    }

    #[test]
    fn syntax_keeps_structure() {
        assert_eq!(parse("x^3*x^4"), Some(T::Mul(vec![T::Pow(Box::new(T::X), Box::new(T::Num("3".into()))), T::Pow(Box::new(T::X), Box::new(T::Num("4".into())))])));
        assert!(matches!(parse("3(x-2)"), Some(T::Mul(v)) if matches!(v[1], T::Group(_))));
        assert!(matches!(parse("sqrt(9+16)"), Some(T::Call(f, _)) if f == "sqrt"));
        assert!(parse("3x+*2").is_none());
    }

    #[test]
    fn syntax_print_round_trips_through_the_engine() {
        for s in ["3(x-2)+1", "x^3*x^4", "-(x+1)^2", "1/x+1/2", "e^(2x)*e^(3x)", "5xln(x)", "sqrt(x^2+9)", "(x+7)/(x+2)", "x^-2"] {
            let t = parse(s).unwrap_or_else(|| panic!("{s}"));
            assert!(same(s, &print(&t)), "{s} → {}", print(&t));
        }
    }
}
