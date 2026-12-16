//! Verified quizzes: a random exercise for an IPN chapter, solved by the engine, with three
//! wrong choices taken from other exercises of the same kind (so they look plausible and are
//! certainly wrong). New exercises every time, no question bank.

use crate::exercises::Rng;
use crate::{Lang, MathError, Worked};

/// The chapters a quiz can be drawn from (ids used by the app's roadmap).
pub const CHAPTERS: [&str; 15] = [
    "derivatives", "limits", "study", "lnexp", "equations", "integrals", "ode", "sequences", "complex",
    "transformations", "arithmetic", "probability", "matrices", "geometry", "conics",
];

fn pick<'a>(r: &mut Rng, xs: &[&'a str]) -> &'a str {
    xs[r.next_u64() as usize % xs.len()]
}

fn nz(r: &mut Rng, lo: i64, hi: i64) -> i64 {
    r.nonzero(lo, hi)
}

fn sgn(c: i64) -> String {
    if c < 0 { format!("- {}", -c) } else { format!("+ {c}") }
}

/// One random command for the chapter.
pub fn command(chapter: &str, r: &mut Rng) -> Option<String> {
    let (a, b, c) = (nz(r, -5, 5), r.range(-6, 6), nz(r, 1, 4));
    Some(match chapter {
        "derivatives" => {
            let f = pick(r, &["x^3 - 3x", "x e^x", "ln(x^2 + 1)", "(2x + 1)/(x - 3)", "x^2 ln x", "√(3x + 1)", "e^(-x^2)", "sin(2x) + cos x"]);
            let g = format!("{a}x^2 {} x {}", sgn(b), sgn(c as i64));
            format!("derive {}", if r.range(0, 1) == 0 { f.to_string() } else { g })
        }
        "limits" => {
            let (f, p) = *[
                ("(2x^2 + 1)/(x^2 - 3)", "+inf"), ("x e^(-x)", "+inf"), ("ln(x)/x", "+inf"), ("x ln x", "0+"),
                ("(x^2 - 1)/(x - 1)", "1"), ("(e^x - 1)/x", "0"), ("sin(x)/x", "0"), ("√(x^2 + 1) - x", "+inf"),
                ("(x + 1)/(x - 2)", "2+"), ("x^3 - 5x^2", "-inf"),
            ]
            .get(r.next_u64() as usize % 10)?;
            format!("limit {f} at {p}")
        }
        // Quizzes need one-line answers: the tangent line, or f' (whose sign gives the variations).
        "study" => {
            let f = pick(r, &["x^3 - 3x + 1", "(x^2 + 1)/(x - 1)", "x ln x", "(x + 1)e^(-x)", "x e^x", "ln(x)/x", "x^2 e^x"]);
            if r.range(0, 1) == 0 { format!("tangent {f} at {}", r.range(2, 3)) } else { format!("derive {f}") }
        }
        "lnexp" => format!("solve {}", pick(r, &["e^(2x) - 3e^x + 2 = 0", "ln(x) = 2", "ln(x)^2 - ln x - 2 = 0", "ln(x) > 1", "e^x - 1 <= 0", "e^(2x) - 5e^x + 6 = 0"])),
        "equations" => {
            let (p, q) = (r.range(-5, 5), r.range(-5, 5));
            format!("solve x^2 {} x {} = 0", sgn(-(p + q)), sgn(p * q))
        }
        "integrals" => {
            let f = pick(r, &["x e^x", "2x/(x^2 + 1)", "1/x", "e^(2x)", "x^2", "cos x"]);
            let lo = if f == "1/x" { 1 } else { 0 };
            format!("integral {f} from {lo} to {}", lo + r.range(1, 2))
        }
        "ode" => pick(r, &["ode y' = 2y + 3", "ode y' + y = 0 ; y(0) = 2", "ode y'' + 4y = 0 ; y(0) = 1 ; y'(0) = 2", "ode y'' - 3y' + 2y = 0", "ode y'' + 2y' + 5y = 0"]).to_string(),
        "sequences" => {
            let u0 = r.range(-3, 5);
            pick(r, &["recur 0.5u + 3", "recur u + 4", "recur 3u", "recur 1/3u + 2"]).to_string() + &format!(" ; {u0}")
        }
        "complex" => {
            if r.range(0, 1) == 0 {
                format!("complex {}", pick(r, &["1 + i", "(1+i)/(1-i)", "√3 + i", "(1 + i√3)^3", "1 - i", "-1 + i√3"]))
            } else {
                let (al, be) = (r.range(-3, 3), nz(r, 1, 4));
                format!("solvec z^2 {} z {} = 0", sgn(-2 * al), sgn(al * al + be * be))
            }
        }
        "transformations" => format!("transform {}", pick(r, &["iz + 1", "2z - 1", "(1+i)z + 2", "z + 3 - i", "-z + 2i", "(1 - i)z"])),
        "arithmetic" => {
            let (x, y) = (r.range(12, 300), r.range(12, 300));
            match r.range(0, 2) {
                0 => format!("gcd {x} {y}"),
                1 => format!("powmod {} {} {}", r.range(2, 9), r.range(50, 3000), pick(r, &["5", "7", "9", "11"])),
                _ => format!("congr {} {} {}", r.range(2, 9), r.range(1, 9), pick(r, &["5", "7", "11", "13"])),
            }
        }
        "probability" => {
            let n = r.range(4, 10);
            if r.range(0, 1) == 0 {
                format!("comb {n} {}", r.range(1, n - 1))
            } else {
                format!("binom {n} {} {}", pick(r, &["1/2", "1/3", "1/4", "2/5"]), r.range(0, n))
            }
        }
        "matrices" => {
            let m = format!("[{} {} ; {} {}]", nz(r, -4, 4), r.range(-4, 4), r.range(-4, 4), nz(r, -4, 4));
            format!("matrix {} {m}", pick(r, &["det", "inv"]))
        }
        "geometry" => {
            let p = |r: &mut Rng| format!("({}, {}, {})", r.range(-3, 3), r.range(-3, 3), r.range(-3, 3));
            format!("plane A{} B{} C{}", p(r), p(r), p(r))
        }
        "conics" => {
            let (p, q) = (r.range(1, 9), r.range(1, 9));
            pick(r, &["ellipse", "hyperbola", "parabola"]).replace("ellipse", &format!("conic {p}x^2 + {q}y^2 - {} = 0", p * q)).replace("hyperbola", &format!("conic x^2 - {q}y^2 - {q} = 0")).replace("parabola", &format!("conic y^2 - {}x = 0", 2 * p))
        }
        _ => return None,
    })
}

