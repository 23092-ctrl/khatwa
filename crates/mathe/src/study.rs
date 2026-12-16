//! Function study, the central bac exercise: domain, limits and asymptotes,
//! derivative, sign of f', variation table, extrema.

use crate::diff;
use crate::expr::{Arena, Fun, Id};
use crate::limit::{self, Limit, Point};
use crate::real::{self, Cell, End, PointKind, Pt, Set, Sign};
use crate::steps::{Arg, Lang, Step};
use crate::MathError;

/// One column of the variation table.
#[derive(Clone, Debug)]
pub enum Col {
    /// A value of x, with f' there and f there (value, or limits on each side).
    Point { x: Arg, d: PointKind, left: Option<Arg>, value: Option<Arg>, right: Option<Arg> },
    /// Between two values: the sign of f' and the direction of f.
    Piece(Sign),
}

pub struct Study {
    pub domain: Set,
    pub derivative: Id,
    pub table: Vec<Col>,
    pub steps: Vec<Step>,
}

fn limit_at(a: &mut Arena, f: Id, pt: Point) -> Option<Limit> {
    limit::limit(a, f, pt, &mut Vec::new()).ok()
}

fn value_at(a: &mut Arena, f: Id, p: Pt) -> Id {
    if a.approx.contains(&p.id) {
        let v = real::at(a, f, p.v).unwrap_or(f64::NAN);
        return a.approx(v);
    }
    let v = a.subst(f, p.id);
    let v = diff::simplest(a, v);
    a.rationalize(v)
}

pub fn study(a: &mut Arena, f: Id) -> Result<Study, MathError> {
    let mut steps = Vec::new();
    let dom = real::domain(a, f)?;
    if dom.is_empty() {
        return Err(MathError::Domain);
    }
    steps.push(Step::new("st.domain", vec![Arg::S(String::new())]));

    // Limits at the ends of the domain, and asymptotes.
    for &(lo, hi) in &dom {
        for (e, is_lo) in [(lo, true), (hi, false)] {
            let pt = match e {
                End::NegInf => Point::NegInf,
                End::PosInf => Point::PosInf,
                End::At(p, false) => if is_lo { Point::Right(p.id) } else { Point::Left(p.id) },
                End::At(_, true) => continue,
            };
            let Some(l) = limit_at(a, f, pt) else { continue };
            steps.push(Step::new("l.result", vec![Arg::E(f), limit::point_arg(pt), limit::limit_arg(l)]));
            match (pt, l) {
                (Point::Right(p) | Point::Left(p), Limit::PosInf | Limit::NegInf) => {
                    if !steps.iter().any(|s| s.key == "st.asym_v" && s.args[0] == Arg::E(p)) {
                        steps.push(Step::new("st.asym_v", vec![Arg::E(p)]));
                    }
                }
                (Point::PosInf | Point::NegInf, Limit::Finite(v)) => {
                    steps.push(Step::new("st.asym_h", vec![Arg::E(v), limit::point_arg(pt)]));
                }
                (Point::PosInf | Point::NegInf, Limit::PosInf | Limit::NegInf) => oblique(a, f, pt, &mut steps),
                _ => {}
            }
        }
    }

    // Derivative and its sign.
    let mut dsteps = Vec::new();
    let d = diff::derive(a, f, &mut dsteps)?;
    let d = diff::simplest(a, d);
    steps.push(Step::new("st.deriv", vec![Arg::E(d)]));
    let cells = real::sign_table(a, d, Some(&dom))?;
    let zeros: Vec<Id> = cells.iter().filter_map(|c| match c {
        Cell::Point(p, PointKind::Zero) => Some(p.id),
        _ => None,
    }).collect();
    if zeros.is_empty() {
        steps.push(Step::new("st.no_zero", vec![]));
    } else {
        steps.push(Step::new("st.zeros", vec![Arg::List(zeros)]));
    }

    // Variation table.
    let mut table = Vec::new();
    let first_lo = cells.first().and_then(|c| match c {
        Cell::Piece(lo, _, _) if lo.is_infinite() => Some(()),
        _ => None,
    });
    if first_lo.is_some() {
        let l = limit_at(a, f, Point::NegInf).map(limit::limit_arg);
        table.push(Col::Point { x: Arg::T("-∞"), d: PointKind::Plain, left: None, value: l, right: None });
    }
    for (i, c) in cells.iter().enumerate() {
        match *c {
            Cell::Piece(_, _, s) => table.push(Col::Piece(s)),
            Cell::Point(p, kind) => {
                let before = i > 0 && matches!(cells[i - 1], Cell::Piece(_, _, s) if s != Sign::Undefined);
                let after = matches!(cells.get(i + 1), Some(Cell::Piece(_, _, s)) if *s != Sign::Undefined);
                let defined = real::at(a, f, p.v).is_some() && in_domain(&dom, p.v);
                let col = if defined {
                    let v = value_at(a, f, p);
                    Col::Point { x: Arg::E(p.id), d: kind, left: None, value: Some(Arg::E(v)), right: None }
                } else {
                    let left = if before { limit_at(a, f, Point::Left(p.id)).map(limit::limit_arg) } else { None };
                    let right = if after { limit_at(a, f, Point::Right(p.id)).map(limit::limit_arg) } else { None };
                    Col::Point { x: Arg::E(p.id), d: PointKind::Undefined, left, value: None, right }
                };
                table.push(col);
            }
        }
    }
    if matches!(cells.last(), Some(Cell::Piece(_, hi, _)) if hi.is_infinite()) {
        let l = limit_at(a, f, Point::PosInf).map(limit::limit_arg);
        table.push(Col::Point { x: Arg::T("+∞"), d: PointKind::Plain, left: None, value: l, right: None });
    }

    // Monotony and extrema.
    let mut prev: Option<(Sign, Option<Arg>)> = None;
    for (i, c) in table.iter().enumerate() {
        if let Col::Piece(s) = c {
            let lo = point_x(&table, i, -1);
            let hi = point_x(&table, i, 1);
            if let (Some(lo), Some(hi)) = (lo, hi) {
                let key = match s {
                    Sign::Plus => "st.up",
                    Sign::Minus => "st.down",
                    Sign::Undefined => continue,
                };
                steps.push(Step::new(key, vec![Arg::Interval(Box::new(lo), Box::new(hi))]));
            }
            if let Some((ps, Some(x))) = &prev {
                let kind = match (ps, s) {
                    (Sign::Plus, Sign::Minus) => Some("st.max"),
                    (Sign::Minus, Sign::Plus) => Some("st.min"),
                    _ => None,
                };
                if let (Some(k), Some(Col::Point { value: Some(v), .. })) = (kind, table.get(i - 1)) {
                    steps.push(Step::new(k, vec![x.clone(), v.clone()]));
                }
            }
            prev = Some((*s, None));
        } else if let Col::Point { x, d, .. } = c {
            let keep = *d == PointKind::Zero;
            prev = prev.map(|(s, _)| (s, keep.then(|| x.clone())));
        }
    }
    Ok(Study { domain: dom, derivative: d, table, steps })
}

