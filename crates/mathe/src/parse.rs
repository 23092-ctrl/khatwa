//! Parser for what students type: `3x^2 - 2x + 1`, `(x+1)/(x-1)`, `e^(2x)`, `√(x+1)`,
//! `ln x`, `2(x+1)²`. Implicit multiplication is allowed; `z` is read as `x`.

use crate::expr::{Arena, Fun, Id};
use crate::rat::Rat;
use crate::MathError;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tok {
    Num(Rat),
    X,
    I,
    E,
    Fun(Fun),
    Sqrt,
    Pi,
    Sym(u8),
    /// `|`, around an absolute value.
    Bar,
    Plus,
    Minus,
    Times,
    Slash,
    Caret,
    /// `²`, `³`
    Sup(i128),
    LParen,
    RParen,
}

fn lex(s: &str, var: char) -> Result<Vec<(Tok, usize)>, MathError> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let start = i;
        let tok = match c {
            ' ' | '\t' => {
                i += 1;
                continue;
            }
            '0'..='9' | '.' => {
                while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                    i += 1;
                }
                let t: String = cs[start..i].iter().collect();
                out.push((Tok::Num(Rat::parse_decimal(&t).ok_or(MathError::Parse(start))?), start));
                continue;
            }
            '+' => Tok::Plus,
            '-' | '−' => Tok::Minus,
            '*' | '·' | '×' => Tok::Times,
            '/' | '÷' => Tok::Slash,
            '^' => Tok::Caret,
            '²' => Tok::Sup(2),
            '³' => Tok::Sup(3),
            '(' | '[' => Tok::LParen,
            ')' | ']' => Tok::RParen,
            '√' => Tok::Sqrt,
            'π' => Tok::Pi,
            '|' => Tok::Bar,
            c if c.is_alphabetic() => {
                while i < cs.len() && cs[i].is_alphabetic() {
                    i += 1;
                }
                let w: String = cs[start..i].iter().collect::<String>().to_lowercase();
                // A function name, possibly glued to its argument (`sinx`, `lnx`), or a run
                // of single letters (`xe` in `2xe^x`).
                let mut rest: &str = &w;
                let mut at = start;
                // A word of unknown letters ("from", "stp") is text, not a product f·r·o·m.
                let mut unknown = 0;
                while !rest.is_empty() {
                    let named = [("sqrt", Tok::Sqrt), ("exp", Tok::Fun(Fun::Exp)), ("sin", Tok::Fun(Fun::Sin)),
                        ("cos", Tok::Fun(Fun::Cos)), ("tan", Tok::Fun(Fun::Tan)), ("ln", Tok::Fun(Fun::Ln)), ("abs", Tok::Fun(Fun::Abs))];
                    if let Some((name, t)) = named.iter().find(|(n, _)| rest.starts_with(n)) {
                        out.push((*t, at));
                        rest = &rest[name.len()..];
                        at += name.len();
                        continue;
                    }
                    let c = rest.as_bytes()[0];
                    let t = match c {
                        _ if c as char == var => Tok::X,
                        b'i' => Tok::I,
                        b'e' => Tok::E,
                        b'p' if rest.starts_with("pi") => {
                            rest = &rest[1..];
                            at += 1;
                            Tok::Pi
                        }
                        b'a'..=b'z' => {
                            unknown += 1;
                            if unknown > 1 {
                                return Err(MathError::Parse(at));
                            }
                            Tok::Sym(c)
                        }
                        _ => return Err(MathError::Parse(at)),
                    };
                    out.push((t, at));
                    rest = &rest[1..];
                    at += 1;
                }
                continue;
            }
            _ => return Err(MathError::Parse(i)),
        };
        out.push((tok, start));
        i += 1;
    }
    Ok(out)
}

struct P<'a> {
    toks: Vec<(Tok, usize)>,
    pos: usize,
    end: usize,
    /// Open `|` not yet closed: a `|` then closes rather than opens.
    bars: usize,
    /// Whether a space comes right before each token.
    spaced: Vec<bool>,
    a: &'a mut Arena,
}