/// A quiz question: the exercise, the four choices (one right), the worked solution.
pub struct Quiz {
    pub worked: Worked,
    pub choices: Vec<String>,
    pub right: usize,
}

/// The answer without the restated question: `2^2370 ≡ 1 [9]` → `1 [9]`,
/// `z = 1 - i, |z| = √2, …` → `|z| = √2, …`.
fn short(a: &str) -> String {
    if let Some((_, v)) = a.split_once('≡') {
        return v.trim().to_string();
    }
    // `∫ … = v` and `lim f(x) = v quand x → …` keep only v.
    if a.starts_with('∫')
        && let Some((_, v)) = a.rsplit_once(" = ")
    {
        return v.to_string();
    }
    if a.starts_with("lim")
        && let Some((_, v)) = a.split_once(" = ")
    {
        let v = [" quand", " as ", " عندما"].iter().fold(v, |v, w| v.split(w).next().unwrap_or(v));
        return v.trim_end_matches('.').to_string();
    }
    if a.starts_with("z = ")
        && let Some((_, v)) = a.split_once(", ")
    {
        return v.to_string();
    }
    a.to_string()
}

/// The command of the first verified exercise for this seed (same draw as `quiz`).
fn worked_command(chapter: &str, seed: u64, lang: Lang) -> Result<String, MathError> {
    let mut r = Rng::new(seed);
    (0..20)
        .find_map(|_| {
            let c = command(chapter, &mut r)?;
            crate::run(&c, lang).ok().filter(|w| w.verified && !w.answer.contains('\n')).map(|_| c)
        })
        .ok_or(MathError::Unsupported)
}