fn in_domain(dom: &Set, x: f64) -> bool {
    dom.iter().any(|(lo, hi)| {
        let l = match lo {
            End::NegInf => true,
            End::At(p, c) => x > p.v || (*c && x == p.v),
            End::PosInf => false,
        };
        let h = match hi {
            End::PosInf => true,
            End::At(p, c) => x < p.v || (*c && x == p.v),
            End::NegInf => false,
        };
        l && h
    })
}

/// The x of the point column next to piece `i` (dir -1: before, 1: after).
fn point_x(table: &[Col], i: usize, dir: isize) -> Option<Arg> {
    let j = i as isize + dir;
    match table.get(usize::try_from(j).ok()?)? {
        Col::Point { x, .. } => Some(x.clone()),
        Col::Piece(_) => None,
    }
}

/// y = ax + b with a = lim f(x)/x and b = lim (f(x) - ax), when both are finite (a ≠ 0).
fn oblique(a: &mut Arena, f: Id, pt: Point, steps: &mut Vec<Step>) {
    let x = a.x();
    let q = a.div(f, x);
    let Some(Limit::Finite(k)) = limit_at(a, q, pt) else { return };
    if a.as_num(k) == Some(crate::rat::Rat::ZERO) {
        return;
    }
    let kx = a.mul(&[k, x]);
    let r = a.sub(f, kx);
    let Some(Limit::Finite(b)) = limit_at(a, r, pt) else { return };
    let line = a.add(&[kx, b]);
    steps.push(Step::new("st.asym_o", vec![Arg::E(line), limit::point_arg(pt)]));
}

