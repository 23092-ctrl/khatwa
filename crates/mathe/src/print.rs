//! Text the way a teacher writes it: `3x^2 - 2x + 1`, `(x + 1)/(x - 1)`, `2√3`,
//! `e^(2x)`, `-1 + 2i`.

use crate::expr::{Arena, Fun, Id, Node};
use crate::rat::Rat;

/// Precedence of the printed form: sums 1, products and fractions 2, powers 3, atoms 4.
fn prec(a: &Arena, id: Id) -> u8 {
    match a.node(id) {
        Node::Add(..) => 1,
        Node::Num(r) if r.is_neg() || !r.is_int() => 2,
        Node::Mul(..) => 2,
        Node::Pow(_, e) if a.as_num(e).is_some_and(|q| q.is_neg()) => 2,
        Node::Pow(..) => 3,
        _ => 4,
    }
}

pub fn text(a: &Arena, id: Id) -> String {
    let mut s = String::new();
    write(a, id, &mut s);
    s
}

fn paren(a: &Arena, id: Id, min: u8, s: &mut String) {
    if prec(a, id) < min {
        s.push('(');
        write(a, id, s);
        s.push(')');
    } else {
        write(a, id, s);
    }
}

fn write(a: &Arena, id: Id, s: &mut String) {
    match a.node(id) {
        Node::Num(r) if a.approx.contains(&id) => {
            s.push('≈');
            s.push_str(format!("{:.4}", r.to_f64()).trim_end_matches('0').trim_end_matches('.'));
        }
        Node::Num(r) => s.push_str(&r.to_string()),
        Node::X => s.push(a.var),
        Node::Sym(c) => s.push(c as char),
        Node::Pi => s.push('π'),
        Node::I => s.push('i'),
        Node::Add(..) => {
            let mut ks = a.kids(id).to_vec();
            // `-x^2 + 1` reads better as `1 - x^2`.
            if ks.len() == 2 && is_negative(a, ks[0]) && a.as_num(ks[1]).is_some_and(|r| !r.is_neg()) {
                ks.swap(0, 1);
            }
            for (n, &t) in ks.iter().enumerate() {
                let mut ts = String::new();
                write(a, t, &mut ts);
                if n == 0 {
                    s.push_str(&ts);
                } else if let Some(rest) = ts.strip_prefix('-') {
                    s.push_str(" - ");
                    s.push_str(rest);
                } else {
                    s.push_str(" + ");
                    s.push_str(&ts);
                }
            }
        }
        Node::Mul(..) => write_product(a, id, s),
        Node::Pow(b, e) => {
            let q = a.as_num(e);
            if q.is_some_and(|q| q.is_neg()) {
                write_product(a, id, s);
            } else if q == Some(Rat::HALF) {
                s.push('√');
                paren(a, b, 4, s);
            } else {
                paren(a, b, 4, s);
                s.push('^');
                write_exponent(a, e, s);
            }
        }
        Node::Fun(Fun::Exp, u) if a.as_num(u).is_some_and(|q| q.is_neg()) => write_product(a, id, s),
        Node::Fun(Fun::Exp, u) => {
            if a.as_num(u) == Some(Rat::ONE) {
                s.push('e');
            } else {
                s.push_str("e^");
                write_exponent(a, u, s);
            }
        }
        Node::Fun(Fun::Abs, u) => {
            s.push('|');
            write(a, u, s);
            s.push('|');
        }
        Node::Fun(f, u) => {
            s.push_str(match f {
                Fun::Ln => "ln",
                Fun::Sin => "sin",
                Fun::Cos => "cos",
                Fun::Tan => "tan",
                Fun::Exp | Fun::Abs => unreachable!(),
            });
            s.push('(');
            write(a, u, s);
            s.push(')');
        }
    }
}