/// The command with one of its integers changed by ±1 or ±2. The point of a limit
/// (after `at`) stays: it is what makes the exercise what it is.
fn mutate(cmd: &str, r: &mut Rng) -> Option<String> {
    if let Some(i) = cmd.find(" at ") {
        return mutate(&cmd[..i], r).map(|head| format!("{head}{}", &cmd[i..]));
    }
    let b = cmd.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            spans.push((s, i));
        } else {
            i += 1;
        }
    }
    if spans.is_empty() {
        // No number to change ("derive x", "sin(x)/x"): a coefficient on one x instead.
        let xs: Vec<usize> = (0..b.len()).filter(|&i| b[i] == b'x' && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) && b.get(i + 1).is_none_or(|c| !c.is_ascii_alphanumeric())).collect();
        let i = *xs.get(r.next_u64() as usize % xs.len().max(1))?;
        // In brackets: "sin(x)/x" must give "sin(x)/(2x)", not "(sin(x)/2)·x".
        return Some(format!("{}({}x){}", &cmd[..i], 2 + r.next_u64() % 2, &cmd[i + 1..]));
    }
    let (s, e) = spans[r.next_u64() as usize % spans.len()];
    let v: i64 = cmd[s..e].parse().ok()?;
    let d = [-2, -1, 1, 2][r.next_u64() as usize % 4];
    let nv = (v + d).max(1);
    if nv == v {
        return None;
    }
    Some(format!("{}{}{}", &cmd[..s], nv, &cmd[e..]))
}

pub fn quiz(chapter: &str, seed: u64, lang: Lang) -> Result<Quiz, MathError> {
    if chapter == "genetics" {
        return crate::genetics::quiz(seed, lang);
    }
    if chapter == "heritage" {
        return crate::heritage::quiz(seed, lang);
    }
    if chapter == "measures" {
        return crate::measures::quiz(seed, lang);
    }
    if let Some(ch) = chapter.strip_prefix("phys.") {
        return crate::phys::quiz(ch, seed, lang);
    }
    let mut r = Rng::new(seed);
    // A first exercise the engine solves and verifies.
    let worked = (0..20)
        .find_map(|_| {
            let c = command(chapter, &mut r)?;
            crate::run(&c, lang).ok().filter(|w| w.verified && !w.answer.contains('\n'))
        })
        .ok_or(MathError::Unsupported)?;
    // Wrong choices: answers to the same exercise with one number changed, so they look
    // right at first sight. Choices show the value only (not the restated question).
    let right_cmd = worked_command(chapter, seed, lang)?;
    let mut choices = vec![short(&worked.answer)];
    for _ in 0..80 {
        if choices.len() == 4 {
            break;
        }
        let Some(c) = mutate(&right_cmd, &mut r) else { break };
        if let Ok(w) = crate::run(&c, lang) {
            let a = short(&w.answer);
            if !choices.contains(&a) && !a.contains('\n') {
                choices.push(a);
            }
        }
    }
    // Not enough numbers to change: answers to other exercises of the same kind.
    let kind = right_cmd.split_whitespace().next().unwrap_or("");
    for _ in 0..80 {
        if choices.len() == 4 {
            break;
        }
        let Some(c) = command(chapter, &mut r) else { break };
        if !c.starts_with(kind) {
            continue;
        }
        if let Ok(w) = crate::run(&c, lang) {
            let a = short(&w.answer);
            if !choices.contains(&a) && !a.contains('\n') {
                choices.push(a);
            }
        }
    }
    if choices.len() < 2 {
        return Err(MathError::Unsupported);
    }
    // Shuffle, remembering where the right one goes.
    let mut idx: Vec<usize> = (0..choices.len()).collect();
    for i in (1..idx.len()).rev() {
        let j = r.next_u64() as usize % (i + 1);
        idx.swap(i, j);
    }
    let right = idx.iter().position(|&i| i == 0).unwrap_or(0);
    let choices = idx.into_iter().map(|i| choices[i].clone()).collect();
    Ok(Quiz { worked, choices, right })
}

