//! Exercise generator for the training set: random bac-style exercises, solved by the
//! engine in every language, each one checked numerically before it is kept.
//! Deterministic: the same seed gives the same exercises.

use crate::expr::Arena;
use crate::print;
use crate::rat::Rat;
use crate::{Lang, MathError, Worked};

/// SplitMix64: tiny, fast, reproducible everywhere.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next_u64() % (hi - lo + 1) as u64) as i64
    }
    /// Uniform in `lo..=hi`, never 0.
    pub fn nonzero(&mut self, lo: i64, hi: i64) -> i64 {
        loop {
            let v = self.range(lo, hi);
            if v != 0 {
                return v;
            }
        }
    }
    pub fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.next_u64() as usize % xs.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    Derive,
    Solve { complex: bool },
}

pub const TOPICS: [&str; 8] =
    ["deriv.poly", "deriv.product", "deriv.quotient", "deriv.chain", "eq.linear", "eq.quad", "eq.cubic", "eq.complex"];

/// Polynomial text from coefficients (constant first), as the engine prints it.
fn poly(cs: &[i64]) -> String {
    let mut a = Arena::new();
    let rs: Vec<Rat> = cs.iter().map(|&c| Rat::int(c as i128)).collect();
    let id = a.from_poly(&rs);
    print::text(&a, id)
}

fn wrap(s: &str) -> String {
    if s.contains(' ') { format!("({s})") } else { s.to_string() }
}

/// One random exercise of `topic`: what to do, and the input as a student would type it.
pub fn exercise(rng: &mut Rng, topic: &str) -> (Task, String) {
    let r = rng;
    match topic {
        "deriv.poly" => {
            let deg = r.range(2, 4) as usize;
            let mut cs: Vec<i64> = (0..deg).map(|_| r.range(-9, 9)).collect();
            cs.push(r.nonzero(-5, 5));
            (Task::Derive, poly(&cs))
        }
        "deriv.product" => {
            let lin = poly(&[r.range(-6, 6), r.nonzero(-4, 4)]);
            let c = r.nonzero(-3, 3);
            let g = r.pick(&["e^x", "ln(x)", "sin(x)", "cos(x)", "√x"]);
            let g = if g == "e^x" && r.range(0, 1) == 1 { format!("e^({})", poly(&[0, c])) } else { g.to_string() };
            (Task::Derive, format!("{}·{g}", wrap(&lin)))
        }
        "deriv.quotient" => match r.range(0, 2) {
            0 => loop {
                let (a, b, c, d) = (r.nonzero(-6, 6), r.range(-6, 6), r.nonzero(-4, 4), r.nonzero(-6, 6));
                if a * d - b * c != 0 {
                    break (Task::Derive, format!("({})/({})", poly(&[b, a]), poly(&[d, c])));
                }
            },
            1 => (Task::Derive, format!("({})/({})", poly(&[r.range(-5, 5), r.range(-5, 5), r.nonzero(-3, 3)]), poly(&[r.nonzero(-5, 5), 1]))),
            _ => (Task::Derive, format!("{}/x", r.pick(&["ln(x)", "e^x", "(ln(x) + 1)", "(1 - ln(x))"]))),
        },
        "deriv.chain" => {
            let inner = poly(&[r.range(-5, 5), r.nonzero(-4, 4)]);
            let s = match r.range(0, 5) {
                0 => format!("e^({})", poly(&[r.range(-3, 3), r.range(-3, 3), r.nonzero(-2, 2)])),
                1 => format!("ln({})", poly(&[r.range(1, 6), 0, r.range(1, 4)])),
                2 => format!("√({})", inner),
                3 => format!("({inner})^{}", r.range(2, 5)),
                4 => format!("sin({inner})"),
                _ => format!("cos({inner})"),
            };
            (Task::Derive, s)
        }
        "eq.linear" => {
            let (a, c) = loop {
                let (a, c) = (r.nonzero(-9, 9), r.range(-9, 9));
                if a != c {
                    break (a, c);
                }
            };
            (Task::Solve { complex: false }, format!("{} = {}", poly(&[r.range(-12, 12), a]), poly(&[r.range(-12, 12), c])))
        }
        "eq.quad" => {
            let cs = if r.range(0, 1) == 0 {
                // Nice roots: a(x - p)(x - q).
                let (a, p, q) = (r.nonzero(-3, 3), r.range(-7, 7), r.range(-7, 7));
                vec![a * p * q, -a * (p + q), a]
            } else {
                vec![r.range(-9, 9), r.range(-9, 9), r.nonzero(-4, 4)]
            };
            (Task::Solve { complex: false }, format!("{} = 0", poly(&cs)))
        }
        "eq.cubic" => {
            // (x - p)(a x² + b x + c)
            let (p, a, b, c) = (r.range(-3, 3), r.nonzero(-2, 2), r.range(-6, 6), r.range(-6, 6));
            let cs = [-p * c, c - p * b, b - p * a, a];
            (Task::Solve { complex: r.range(0, 2) == 0 }, format!("{} = 0", poly(&cs)))
        }
        _ => {
            // a(z² - 2αz + α² + β²): roots α ± βi.
            let (a, al, be) = (r.nonzero(-2, 2), r.range(-5, 5), r.nonzero(1, 5));
            let cs = [a * (al * al + be * be), -2 * a * al, a];
            (Task::Solve { complex: true }, format!("{} = 0", poly(&cs)))
        }
    }
}

pub fn work(task: Task, input: &str, lang: Lang) -> Result<Worked, MathError> {
    match task {
        Task::Derive => crate::derive(input, lang),
        Task::Solve { complex } => crate::solve(input, lang, complex),
    }
}

/// Languages that have their own sentences (Hassaniya is skipped until written).
pub fn languages() -> Vec<Lang> {
    Lang::ALL.into_iter().filter(|l| l.has_own("q.derive")).collect()
}

/// JSON string literal.
pub fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn json_line(id: &str, topic: &str, lang: Lang, input: &str, w: &Worked) -> String {
    let steps: Vec<String> = w.steps.iter().map(|s| json_str(s)).collect();
    format!(
        "{{\"id\":{},\"topic\":{},\"lang\":\"{}\",\"input\":{},\"question\":{},\"steps\":[{}],\"answer\":{}}}",
        json_str(id),
        json_str(topic),
        lang.code(),
        json_str(input),
        json_str(&w.question),
        steps.join(","),
        json_str(&w.answer)
    )
}