/// `]-∞ ; 1[ ∪ ]1 ; +∞[` (French and Arabic notation) or `(-∞, 1) ∪ (1, +∞)` (English).
pub fn set_text(a: &Arena, lang: Lang, set: &Set) -> String {
    if set.len() == 1 && set[0] == (End::NegInf, End::PosInf) {
        return "ℝ".into();
    }
    // ℝ minus a few points.
    let holes = set.windows(2).all(|w| matches!((w[0].1, w[1].0), (End::At(p, false), End::At(q, false)) if p == q));
    if set.len() > 1 && holes && set[0].0 == End::NegInf && set[set.len() - 1].1 == End::PosInf {
        let pts: Vec<String> = set.windows(2).map(|w| match w[0].1 {
            End::At(p, _) => crate::print::text(a, p.id),
            _ => unreachable!(),
        }).collect();
        return format!("ℝ \\ {{{}}}", pts.join(" ; "));
    }
    let en = lang == Lang::En;
    let end = |e: &End| match e {
        End::NegInf => "-∞".to_string(),
        End::PosInf => "+∞".to_string(),
        End::At(p, _) => crate::print::text(a, p.id),
    };
    let parts: Vec<String> = set.iter().map(|(lo, hi)| {
        let lc = matches!(lo, End::At(_, true));
        let hc = matches!(hi, End::At(_, true));
        if en {
            format!("{}{}, {}{}", if lc { '[' } else { '(' }, end(lo), end(hi), if hc { ']' } else { ')' })
        } else {
            format!("{}{} ; {}{}", if lc { '[' } else { ']' }, end(lo), end(hi), if hc { ']' } else { '[' })
        }
    }).collect();
    parts.join(" ∪ ")
}

/// The variation table as text, three rows: x, f'(x), f(x).
pub fn table_text(a: &Arena, lang: Lang, table: &[Col]) -> String {
    let show = |arg: &Arg| crate::steps::render(a, lang, "fmt.arg", std::slice::from_ref(arg));
    let mut cols: Vec<[String; 3]> = Vec::new();
    for c in table {
        cols.push(match c {
            Col::Piece(Sign::Plus) => [String::new(), "+".into(), "↗".into()],
            Col::Piece(Sign::Minus) => [String::new(), "-".into(), "↘".into()],
            Col::Piece(Sign::Undefined) => [String::new(), String::new(), String::new()],
            Col::Point { x, d, left, value, right } => {
                let dv = match d {
                    PointKind::Zero => "0",
                    PointKind::Undefined => "‖",
                    PointKind::Plain => "",
                };
                let fv = match (value, left, right) {
                    (Some(v), _, _) => show(v),
                    (None, l, r) => format!("{}‖{}", l.as_ref().map(show).unwrap_or_default(), r.as_ref().map(show).unwrap_or_default()),
                };
                [show(x), dv.into(), fv]
            }
        });
    }
    let labels = ["x", "f'(x)", "f(x)"];
    let mut rows = [String::new(), String::new(), String::new()];
    for (r, label) in labels.iter().enumerate() {
        rows[r].push_str(&format!("{label:<6}│"));
    }
    for col in &cols {
        let w = col.iter().map(|s| s.chars().count()).max().unwrap_or(0) + 2;
        for r in 0..3 {
            let s = &col[r];
            let pad = w - s.chars().count();
            rows[r].push_str(&" ".repeat(pad / 2));
            rows[r].push_str(s);
            rows[r].push_str(&" ".repeat(pad - pad / 2));
        }
    }
    rows.iter().map(|r| r.trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

/// Fills the domain sentence, which needs the set printed for the language.
pub fn finish_steps(a: &Arena, lang: Lang, s: &mut Study) {
    let text = set_text(a, lang, &s.domain);
    for st in &mut s.steps {
        if st.key == "st.domain" {
            st.args = vec![Arg::S(text.clone())];
        }
        // Monotony intervals: closed at a value, open at ±∞ or where f is not defined.
        if let [Arg::Interval(lo, hi)] = st.args.as_slice() {
            let end = |x: &Arg| crate::steps::render(a, lang, "fmt.arg", std::slice::from_ref(x));
            let open = |x: &Arg| matches!(x, Arg::T(_)) || s.table.iter().any(|c| matches!(c, Col::Point { x: px, d: PointKind::Undefined, .. } if px == x));
            let (lo_open, hi_open) = (open(lo), open(hi));
            let t = if lang == Lang::En {
                format!("{}{}, {}{}", if lo_open { '(' } else { '[' }, end(lo), end(hi), if hi_open { ')' } else { ']' })
            } else {
                format!("{}{} ; {}{}", if lo_open { ']' } else { '[' }, end(lo), end(hi), if hi_open { '[' } else { ']' })
            };
            st.args = vec![Arg::S(t)];
        }
    }
}

pub fn uses_fun(a: &Arena, id: Id, f: Fun) -> bool {
    match a.node(id) {
        crate::expr::Node::Fun(g, u) => g == f || uses_fun(a, u, f),
        crate::expr::Node::Pow(b, e) => uses_fun(a, b, f) || uses_fun(a, e, f),
        crate::expr::Node::Add(..) | crate::expr::Node::Mul(..) => a.kids(id).iter().any(|&k| uses_fun(a, k, f)),
        _ => false,
    }
}