/// A quiz on a given exercise: the command with its numbers varied (a new exercise each
/// time, same method), solved and verified, with distractors as in `quiz`.
pub fn quiz_from(cmd: &str, seed: u64, lang: Lang) -> Result<Quiz, MathError> {
    if cmd.starts_with("cross ") {
        return crate::genetics::quiz(seed, lang);
    }
    if cmd.starts_with("heritage ") {
        return crate::heritage::quiz(seed, lang);
    }
    if cmd.starts_with("measure ") {
        return crate::measures::quiz(seed, lang);
    }
    if let Some(id) = cmd.strip_prefix("physex ").or_else(|| cmd.strip_prefix("physquiz ")) {
        return crate::phys::quiz(id.trim(), seed, lang);
    }
    let mut r = Rng::new(seed);
    // A variant the engine verifies (or the exercise itself).
    let mut base = cmd.to_string();
    for _ in 0..12 {
        let cand = if r.range(0, 3) == 0 { cmd.to_string() } else { mutate(cmd, &mut r).unwrap_or_else(|| cmd.to_string()) };
        if crate::run(&cand, lang).is_ok_and(|w| w.verified && !w.answer.contains('\n')) {
            base = cand;
            break;
        }
    }
    let worked = crate::run(&base, lang)?;
    if worked.answer.contains('\n') {
        return Err(MathError::Unsupported);
    }
    let mut choices = vec![short(&worked.answer)];
    for _ in 0..80 {
        if choices.len() == 4 {
            break;
        }
        let Some(c) = mutate(&base, &mut r) else { break };
        if let Ok(w) = crate::run(&c, lang) {
            let a = short(&w.answer);
            if !choices.contains(&a) && !a.contains('\n') {
                choices.push(a);
            }
        }
    }
    if choices.len() < 2 {
        return Err(MathError::Unsupported);
    }
    let mut idx: Vec<usize> = (0..choices.len()).collect();
    for i in (1..idx.len()).rev() {
        let j = r.next_u64() as usize % (i + 1);
        idx.swap(i, j);
    }
    let right = idx.iter().position(|&i| i == 0).unwrap_or(0);
    let choices = idx.into_iter().map(|i| choices[i].clone()).collect();
    Ok(Quiz { worked, choices, right })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiz_from_commands_without_numbers() {
        for cmd in ["derive x", "limit sin(x)/x at 0", "derive exp(x)"] {
            let q = quiz_from(cmd, 3, Lang::Fr);
            assert!(q.as_ref().is_ok_and(|q| q.choices.len() >= 2), "{cmd}: {:?}", q.err());
        }
    }
}

#[test]
fn asymptotes_are_found_and_checked() {
    for (f, want) in [("(x + 2)/(x - 1)", "y = 1 est une asymptote horizontale en ±∞ ; La droite x = 1"), ("(x^2 + 1)/(x - 1)", "y = x + 1 est une asymptote oblique"), ("ln(x)", "x = 0"), ("x^2", "pas d'asymptote")] {
        let w = crate::run(&format!("asymptotes {f}"), Lang::Fr).unwrap();
        assert!(w.verified && w.answer.contains(want), "{f}: {}", w.answer);
    }
}
