//! Verified diagnosis: each known misconception is replayed on the line before, as a "buggy
//! rule" (distribute to the first term only, move a term without changing its sign, …). When a
//! replay gives exactly the student's line, as the engine checks, the misconception is proved,
//! not guessed. Rules run from most to least specific; `arith_slip` comes last.

use crate::analyze::analyze;
use crate::check::{equal_equations, equal_exprs};
use crate::labels::Label;
use crate::line::{Line, classify, normalize};
use crate::syntax::{T, neg, parse, print, rewrite_one, sum, terms, ungroup};
use mathe::expr::Arena;
use mathe::print::text;

fn num(s: &str) -> T {
    T::Num(s.into())
}

fn is_num(t: &T) -> Option<f64> {
    match ungroup(t) {
        T::Num(n) => n.parse().ok(),
        T::Neg(a) => is_num(a).map(|v| -v),
        _ => None,
    }
}

fn has_x(t: &T) -> bool {
    match t {
        T::X => true,
        T::Num(_) | T::Const(_) => false,
        T::Neg(a) | T::Group(a) | T::Call(_, a) => has_x(a),
        T::Pow(a, b) | T::Div(a, b) => has_x(a) || has_x(b),
        T::Add(v) | T::Mul(v) => v.iter().any(has_x),
    }
}

// ---- Expression rules: one node of the line before is rewritten the wrong way. ----

/// k(a + b + …) → ka + b + …, and −(a + b) → −a + b.
fn distrib_first(t: &T) -> Vec<T> {
    let spread = |k: Option<&T>, inner: &T| -> Option<T> {
        let ts = terms(inner);
        if ts.len() < 2 {
            return None;
        }
        let mut out = ts.clone();
        out[0] = match k {
            Some(k) => T::Mul(vec![k.clone(), ts[0].clone()]),
            None => neg(ts[0].clone()),
        };
        Some(T::Group(Box::new(sum(out))))
    };
    match t {
        T::Mul(v) if v.len() >= 2 => {
            let mut out = vec![];
            for i in 1..v.len() {
                if let T::Group(inner) = &v[i] {
                    let k = if i == 1 { v[0].clone() } else { T::Mul(v[..i].to_vec()) };
                    if let Some(r) = spread(Some(&k), inner) {
                        let mut rest = vec![r];
                        rest.extend(v[i + 1..].iter().cloned());
                        out.push(if rest.len() == 1 { rest.remove(0) } else { T::Mul(rest) });
                    }
                }
            }
            out
        }
        T::Neg(a) => match a.as_ref() {
            T::Group(inner) => spread(None, inner).into_iter().collect(),
            _ => vec![],
        },
        _ => vec![],
    }
}

/// (a + b)² → a² + b² (and a² − b²).
fn square_sum(t: &T) -> Vec<T> {
    let T::Pow(b, e) = t else { return vec![] };
    if is_num(e) != Some(2.0) {
        return vec![];
    }
    let ts = terms(b);
    if ts.len() != 2 || !matches!(b.as_ref(), T::Group(_)) {
        return vec![];
    }
    let sq = |x: &T| T::Pow(Box::new(T::Group(Box::new(x.clone()))), Box::new(num("2")));
    vec![
        T::Group(Box::new(T::Add(vec![sq(&ts[0]), sq(&ts[1])]))),
        T::Group(Box::new(T::Add(vec![sq(&ts[0]), neg(sq(&ts[1]))]))),
    ]
}

/// √(a + b) → √a + √b.
fn sqrt_sum(t: &T) -> Vec<T> {
    let T::Call(f, a) = t else { return vec![] };
    let ts = terms(a);
    if f != "sqrt" || ts.len() < 2 {
        return vec![];
    }
    vec![T::Group(Box::new(sum(ts.into_iter().map(|x| T::Call("sqrt".into(), Box::new(x))).collect())))]
}

/// a/b + c/d → (a + c)/(b + d).
fn frac_add(t: &T) -> Vec<T> {
    let T::Add(v) = t else { return vec![] };
    let mut out = vec![];
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            let (T::Div(a, b), T::Div(c, d)) = (&v[i], &v[j]) else { continue };
            let merged = T::Div(Box::new(T::Group(Box::new(T::Add(vec![*a.clone(), *c.clone()])))), Box::new(T::Group(Box::new(T::Add(vec![*b.clone(), *d.clone()])))));
            let mut w: Vec<T> = v.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, x)| x.clone()).collect();
            w.push(merged);
            out.push(T::Group(Box::new(sum(w))));
        }
    }
    out
}