fn is_negative(a: &Arena, id: Id) -> bool {
    match a.node(id) {
        Node::Num(r) => r.is_neg(),
        Node::Mul(..) => a.as_num(a.kids(id)[0]).is_some_and(|r| r.is_neg()),
        _ => false,
    }
}

fn write_exponent(a: &Arena, e: Id, s: &mut String) {
    match a.node(e) {
        Node::Num(r) if r.is_int() && !r.is_neg() => s.push_str(&r.to_string()),
        Node::X | Node::I | Node::Pi | Node::Sym(_) => write(a, e, s),
        _ => {
            s.push('(');
            write(a, e, s);
            s.push(')');
        }
    }
}

/// A product as `coef·factors / denominator`.
fn write_product(a: &Arena, id: Id, s: &mut String) {
    let factors: Vec<Id> = match a.node(id) {
        Node::Mul(..) => a.kids(id).to_vec(),
        _ => vec![id],
    };
    let mut coef = Rat::ONE;
    let mut top: Vec<Id> = Vec::new();
    // Denominator factors as (base, positive exponent).
    let mut bottom: Vec<(Id, Rat)> = Vec::new();
    let mut bottom_e: Vec<Rat> = Vec::new();
    for f in factors {
        match a.node(f) {
            Node::Num(r) => coef = coef * r,
            Node::Pow(b, e) if a.as_num(e).is_some_and(|q| q.is_neg()) => bottom.push((b, -a.as_num(e).unwrap())),
            // e^(-k) goes downstairs as e^k: -e^(-1) prints -1/e.
            Node::Fun(Fun::Exp, u) if a.as_num(u).is_some_and(|q| q.is_neg()) => bottom_e.push(-a.as_num(u).unwrap()),
            _ => top.push(f),
        }
    }
    let (p, q) = (coef.num(), coef.den());
    if p < 0 {
        s.push('-');
    }
    let p = p.abs();
    let mut num = String::new();
    if p != 1 || top.is_empty() {
        num.push_str(&p.to_string());
    }
    for &f in &top {
        let mut fs = String::new();
        paren(a, f, 3, &mut fs);
        glue(&mut num, &fs);
    }
    let mut den = String::new();
    if q != 1 {
        den.push_str(&q.to_string());
    }
    for &(b, e) in &bottom {
        let mut fs = String::new();
        if e == Rat::ONE {
            paren(a, b, 3, &mut fs);
        } else if e == Rat::HALF {
            fs.push('√');
            paren(a, b, 4, &mut fs);
        } else {
            paren(a, b, 4, &mut fs);
            fs.push('^');
            fs.push_str(&e.to_string());
        }
        glue(&mut den, &fs);
    }
    for k in &bottom_e {
        let fs = if *k == Rat::ONE { "e".to_string() } else if k.is_int() { format!("e^{k}") } else { format!("e^({k})") };
        glue(&mut den, &fs);
    }
    let multi_bottom = bottom.len() + bottom_e.len() + usize::from(q != 1) > 1;
    s.push_str(&num);
    if den.is_empty() {
        return;
    }
    s.push('/');
    if multi_bottom {
        s.push('(');
        s.push_str(&den);
        s.push(')');
    } else {
        s.push_str(&den);
    }
}

/// Appends a factor: juxtaposed after a bare number or before a parenthesis
/// (`3x`, `2√3`, `x(x + 1)`), otherwise with `·` (`x·e^x`, `x^2·ln(x)`).
fn glue(acc: &mut String, f: &str) {
    let bare_number = !acc.is_empty() && acc.chars().all(|c| c.is_ascii_digit() || c == '-');
    let juxtapose = acc.is_empty()
        || f.starts_with('(')
        || (bare_number && !f.starts_with(|c: char| c.is_ascii_digit()))
        || (acc.ends_with('i') && f.starts_with('√'))
        || (acc.ends_with(')') && f.starts_with(|c: char| c.is_alphabetic()));
    if !juxtapose {
        acc.push('·');
    }
    acc.push_str(f);
}
