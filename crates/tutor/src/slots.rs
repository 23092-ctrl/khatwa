//! Numbers in a question, read by rules: bounds of an integral, p, n and f of a sample,
//! (n, k) of a count… A small model copies a long function well but mixes up numbers;
//! rules don't. Each rule returns `None` when it is not sure, and the model's answer stays.

/// A number found in the text: `12`, `-3`, `0.25`, `2/5`, with its byte range.
#[derive(Clone, Debug)]
struct Num {
    text: String,
    start: usize,
    end: usize,
}

impl Num {
    fn is_int(&self) -> bool {
        self.text.chars().all(|c| c.is_ascii_digit() || c == '-')
    }
    fn value(&self) -> f64 {
        match self.text.split_once('/') {
            Some((a, b)) => a.parse::<f64>().unwrap_or(f64::NAN) / b.parse::<f64>().unwrap_or(f64::NAN),
            None => self.text.parse().unwrap_or(f64::NAN),
        }
    }
}

/// Numbers that stand alone (not part of a word like `x2`, `u₀`, `A(1, 2)` coordinates
/// are kept: callers decide).
fn numbers(q: &str) -> Vec<Num> {
    let b = q.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let prev_alpha = i > 0 && (b[i - 1].is_ascii_alphabetic() || b[i - 1] == b'^' || b[i - 1] == b'_');
            let mut start = i;
            if i > 0 && b[i - 1] == b'-' && (i < 2 || !b[i - 2].is_ascii_alphanumeric()) {
                start = i - 1;
            }
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            // A decimal (2.5) or a fraction (2/5).
            if j + 1 < b.len() && (b[j] == b'.' || b[j] == b'/') && b[j + 1].is_ascii_digit() {
                j += 1;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if !prev_alpha {
                out.push(Num { text: q[start..j].to_string(), start, end: j });
            }
            i = j;
        } else if q.is_char_boundary(i)
            && (b[i] == b'e' || q[i..].starts_with("π") || q[i..].starts_with("pi"))
            && (i == 0 || !b[i - 1].is_ascii_alphabetic())
        {
            // The constants e and π as numbers (bounds like "de 1 à e", "from 0 to π").
            let len = if b[i] == b'e' { 1 } else if q[i..].starts_with("π") { "π".len() } else { 2 };
            let j = i + len;
            if j >= b.len() || !b[j].is_ascii_alphabetic() {
                out.push(Num { text: q[i..j].to_string(), start: i, end: j });
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn after<'a>(q: &'a str, n: &Num) -> &'a str {
    &q[n.end..]
}

/// The text just before a number (lower case), to recognise `p =`, `n =`, `f =`.
fn before(q: &str, n: &Num, chars: usize) -> String {
    let s = &q[..n.start];
    let start = s.char_indices().rev().nth(chars.saturating_sub(1)).map_or(0, |(i, _)| i);
    s[start..].to_lowercase()
}

/// `de a à b`, `from a to b`, `entre a et b`, `between a and b`, `من a إلى b`, `بين a و b`,
/// `[a ; b]`, `k = a … n`: the last such pair in the question.
pub fn bounds(q: &str) -> Option<(String, String)> {
    let low = q.to_lowercase();
    let nums = numbers(q);
    // [a ; b] or [a, b]
    for w in nums.windows(2) {
        let between = &q[w[0].end..w[1].start];
        let open = before(q, &w[0], 2);
        if open.trim_end().ends_with('[') && matches!(between.trim(), ";" | ",") {
            return Some((w[0].text.clone(), w[1].text.clone()));
        }
    }
    let joins = [" à ", " a ", " to ", " et ", " and ", " إلى ", " و ", " حتى ", " jusqu'à ", " up to "];
    let mut best = None;
    for w in nums.windows(2) {
        let between = &q[w[0].end..w[1].start];
        if joins.iter().any(|j| between == *j || between.trim() == j.trim()) {
            let lead = before(q, &w[0], 12);
            if ["de ", "from ", "entre ", "between ", "من ", "بين ", "= ", "k=", "k = "].iter().any(|m| lead.ends_with(m)) {
                best = Some((w[0].text.clone(), w[1].text.clone()));
            }
        }
    }
    // An upper bound n: `de k = 1 à n`, `from 0 to n`, `حتى n`.
    if best.is_none() {
        for n in &nums {
            let rest = after(q, n).trim_start();
            for j in joins {
                if let Some(r) = rest.strip_prefix(j.trim()) {
                    let r = r.trim_start();
                    if r.starts_with('n') && !r[1..].starts_with(|c: char| c.is_alphabetic()) {
                        let lead = before(q, n, 12);
                        if ["de ", "from ", "من ", "= ", "k=", "k = "].iter().any(|m| lead.ends_with(m)) {
                            best = Some((n.text.clone(), "n".into()));
                        }
                    }
                }
            }
        }
    }
    let _ = low;
    best
}

/// The first number after one of the markers (`p =`, `n =`…).
fn tagged(q: &str, nums: &[Num], marks: &[&str]) -> Option<Num> {
    nums.iter().find(|n| {
        let b = before(q, n, 14);
        marks.iter().any(|m| b.trim_end().ends_with(m.trim_end()))
    }).cloned()
}

/// Corrects or completes the numeric arguments of `cmd` from the question.
pub fn fill(cmd: &str, model: &str, q: &str) -> Option<String> {
    let nums = numbers(q);
    let ints: Vec<&Num> = nums.iter().filter(|n| n.is_int() && !n.text.starts_with('-')).collect();
    match cmd {
        "integral" | "area" | "mean" | "sum" => {
            let (a, b) = bounds(q)?;
            let body = model.strip_prefix(cmd)?.trim();
            let body = body.split(" from ").next()?.trim();
            if body.is_empty() {
                return None;
            }
            Some(format!("{cmd} {body} from {a} to {b}"))
        }
        "limit" => {
            let low = q.to_lowercase();
            let body = model.strip_prefix("limit")?.trim();
            let f = body.rsplit_once(" at ").map_or(body, |(f, _)| f);
            let minus = ["-∞", "moins l'infini", "moins linfini", "minus infinity", "-inf", "ناقص ما لا نهاية", "-oo"].iter().any(|w| low.contains(w));
            let plus = ["+∞", "∞", "l'infini", "linfini", "infinity", "+inf", "اللانهاية", "ما لا نهاية", "+oo"].iter().any(|w| low.contains(w));
            let side = |s: &str| [format!("0{s}")].into_iter().find(|p| low.contains(p.as_str()));
            let pt = if minus {
                "-inf".to_string()
            } else if plus {
                "+inf".to_string()
            } else if low.contains("à droite") || low.contains("from the right") || low.contains("على اليمين") || side("⁺").is_some() || low.contains("0+") {
                "0+".into()
            } else if low.contains("à gauche") || low.contains("from the left") || low.contains("على اليسار") || side("⁻").is_some() || low.contains("0-") {
                "0-".into()
            } else {
                return None;
            };
            Some(format!("limit {f} at {pt}"))
        }
        "bary" | "line" | "plane" | "vectors" => {
            // Copy the points as written: from the first `X(` to the end of the last `)…`.
            let start = q.char_indices().find(|&(i, c)| c.is_ascii_alphabetic() && q[i + 1..].starts_with('('))?.0;
            let end = q.rfind(')')? + 1;
            let mut pts = q[start..end].to_string();
            if cmd == "bary" {
                // Weights after the last point.
                let tail: String = q[end..].chars().take_while(|c| *c == ':' || *c == '-' || c.is_ascii_digit()).collect();
                pts.push_str(&tail);
            }
            Some(format!("{cmd} {pts}"))
        }
        "gcd" | "bezout" if ints.len() >= 2 => Some(format!("{cmd} {} {}", ints[0].text, ints[1].text)),
        "factor" if !ints.is_empty() => Some(format!("factor {}", ints[0].text)),
        "fluct" => {
            let p = tagged(q, &nums, &["p =", "p=", "proportion annoncée est", "proportion"])?;
            let n = nums.iter().filter(|x| x.is_int() && x.value() >= 2.0).max_by(|a, b| a.value().total_cmp(&b.value()))?.clone();
            let f = nums.iter().find(|x| !x.is_int() && x.start != p.start).cloned();
            Some(match f {
                Some(f) => format!("fluct {} {} {}", p.text, n.text, f.text),
                None => format!("fluct {} {}", p.text, n.text),
            })
        }
        "confidence" => {
            let f = tagged(q, &nums, &["f =", "f=", "fréquence", "frequency", "تواتر"]).or_else(|| nums.iter().find(|x| !x.is_int()).cloned())?;
            let n = nums.iter().filter(|x| x.is_int() && x.value() >= 2.0).max_by(|a, b| a.value().total_cmp(&b.value()))?.clone();
            Some(format!("confidence {} {}", f.text, n.text))
        }
        "comb" => {
            // C(n ; k), or "k … parmi / among / out of / من بين / من n"
            if let Some(c) = q.find(['C', 'c']).filter(|&i| q[i + 1..].starts_with('(')) {
                let inner: Vec<&Num> = ints.iter().copied().filter(|x| x.start > c).take(2).collect();
                if inner.len() == 2 {
                    return Some(format!("comb {} {}", inner[0].text, inner[1].text));
                }
            }
            if ints.len() >= 2 {
                let (k, n) = (ints[0], ints[1]);
                let between = q[k.end..n.start].to_lowercase();
                if ["parmi", "among", "out of", "من بين", "من", "a un ensemble", "ensemble à", "ensemble a"].iter().any(|m| between.contains(m)) {
                    return Some(format!("comb {} {}", n.text, k.text));
                }
                let (big, small) = if n.value() >= k.value() { (n, k) } else { (k, n) };
                return Some(format!("comb {} {}", big.text, small.text));
            }
            None
        }
        "binom" => {
            let p = nums.iter().find(|x| !x.is_int())?.clone();
            let n = tagged(q, &nums, &["b(", "répète", "repeated", "تجربة", "effectue", "tirages"]).or_else(|| ints.first().map(|x| (*x).clone()))?;
            let k = tagged(q, &nums, &["x =", "x=", "exactement", "exactly", "على"]).or_else(|| ints.iter().rev().find(|x| x.start != n.start).map(|x| (*x).clone()))?;
            Some(format!("binom {} {} {}", n.text, p.text, k.text))
        }
        "powmod" => {
            // a^n … m
            let caret = q.find('^')?;
            let a = nums.iter().rev().find(|x| x.end == caret || x.end + 1 == caret)?;
            let n = numbers(&q[caret + 1..]).into_iter().next()?;
            let m = nums.iter().find(|x| x.start > caret + 1 + n.end)?;
            Some(format!("powmod {} {} {}", a.text, n.text, m.text))
        }
        "congr" => {
            let eq = q.find('≡')?;
            let a = nums.iter().rev().find(|x| x.end <= eq)?;
            let rest: Vec<&Num> = nums.iter().filter(|x| x.start > eq).collect();
            if rest.len() < 2 {
                return None;
            }
            Some(format!("congr {} {} {}", a.text, rest[0].text, rest[1].text))
        }
        "dioph" => {
            // ax + by = c
            let x = q.find("x +").or_else(|| q.find("x+"))?;
            let a = nums.iter().rev().find(|n| n.end == x)?;
            let y = q[x..].find('y')? + x;
            let b = nums.iter().rev().find(|n| n.end == y)?;
            let c = nums.iter().find(|n| n.start > y)?;
            Some(format!("dioph {} {} {}", a.text, b.text, c.text))
        }
        "bayes" if nums.len() >= 3 => {
            let p: Vec<&Num> = nums.iter().filter(|x| !x.is_int()).collect();
            if p.len() < 3 {
                return None;
            }
            Some(format!("bayes {} ; {} ; {}", p[0].text, p[1].text, p[2].text))
        }
        "matrix pow" => {
            let close = q.rfind(']')?;
            let open = q[..close].rfind('[')?;
            let mat = &q[open..=close];
            let tail = &q[close + 1..];
            let head = &q[..open];
            // The exponent: after `^`, `puissance`, `power`, `أس`, else n.
            let exp = [tail, head].iter().find_map(|part| {
                let p = part.find('^').map(|i| i + 1).or_else(|| ["puissance", "power", "أس"].iter().find_map(|w| part.find(w).map(|i| i + w.len())))?;
                let rest = part[p..].trim_start();
                let tok: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                (!tok.is_empty()).then_some(tok)
            })?;
            let exp = if exp.chars().all(|c| c.is_ascii_digit()) || exp == "n" { exp } else { "n".into() };
            Some(format!("matrix pow {mat} {exp}"))
        }
        _ => None,
    }
}