fn base_exp(t: &T) -> (T, T) {
    match t {
        T::Pow(b, e) => (*b.clone(), *e.clone()),
        t => (t.clone(), num("1")),
    }
}

/// xᵃ·xᵇ → xᵃᵇ, (xᵃ)ᵇ → xᵃ⁺ᵇ, xᵃ/xᵇ → x^(a/b).
fn exponent(t: &T) -> Vec<T> {
    let p = |b: T, e: T| T::Pow(Box::new(b), Box::new(T::Group(Box::new(e))));
    match t {
        T::Mul(v) => {
            let mut out = vec![];
            for i in 0..v.len() {
                for j in i + 1..v.len() {
                    let ((b1, e1), (b2, e2)) = (base_exp(&v[i]), base_exp(&v[j]));
                    if b1 != b2 || is_num(&b1).is_some() || (!matches!(v[i], T::Pow(..)) && !matches!(v[j], T::Pow(..))) {
                        continue;
                    }
                    let mut w: Vec<T> = v.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, x)| x.clone()).collect();
                    w.push(p(b1, T::Mul(vec![T::Group(Box::new(e1)), T::Group(Box::new(e2))])));
                    out.push(if w.len() == 1 { w.remove(0) } else { T::Mul(w) });
                }
            }
            out
        }
        T::Pow(b, e) => match ungroup(b) {
            T::Pow(x, a) => vec![p(*x.clone(), T::Add(vec![*a.clone(), *e.clone()]))],
            _ => vec![],
        },
        T::Div(a, b) => {
            let ((b1, e1), (b2, e2)) = (base_exp(a), base_exp(b));
            if b1 == b2 && matches!(a.as_ref(), T::Pow(..)) {
                vec![p(b1, T::Div(Box::new(T::Group(Box::new(e1))), Box::new(T::Group(Box::new(e2)))))]
            } else {
                vec![]
            }
        }
        _ => vec![],
    }
}

/// (t + a)/(t + b) → a/b; (t + a)/t → a or 1 + a: cancelling a term, not a factor.
fn cancel_term(t: &T) -> Vec<T> {
    let T::Div(n, d) = t else { return vec![] };
    let (tn, td) = (terms(n), terms(d));
    let mut out = vec![];
    for (i, x) in tn.iter().enumerate() {
        if !has_x(x) {
            continue;
        }
        let rest_n: Vec<T> = tn.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, y)| y.clone()).collect();
        if rest_n.is_empty() {
            continue;
        }
        if let Some(j) = td.iter().position(|y| y == x) {
            let rest_d: Vec<T> = td.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, y)| y.clone()).collect();
            let top = T::Group(Box::new(sum(rest_n.clone())));
            if rest_d.is_empty() {
                out.push(top.clone());
                out.push(T::Group(Box::new(T::Add(vec![num("1"), top]))));
            } else {
                out.push(T::Div(Box::new(top), Box::new(T::Group(Box::new(sum(rest_d))))));
            }
        }
    }
    out
}

// ---- Equation rules: terms moved across the equals sign, or a side divided in part. ----

/// Terms moved across `=`, at least one without changing its sign. Each candidate comes with
/// the set of wrongly moved terms: correct moves never change the equation, so whether a
/// candidate reproduces the student's line depends only on that set.
fn sign_move(l: &[T], r: &[T]) -> Vec<(u32, T, T)> {
    let all: Vec<(bool, T)> = l.iter().map(|t| (true, t.clone())).chain(r.iter().map(|t| (false, t.clone()))).collect();
    if all.len() > 8 {
        return vec![];
    }
    let mut out = vec![];
    let n = all.len();
    // Each term: 0 stays, 1 moves with its sign changed (right), 2 moves keeping its sign (wrong).
    for code in 0..3usize.pow(n as u32) {
        let (mut c, mut wrong, mut mask) = (code, false, 0u32);
        let (mut nl, mut nr) = (vec![], vec![]);
        for (k, (left, t)) in all.iter().enumerate() {
            let m = c % 3;
            c /= 3;
            let moved = match m {
                0 => {
                    if *left { nl.push(t.clone()) } else { nr.push(t.clone()) }
                    continue;
                }
                1 => neg(t.clone()),
                _ => {
                    wrong = true;
                    mask |= 1 << k;
                    t.clone()
                }
            };
            if *left { nr.push(moved) } else { nl.push(moved) }
        }
        if wrong {
            out.push((mask, sum(nl), sum(nr)));
        }
    }
    out
}

fn coefficient(t: &T) -> Option<f64> {
    match ungroup(t) {
        T::Mul(v) => is_num(&v[0]),
        T::Neg(a) => coefficient(a).map(|v| -v),
        _ => None,
    }
}