impl P<'_> {
    fn peek(&self) -> Option<Tok> {
        self.toks.get(self.pos).map(|t| t.0)
    }
    fn at(&self) -> usize {
        self.toks.get(self.pos).map_or(self.end, |t| t.1)
    }
    fn eat(&mut self, t: Tok) -> bool {
        if self.peek() == Some(t) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Result<Id, MathError> {
        let mut terms = vec![self.term()?];
        loop {
            if self.eat(Tok::Plus) {
                terms.push(self.term()?);
            } else if self.eat(Tok::Minus) {
                let t = self.term()?;
                terms.push(self.a.neg(t));
            } else {
                return Ok(self.a.add(&terms));
            }
        }
    }

    fn term(&mut self) -> Result<Id, MathError> {
        let mut acc = self.unary()?;
        loop {
            if self.eat(Tok::Times) {
                let r = self.unary()?;
                acc = self.a.mul(&[acc, r]);
            } else if self.eat(Tok::Slash) {
                let r = self.unary()?;
                if self.a.as_num(r) == Some(Rat::ZERO) {
                    return Err(MathError::DivZero);
                }
                acc = self.a.div(acc, r);
            } else if matches!(
                self.peek(),
                Some(Tok::Num(_) | Tok::X | Tok::I | Tok::E | Tok::Fun(_) | Tok::Sqrt | Tok::LParen | Tok::Pi | Tok::Sym(_))
            ) || (self.peek() == Some(Tok::Bar) && self.bars == 0)
            {
                // "2 x" is 2x, but "1/x 2 5" or "x 3" are numbers glued by a misreading, not
                // a product: a number after a space must not follow a value.
                if matches!(self.peek(), Some(Tok::Num(_)))
                    && self.spaced.get(self.pos).copied().unwrap_or(false)
                    && self.pos > 0
                    && matches!(self.toks[self.pos - 1].0, Tok::Num(_) | Tok::X | Tok::Sym(_) | Tok::RParen | Tok::Pi | Tok::E | Tok::I)
                {
                    return Err(MathError::Parse(self.at()));
                }
                let r = self.power()?;
                acc = self.a.mul(&[acc, r]);
            } else {
                return Ok(acc);
            }
        }
    }

    fn unary(&mut self) -> Result<Id, MathError> {
        if self.eat(Tok::Minus) {
            let u = self.unary()?;
            return Ok(self.a.neg(u));
        }
        if self.eat(Tok::Plus) {
            return self.unary();
        }
        self.power()
    }

    fn power(&mut self) -> Result<Id, MathError> {
        let is_e = self.peek() == Some(Tok::E);
        let base = self.atom()?;
        if self.eat(Tok::Caret) {
            let mut e = self.unary_power()?;
            // Students write `e^2x` and `e^-x` for e^(2x) and e^(-x).
            if is_e && self.a.as_num(e).is_some() && self.peek() == Some(Tok::X) {
                let x = self.power()?;
                e = self.a.mul(&[e, x]);
            }
            return Ok(if is_e { self.a.fun(Fun::Exp, e) } else { self.a.pow(base, e) });
        }
        if let Some(Tok::Sup(n)) = self.peek() {
            self.pos += 1;
            let e = self.a.int(n);
            return Ok(self.a.pow(base, e));
        }
        Ok(base)
    }

    /// Exponent: `2`, `-1`, `x`, `(2x+1)`, `1/2` only inside parentheses.
    fn unary_power(&mut self) -> Result<Id, MathError> {
        if self.eat(Tok::Minus) {
            let u = self.unary_power()?;
            return Ok(self.a.neg(u));
        }
        self.power()
    }

    fn atom(&mut self) -> Result<Id, MathError> {
        let at = self.at();
        let Some(t) = self.peek() else { return Err(MathError::Parse(at)) };
        self.pos += 1;
        match t {
            Tok::Num(r) => Ok(self.a.num(r)),
            Tok::X => Ok(self.a.x()),
            Tok::Pi => Ok(self.a.pi()),
            Tok::Sym(c) => Ok(self.a.sym(c)),
            Tok::Bar => {
                self.bars += 1;
                let e = self.expr()?;
                self.bars -= 1;
                if !self.eat(Tok::Bar) {
                    return Err(MathError::Parse(self.at()));
                }
                Ok(self.a.fun(Fun::Abs, e))
            }
            Tok::I => Ok(self.a.i()),
            Tok::E => {
                let one = self.a.num(Rat::ONE);
                Ok(self.a.fun(Fun::Exp, one))
            }
            Tok::LParen => {
                let e = self.expr()?;
                if !self.eat(Tok::RParen) {
                    return Err(MathError::Parse(self.at()));
                }
                Ok(e)
            }
            Tok::Fun(f) => {
                // `ln(x)^2` is (ln x)²: a parenthesized argument is taken alone, and the
                // power then applies to the function. `ln x²` is ln(x²).
                let u = if self.peek() == Some(Tok::LParen) { self.atom()? } else { self.power()? };
                if f == Fun::Ln && self.a.as_num(u).is_some_and(|r| r <= Rat::ZERO) {
                    return Err(MathError::Domain);
                }
                Ok(self.a.fun(f, u))
            }
            Tok::Sqrt => {
                let u = self.power()?;
                Ok(self.a.sqrt(u))
            }
            _ => Err(MathError::Parse(at)),
        }
    }
}

pub fn parse(a: &mut Arena, s: &str) -> Result<Id, MathError> {
    let toks = lex(s, a.var)?;
    let end = s.chars().count();
    let chars: Vec<char> = s.chars().collect();
    let spaced = toks.iter().map(|&(_, at)| at > 0 && chars.get(at - 1).is_some_and(|c| c.is_whitespace())).collect();
    let mut p = P { toks, pos: 0, end, bars: 0, spaced, a };
    let e = p.expr()?;
    if p.pos != p.toks.len() {
        return Err(MathError::Parse(p.at()));
    }
    Ok(e)
}

/// `lhs = rhs`, or `lhs` alone (meaning `lhs = 0`).
pub fn parse_equation(a: &mut Arena, s: &str) -> Result<(Id, Id), MathError> {
    match s.split_once('=') {
        Some((l, r)) => {
            let off = l.chars().count() + 1;
            let lhs = parse(a, l)?;
            let rhs = parse(a, r).map_err(|e| match e {
                MathError::Parse(p) => MathError::Parse(p + off),
                e => e,
            })?;
            Ok((lhs, rhs))
        }
        None => Ok((parse(a, s)?, a.int(0))),
    }
}