/// Every term but one divided by k.
fn divide_one_term(l: &[T], r: &[T]) -> Vec<(T, T)> {
    let mut ks: Vec<f64> = l.iter().chain(r).filter_map(coefficient).filter(|k| k.abs() >= 2.0 && k.fract() == 0.0).collect();
    ks.dedup();
    let mut out = vec![];
    let n = l.len() + r.len();
    for k in ks {
        let ks = format!("{k}");
        for skip in 0..n {
            let div = |i: usize, t: &T| if i == skip { t.clone() } else { T::Div(Box::new(T::Group(Box::new(t.clone()))), Box::new(num(&ks))) };
            let nl: Vec<T> = l.iter().enumerate().map(|(i, t)| div(i, t)).collect();
            let nr: Vec<T> = r.iter().enumerate().map(|(i, t)| div(i + l.len(), t)).collect();
            out.push((sum(nl), sum(nr)));
        }
    }
    out
}

// ---- Derivative rules. ----

fn derive_text(f: &str) -> Option<String> {
    let mut a = Arena::new();
    let e = mathe::parse::parse(&mut a, f).ok()?;
    let d = mathe::diff::derive(&mut a, e, &mut Vec::new()).ok()?;
    Some(text(&a, d))
}

/// The inner expression of the outermost composition: (u)ⁿ, ln(u), e^(u)…, when u is not x.
fn inner(t: &T) -> Option<T> {
    match ungroup(t) {
        T::Pow(b, e) if is_num(e).is_some() && has_x(b) && ungroup(b) != &T::X => Some(ungroup(b).clone()),
        T::Pow(b, e) if is_num(b).is_none() && matches!(ungroup(b), T::Const(_)) && has_x(e) && ungroup(e) != &T::X => Some(ungroup(e).clone()),
        T::Call(_, a) if has_x(a) && ungroup(a) != &T::X => Some(ungroup(a).clone()),
        T::Mul(v) => v.iter().find(|x| has_x(x)).and_then(inner),
        T::Neg(a) => inner(a),
        _ => None,
    }
}

/// f′ without the factor u′: the chain rule forgotten.
fn chain_rule(f: &T) -> Vec<String> {
    let Some(u) = inner(f) else { return vec![] };
    let (Some(d), Some(du)) = (derive_text(&print(f)), derive_text(&print(&u))) else { return vec![] };
    vec![format!("({d})/({du})")]
}

/// (uv)′ = u′v′.
fn product_rule(f: &T) -> Vec<String> {
    let T::Mul(v) = ungroup(f) else { return vec![] };
    let mut out = vec![];
    for k in 1..v.len() {
        let (u, w) = (T::Mul(v[..k].to_vec()), T::Mul(v[k..].to_vec()));
        if !has_x(&u) || !has_x(&w) {
            continue;
        }
        if let (Some(du), Some(dw)) = (derive_text(&print(&u)), derive_text(&print(&w))) {
            out.push(format!("({du})*({dw})"));
        }
    }
    out
}

/// One term of f differentiated with a wrong basic rule, the others right.
fn basic_deriv(f: &T) -> Vec<String> {
    let ts = terms(f);
    let right: Vec<Option<String>> = ts.iter().map(|t| derive_text(&print(t))).collect();
    let mut out = vec![];
    for (i, t) in ts.iter().enumerate() {
        let (sign, core) = match t {
            T::Neg(a) => ("-", ungroup(a).clone()),
            t => ("", t.clone()),
        };
        let (c, rest) = match &core {
            T::Mul(v) if v.len() == 2 && is_num(&v[0]).is_some() => (print(&v[0]), v[1].clone()),
            t => ("1".to_string(), t.clone()),
        };
        let mut wrong: Vec<String> = vec![];
        match &rest {
            T::Pow(b, e) if ungroup(b) == &T::X && is_num(e).is_some() => {
                let n = print(e);
                wrong.push(format!("{c}*({n})*x^({n})")); // exponent not lowered
                wrong.push(format!("{c}*x^(({n})-1)")); // exponent not multiplied
            }
            T::X => wrong.push(format!("{c}*x")),
            _ if !has_x(&core) => wrong.push(print(&core)), // a constant kept
            T::Call(g, a) if g == "sqrt" && ungroup(a) == &T::X => wrong.push(format!("{c}/sqrt(x)")),
            _ => {}
        }
        if let T::Div(a, b) = &core
            && ungroup(b) == &T::X
            && !has_x(a)
        {
            wrong.push(format!("({})/x^2", print(a))); // 1/x → 1/x², sign lost
        }
        for w in wrong {
            let parts: Option<Vec<String>> = right
                .iter()
                .enumerate()
                .map(|(j, d)| if j == i { Some(format!("{sign}({w})")) } else { d.clone().map(|d| format!("({d})")) })
                .collect();
            if let Some(p) = parts {
                out.push(p.join("+"));
            }
        }
    }
    out
}

// ---- Arithmetic slip: same written shape as the correct line, one number off. ----

fn skeleton(s: &str) -> (String, Vec<String>) {
    let mut shape = String::new();
    let mut nums = vec![];
    let mut cur = String::new();
    for c in normalize(s).chars() {
        if c.is_ascii_digit() || (c == '.' && !cur.is_empty()) {
            cur.push(c);
        } else {
            if !cur.is_empty() {
                nums.push(std::mem::take(&mut cur));
                shape.push('#');
            }
            shape.push(c);
        }
    }
    if !cur.is_empty() {
        nums.push(cur);
        shape.push('#');
    }
    (shape, nums)
}

fn one_number_off(student: &str, correct: &str) -> bool {
    let ((s1, n1), (s2, n2)) = (skeleton(student), skeleton(correct));
    s1 == s2 && n1.iter().zip(&n2).filter(|(a, b)| a != b).count() == 1
}

/// The misconception that reproduces `after` from `before` exactly, with the replayed line.
pub fn diagnose(before: &str, after: &str) -> Option<(Label, String)> {
    let (b, a) = (classify(before), classify(after));
    let expr_rules: [(Label, fn(&T) -> Vec<T>); 6] = [
        (Label::DistribFirst, distrib_first),
        (Label::SquareSum, square_sum),
        (Label::SqrtSum, sqrt_sum),
        (Label::FracAdd, frac_add),
        (Label::Exponent, exponent),
        (Label::CancelTerm, cancel_term),
    ];
    let found = match (&b, &a) {
        (Line::Equation { lhs, rhs }, Line::Equation { lhs: l2, rhs: r2 }) => {
            let (pl, pr) = (parse(lhs)?, parse(rhs)?);
            // Every replay that gives the student's equation; when several do, the one whose
            // shape (terms on each side) matches what the student wrote is the likelier story.
            let student = (parse(l2).map(|t| terms(&t)).unwrap_or_default(), parse(r2).map(|t| terms(&t)).unwrap_or_default());
            // Replayed terms equal, one by one, to terms the student wrote on the same side.
            let matching = |cand: &[T], mine: &[T]| {
                cand.iter().filter(|c| mine.iter().any(|m| equal_exprs(&print(c), &print(m)))).count()
            };
            // Shape first (cheap); the term-by-term comparison only for the best-shaped hits.
            let mut hits: Vec<(usize, usize, Label, T, T)> = vec![];
            let shape = |nl: &T, nr: &T| student.0.len().abs_diff(terms(nl).len()) + student.1.len().abs_diff(terms(nr).len());
            for (order, (label, rule)) in expr_rules.iter().enumerate() {
                for nl in rewrite_one(&pl, rule) {
                    if equal_equations((&print(&nl), &print(&pr)), (l2, r2)) {
                        hits.push((shape(&nl, &pr), order, *label, nl, pr.clone()));
                    }
                }
                for nr in rewrite_one(&pr, rule) {
                    if equal_equations((&print(&pl), &print(&nr)), (l2, r2)) {
                        hits.push((shape(&pl, &nr), order, *label, pl.clone(), nr));
                    }
                }
            }
            let (tl, tr) = (terms(&pl), terms(&pr));
            let mut seen = std::collections::HashMap::new();
            for (mask, nl, nr) in sign_move(&tl, &tr) {
                let ok = *seen.entry(mask).or_insert_with(|| equal_equations((&print(&nl), &print(&nr)), (l2, r2)));
                if ok {
                    hits.push((shape(&nl, &nr), 10, Label::SignMove, nl, nr));
                }
            }
            for (nl, nr) in divide_one_term(&tl, &tr) {
                if equal_equations((&print(&nl), &print(&nr)), (l2, r2)) {
                    hits.push((shape(&nl, &nr), 11, Label::DivideOneTerm, nl, nr));
                }
            }
            // No `?` here: that would return from diagnose and skip the arithmetic-slip check.
            let best = hits.iter().map(|h| h.0).min().unwrap_or(0);
            let mut scored: Vec<(usize, usize, Label, String)> = hits
                .into_iter()
                .filter(|h| h.0 == best)
                .take(200)
                .map(|(_, order, label, nl, nr)| {
                    let (cl, cr) = (terms(&nl), terms(&nr));
                    let miss = (cl.len() + cr.len()) - (matching(&cl, &student.0) + matching(&cr, &student.1));
                    (miss, order, label, format!("{}={}", print(&nl), print(&nr)))
                })
                .collect();
            scored.sort_by_key(|h| (h.0, h.1));
            scored.into_iter().next().map(|h| (h.2, h.3))
        }
        (Line::Expr { expr } | Line::Continue { expr } | Line::FunDef { expr, .. }, Line::Continue { expr: e2 }) => {
            let p = parse(expr)?;
            let mut f = None;
            'rules: for (label, rule) in expr_rules {
                for n in rewrite_one(&p, &rule) {
                    let x = print(&n);
                    if equal_exprs(&x, e2) {
                        f = Some((label, x));
                        break 'rules;
                    }
                }
            }
            f
        }
        (Line::FunDef { name, expr }, Line::Deriv { name: n2, expr: d }) if name == n2 => {
            let p = parse(expr)?;
            let rules: [(Label, fn(&T) -> Vec<String>); 3] =
                [(Label::ChainRule, chain_rule), (Label::ProductRule, product_rule), (Label::BasicDeriv, basic_deriv)];
            rules.iter().find_map(|(label, rule)| rule(&p).into_iter().find(|c| equal_exprs(c, d)).map(|c| (*label, c)))
        }
        _ => None,
    };
    found.or_else(|| {
        let fix = analyze(&[before, after]).correction?;
        one_number_off(after, &fix).then(|| (Label::ArithSlip, normalize(&fix)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(b: &str, a: &str) -> Option<Label> {
        diagnose(b, a).map(|x| x.0)
    }

    #[test]
    fn diagnose_expression_rules() {
        assert_eq!(label("3(x-2)=10", "3x-2=10"), Some(Label::DistribFirst));
        assert_eq!(label("7-(x+2)=1", "7-x+2=1"), Some(Label::DistribFirst));
        assert_eq!(label("(x+3)^2=25", "x^2+9=25"), Some(Label::SquareSum));
        assert_eq!(label("(x-4)^2=0", "x^2-16=0"), Some(Label::SquareSum));
        assert_eq!(label("sqrt(36+64)", "=14"), Some(Label::SqrtSum));
        assert_eq!(label("1/x+1/2", "=2/(x+2)"), Some(Label::FracAdd));
        assert_eq!(label("x^3*x^4", "=x^12"), Some(Label::Exponent));
        assert_eq!(label("(x^2)^5", "=x^7"), Some(Label::Exponent));
        assert_eq!(label("(x+7)/(x+2)", "=7/2"), Some(Label::CancelTerm));
        assert_eq!(label("(x+4)/x", "=5"), Some(Label::CancelTerm));
    }

    #[test]
    fn diagnose_equation_rules() {
        assert_eq!(label("2x-9=7", "2x=7-9"), Some(Label::SignMove));
        assert_eq!(label("5x+7=2x+19", "5x-2x=19+7"), Some(Label::SignMove));
        assert_eq!(label("3x+6=12", "x+6=4"), Some(Label::DivideOneTerm));
    }

    #[test]
    fn diagnose_derivative_rules() {
        let d = |f: &str, g: &str| label(&format!("f(x)={f}"), &format!("f'(x)={g}"));
        assert_eq!(d("(3x-1)^4", "4(3x-1)^3"), Some(Label::ChainRule));
        assert_eq!(d("e^(-2x)", "e^(-2x)"), Some(Label::ChainRule));
        assert_eq!(d("ln(4x+1)", "1/(4x+1)"), Some(Label::ChainRule));
        assert_eq!(d("xe^x", "e^x"), Some(Label::ProductRule));
        assert_eq!(d("5x^3", "15x^3"), Some(Label::BasicDeriv));
        assert_eq!(d("x^2+7", "2x+7"), Some(Label::BasicDeriv));
    }

    #[test]
    fn diagnose_arith_slip_and_unknown() {
        assert_eq!(label("4x=28", "x=6"), Some(Label::ArithSlip));
        assert_eq!(label("x^2=9", "x=9"), None);
    }
}

#[cfg(test)]
mod speed {
    use super::*;

    #[test]
    fn diagnose_long_non_polynomial_equation_is_fast() {
        let t = std::time::Instant::now();
        let _ = diagnose("ln(x)+2+x+3=5+x+1", "ln(x)=7");
        let _ = diagnose("e^(2x)+3x+1=4x+e+2", "2x+3x=4x+e");
        assert!(t.elapsed().as_millis() < 1500, "{:?}", t.elapsed());
    }
}
