//! Islamic measures (Mathématiques 7AS Lettres originales, « تنظيم المعطيات », unit 2):
//! between themselves (exact ratios: 1 صاع = 4 أمداد, 10 دراهم = 7 مثاقيل…) and to the
//! metric units (approximate, the values of the IPN textbook's tables, which vary with the
//! schools of law, as the textbook says).
//!
//! Command: `measure 3 وسق kg`, `measure 7 مثقال درهم`.

use crate::steps::{isolate_math, Lang};
use crate::{MathError, Worked};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Dim {
    Capacity,
    Weight,
    Length,
}

struct Unit {
    /// Singular first, then plurals and accusatives.
    names: &'static [&'static str],
    fr: &'static str,
    dim: Dim,
    /// In the reference unit of the dimension (مد, درهم, ذراع), exact.
    ratio: (u64, u64),
    /// In kg, g or m, from the textbook's tables.
    metric: f64,
}

const UNITS: [Unit; 28] = [
    Unit { names: &["مد", "أمداد", "مدا", "المد", "مدين"], fr: "mudd", dim: Dim::Capacity, ratio: (1, 1), metric: 0.625 },
    Unit { names: &["قسط", "القسط"], fr: "qist", dim: Dim::Capacity, ratio: (2, 1), metric: 1.25 },
    Unit { names: &["صاع", "أصواع", "آصع", "صاعا", "الصاع", "صيعان"], fr: "sâ'", dim: Dim::Capacity, ratio: (4, 1), metric: 2.5 },
    Unit { names: &["مكوك", "مكاكيك", "المكوك"], fr: "makkûk", dim: Dim::Capacity, ratio: (6, 1), metric: 3.75 },
    Unit { names: &["فرق", "الفرق"], fr: "faraq", dim: Dim::Capacity, ratio: (12, 1), metric: 7.5 },
    Unit { names: &["ويبة", "الويبة"], fr: "waiba", dim: Dim::Capacity, ratio: (16, 1), metric: 10.0 },
    Unit { names: &["مختوم", "المختوم"], fr: "makhtûm", dim: Dim::Capacity, ratio: (20, 1), metric: 12.5 },
    Unit { names: &["قفيز", "أقفزة", "القفيز"], fr: "qafîz", dim: Dim::Capacity, ratio: (48, 1), metric: 30.0 },
    Unit { names: &["مكتل", "المكتل"], fr: "miktal", dim: Dim::Capacity, ratio: (60, 1), metric: 37.5 },
    Unit { names: &["إردب", "أرادب", "الإردب", "اردب"], fr: "irdabb", dim: Dim::Capacity, ratio: (96, 1), metric: 60.0 },
    Unit { names: &["وسق", "أوسق", "أوساق", "وسقا", "الوسق"], fr: "wasq", dim: Dim::Capacity, ratio: (240, 1), metric: 150.0 },
    Unit { names: &["قيراط", "قراريط", "القيراط"], fr: "qîrât", dim: Dim::Weight, ratio: (1, 12), metric: 2.975 / 12.0 },
    Unit { names: &["دانق", "دوانق", "دانقا", "الدانق"], fr: "dâniq", dim: Dim::Weight, ratio: (1, 6), metric: 2.975 / 6.0 },
    Unit { names: &["درهم", "دراهم", "درهما", "الدرهم"], fr: "dirham", dim: Dim::Weight, ratio: (1, 1), metric: 2.975 },
    Unit { names: &["مثقال", "مثاقيل", "مثقالا", "المثقال", "دينار", "دنانير", "دينارا", "الدينار"], fr: "mithqâl", dim: Dim::Weight, ratio: (10, 7), metric: 4.25 },
    Unit { names: &["نواة", "النواة"], fr: "nawât", dim: Dim::Weight, ratio: (5, 1), metric: 14.875 },
    Unit { names: &["نش", "النش"], fr: "nashsh", dim: Dim::Weight, ratio: (20, 1), metric: 59.5 },
    Unit { names: &["أوقية", "أواق", "أوقيات", "الأوقية"], fr: "ûqiyya", dim: Dim::Weight, ratio: (40, 1), metric: 119.0 },
    Unit { names: &["رطل", "أرطال", "رطلا", "الرطل"], fr: "ratl", dim: Dim::Weight, ratio: (144, 1), metric: 428.4 },
    Unit { names: &["قنطار", "قناطير", "قنطارا", "القنطار"], fr: "qintâr", dim: Dim::Weight, ratio: (14400, 1), metric: 42840.0 },
    // A finger is 1/24 of a cubit and a barley grain 1/6 of a finger (Yaqut, Mu'jam al-buldan,
    // quoted at the bac LO 2023): 46 cm / 24 ≈ 1.9 cm, as the textbook's table gives.
    Unit { names: &["إصبع", "أصابع", "إصبعا", "أصبع", "أصبعا", "الإصبع", "الأصبع"], fr: "isba'", dim: Dim::Length, ratio: (1, 24), metric: 0.46 / 24.0 },
    Unit { names: &["حبة", "حبات", "حبة شعير", "الحبة"], fr: "habba", dim: Dim::Length, ratio: (1, 144), metric: 0.46 / 144.0 },
    Unit { names: &["ذراع", "أذرع", "ذراعا", "الذراع"], fr: "dhirâ'", dim: Dim::Length, ratio: (1, 1), metric: 0.46 },
    Unit { names: &["باع", "الباع"], fr: "bâ'", dim: Dim::Length, ratio: (4, 1), metric: 1.84 },
    Unit { names: &["ميل", "أميال", "ميلا", "الميل"], fr: "mîl", dim: Dim::Length, ratio: (3500, 1), metric: 1609.0 },
    Unit { names: &["فرسخ", "فراسخ", "فرسخا", "الفرسخ"], fr: "farsakh", dim: Dim::Length, ratio: (10500, 1), metric: 4827.0 },
    Unit { names: &["بريد", "برد", "البريد"], fr: "barîd", dim: Dim::Length, ratio: (42000, 1), metric: 19308.0 },
    Unit { names: &["مرحلة", "مراحل", "المرحلة"], fr: "marhala", dim: Dim::Length, ratio: (84000, 1), metric: 38616.0 },
];

/// Metric units: (names, dimension, value in kg or m, symbol).
const METRIC: [(&[&str], Dim, f64, &str); 7] = [
    (&["kg", "كلغ", "كغ", "كيلوغرام", "كيلوغراما", "kilogramme", "kilogrammes", "kilogram"], Dim::Capacity, 1.0, "kg"),
    (&["t", "طن", "tonne", "tonnes", "ton"], Dim::Capacity, 1000.0, "t"),
    (&["g", "غ", "غرام", "غراما", "gramme", "grammes", "gram"], Dim::Weight, 0.001, "g"),
    (&["mg"], Dim::Weight, 1e-6, "mg"),
    (&["m", "متر", "مترا", "أمتار", "mètre", "mètres", "metre", "meter"], Dim::Length, 1.0, "m"),
    (&["km", "كلم", "كيلومتر", "كيلومترا", "kilomètre", "kilomètres", "kilometer"], Dim::Length, 1000.0, "km"),
    (&["cm", "سم", "سنتيمتر", "centimètre", "centimètres"], Dim::Length, 0.01, "cm"),
];

#[derive(Clone, Copy, Debug)]
enum Any {
    Islamic(usize),
    /// Index in METRIC.
    Metric(usize),
}

fn strip(w: &str) -> &str {
    let w = w.trim_matches(|c: char| c.is_ascii_punctuation() || "؟،؛".contains(c));
    for p in ["بال", "وال", "إلى", "الى"] {
        if let Some(r) = w.strip_prefix(p) {
            if !r.is_empty() {
                return r;
            }
        }
    }
    w
}

fn find(w: &str) -> Option<Any> {
    let w0 = w.trim_matches(|c: char| c.is_ascii_punctuation() || "؟،؛".contains(c));
    let lw = w0.to_lowercase();
    for cand in [w0, strip(w0), w0.trim_start_matches('و').trim_start_matches('ب'), strip(w0).trim_start_matches('و')] {
        if let Some(i) = UNITS.iter().position(|u| u.names.contains(&cand) || u.names.iter().any(|n| format!("ال{}", n.trim_start_matches("ال")) == cand)) {
            return Some(Any::Islamic(i));
        }
    }
    if let Some(i) = UNITS.iter().position(|u| u.fr == lw) {
        return Some(Any::Islamic(i));
    }
    METRIC.iter().position(|m| m.0.contains(&lw.as_str()) || m.0.contains(&strip(w0))).map(Any::Metric)
}

/// Weight and capacity of grain share kg: the capacity tables give kilograms of wheat.
fn same_dim(a: Dim, b: Dim) -> bool {
    a == b || matches!((a, b), (Dim::Capacity, Dim::Weight) | (Dim::Weight, Dim::Capacity))
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn frac(n: u64, d: u64) -> String {
    let g = gcd(n, d).max(1);
    if d / g == 1 { format!("{}", n / g) } else { format!("{}/{}", n / g, d / g) }
}

/// A decimal number the way the textbook writes it: "2,5", "450", "0,496".
fn num(x: f64, lang: Lang) -> String {
    let s = if (x - x.round()).abs() < 1e-9 && x.abs() < 1e15 {
        format!("{}", x.round() as i64)
    } else {
        let s = format!("{:.4}", x);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if lang == Lang::En { s } else { s.replace('.', ",") }
}

fn name(a: Any, lang: Lang) -> String {
    match a {
        Any::Islamic(i) => if matches!(lang, Lang::Ar | Lang::Mey) { UNITS[i].names[0] } else { UNITS[i].fr }.to_string(),
        Any::Metric(i) => METRIC[i].3.to_string(),
    }
}

fn dim(a: Any) -> Dim {
    match a {
        Any::Islamic(i) => UNITS[i].dim,
        Any::Metric(i) => METRIC[i].1,
    }
}

fn tr(lang: Lang, k: &str) -> &'static str {
    let i = match lang { Lang::Fr => 0, Lang::Ar | Lang::Mey => 1, Lang::En => 2 };
    let t: [&str; 3] = match k {
        "q" => ["Convertir", "حوّل", "Convert"],
        "to" => ["en", "إلى", "to"],
        "rel" => ["Relation entre les deux unités", "العلاقة بين الوحدتين", "Relation between the two units"],
        "table" => ["Valeur approchée", "القيمة التقريبية", "Approximate value"],
        "note" => ["Ces valeurs varient selon les époques, les lieux et les écoles juridiques.", "تختلف هذه القيم باختلاف الزمان والمكان والمذاهب الفقهية.", "These values vary with time, place and the schools of law."],
        "so" => ["Donc", "إذن", "So"],
        "given" => ["Rapports donnés", "العلاقات المعطاة", "Given ratios"],
        "total" => ["Total", "المجموع", "Total"],
        _ => ["", "", ""],
    };
    t[i]
}

/// `3 وسق kg`, `7 مثقال درهم`.
pub fn measure(rest: &str, lang: Lang) -> Result<Worked, MathError> {
    // `measure 2 ميل + 2/3 فرسخ ذراع ; ميل = 4000 ذراع ; فرسخ = 3 ميل`: ratios given.
    if let Some((head, ratios)) = rest.split_once(';') {
        let mut given = Vec::new();
        for r in ratios.split(';') {
            let w: Vec<&str> = r.split_whitespace().filter(|w| *w != "=").collect();
            let (a, q, b) = match w.as_slice() {
                [a, q, b] => (unit_word(a).ok_or(MathError::Parse(0))?.0, number_at(&[q], 0).ok_or(MathError::Parse(0))?.0, unit_word(b).ok_or(MathError::Parse(0))?.0),
                _ => return Err(MathError::Parse(0)),
            };
            given.push((a, q, b));
        }
        let w: Vec<&str> = head.split_whitespace().collect();
        let to = unit_word(w.last().ok_or(MathError::Parse(0))?).ok_or(MathError::Unsupported)?.0;
        let mut amounts = Vec::new();
        for part in w[..w.len() - 1].join(" ").split('+') {
            let p: Vec<&str> = part.split_whitespace().collect();
            let (q, _) = number_at(&p, 0).ok_or(MathError::Parse(0))?;
            let u = unit_word(p.last().ok_or(MathError::Parse(0))?).ok_or(MathError::Unsupported)?.0;
            amounts.push((q, u));
        }
        return convert_given(&amounts, to, &given, lang);
    }
    let w: Vec<&str> = rest.split_whitespace().collect();
    if w.len() < 3 {
        return Err(MathError::Parse(0));
    }
    let n: f64 = w[0].replace(',', ".").parse().map_err(|_| MathError::Parse(0))?;
    let from = find(w[1]).ok_or(MathError::Unsupported)?;
    let to = find(&w[2..].join(" ")).or_else(|| find(w[2])).ok_or(MathError::Unsupported)?;
    convert(n, from, to, lang)
}

fn convert(n: f64, from: Any, to: Any, lang: Lang) -> Result<Worked, MathError> {
    if !same_dim(dim(from), dim(to)) {
        return Err(MathError::Unsupported);
    }
    let shown_n = num(n, lang);
    let question = format!("{} {shown_n} {} {} {}", tr(lang, "q"), name(from, lang), tr(lang, "to"), name(to, lang));
    let mut steps = Vec::new();
    let (value, exact) = match (from, to) {
        (Any::Islamic(a), Any::Islamic(b)) => {
            if UNITS[a].dim != UNITS[b].dim {
                return Err(MathError::Unsupported);
            }
            // 1 a = ra/rb b, exactly.
            let (n1, d1) = UNITS[a].ratio;
            let (n2, d2) = UNITS[b].ratio;
            let (p, q) = (n1 * d2, d1 * n2);
            steps.push(format!("{} : 1 {} = {} {}", tr(lang, "rel"), name(from, lang), frac(p, q), name(to, lang)));
            let v = n * p as f64 / q as f64;
            steps.push(format!("{shown_n} × {} = {}", frac(p, q), num(v, lang)));
            (v, true)
        }
        (Any::Islamic(a), Any::Metric(m)) => {
            let per = to_metric(a, m);
            steps.push(format!("{} : 1 {} ≈ {} {}", tr(lang, "table"), name(from, lang), num(per, lang), METRIC[m].3));
            let v = n * per;
            steps.push(format!("{shown_n} × {} ≈ {}", num(per, lang), num(v, lang)));
            (v, false)
        }
        (Any::Metric(m), Any::Islamic(b)) => {
            // Back: divide by the unit's metric value.
            let per = to_metric(b, m);
            steps.push(format!("{} : 1 {} ≈ {} {}", tr(lang, "table"), name(to, lang), num(per, lang), METRIC[m].3));
            let v = n / per;
            steps.push(format!("{shown_n} ÷ {} ≈ {}", num(per, lang), num(v, lang)));
            (v, false)
        }
        _ => return Err(MathError::Unsupported),
    };
    if !exact {
        steps.push(tr(lang, "note").to_string());
    }
    let answer = format!("{shown_n} {} {} {} {}", name(from, lang), if exact { "=" } else { "≈" }, num(value, lang), name(to, lang));
    steps.push(format!("{} {answer}", tr(lang, "so")));
    let iso = |s: String| if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s };
    Ok(Worked { question: iso(question), steps: steps.into_iter().map(iso).collect(), answer: iso(answer), verified: value.is_finite() })
}

// ---- ratios given in the question ------------------------------------------------------------
// Exams often quote a source with its own ratios ("والفرسخ ثلاثة أميال، والميل أربعة آلاف
// ذراع، والذراع أربع وعشرون إصبعا"): those win over the table, which follows other authors.

/// An exact fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Q(i128, i128);

impl Q {
    fn new(n: i128, d: i128) -> Q {
        let g = gcd128(n.abs(), d.abs()).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Q(s * n / g, s * d / g)
    }
    fn mul(self, o: Q) -> Q {
        Q::new(self.0 * o.0, self.1 * o.1)
    }
    fn add(self, o: Q) -> Q {
        Q::new(self.0 * o.1 + o.0 * self.1, self.1 * o.1)
    }
    fn inv(self) -> Q {
        Q::new(self.1, self.0)
    }
    fn show(self) -> String {
        if self.1 == 1 { self.0.to_string() } else { format!("{}/{}", self.0, self.1) }
    }
}

fn gcd128(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { gcd128(b, a % b) }
}

/// The Islamic unit of a word, and 2 for a dual ("ميلان", "ذراعين").
fn unit_word(w: &str) -> Option<(usize, i128)> {
    for cand in [w, w.trim_start_matches('ف')] {
        if let Some(Any::Islamic(i)) = find(cand) {
            return Some((i, 1));
        }
    }
    let w = w.trim_matches(|c: char| c.is_ascii_punctuation() || "؟،؛".contains(c)).trim_start_matches('و');
    for suffix in ["ان", "ين"] {
        if let Some(stem) = w.strip_suffix(suffix) {
            if let Some(i) = UNITS.iter().position(|u| u.names[0] == stem || u.names[0] == stem.trim_start_matches("ال")) {
                return Some((i, 2));
            }
        }
    }
    None
}

/// A number in digits ("4000", "2/3", "1,5") or in Arabic words ("أربعة آلاف", "اثنا عشر ألف",
/// "أربع وعشرون", "ثلثا"). Returns the value and the number of words read.
fn number_at(words: &[&str], i: usize) -> Option<(Q, usize)> {
    let w0 = words.get(i)?.trim_start_matches('و');
    if let Some((n, d)) = w0.split_once('/') {
        if let (Ok(n), Ok(d)) = (n.parse::<i128>(), d.parse::<i128>()) {
            return (d != 0).then(|| (Q::new(n, d), 1));
        }
    }
    if let Ok(n) = w0.parse::<i128>() {
        return Some((Q::new(n, 1), 1));
    }
    if let Some((a, b)) = w0.split_once([',', '.']) {
        if let (Ok(a), Ok(b)) = (a.parse::<i128>(), b.parse::<i128>()) {
            let d = 10i128.pow(b.to_string().len() as u32);
            return Some((Q::new(a * d + b, d), 1));
        }
    }
    const ONES: [(&str, i128); 22] = [
        ("واحد", 1), ("واحدة", 1), ("اثنان", 2), ("اثنتان", 2), ("اثنا", 2), ("اثني", 2), ("ثلاث", 3), ("ثلاثة", 3), ("أربع", 4), ("أربعة", 4),
        ("خمس", 5), ("خمسة", 5), ("ست", 6), ("ستة", 6), ("سبع", 7), ("سبعة", 7), ("ثماني", 8), ("ثمانية", 8), ("تسع", 9), ("تسعة", 9), ("عشر", 10), ("عشرة", 10),
    ];
    const TENS: [(&str, i128); 16] = [
        ("عشرون", 20), ("عشرين", 20), ("ثلاثون", 30), ("ثلاثين", 30), ("أربعون", 40), ("أربعين", 40), ("خمسون", 50), ("خمسين", 50),
        ("ستون", 60), ("ستين", 60), ("سبعون", 70), ("سبعين", 70), ("ثمانون", 80), ("ثمانين", 80), ("تسعون", 90), ("تسعين", 90),
    ];
    // Fractions: singular, dual ("ثلثا", "خمسا": two fifths); "خمس" alone is five, not a fifth.
    const FRACS: [(&str, i128, i128); 12] = [
        ("نصف", 1, 2), ("ثلث", 1, 3), ("ربع", 1, 4), ("سدس", 1, 6), ("ثلثا", 2, 3), ("ثلثي", 2, 3), ("ثلثان", 2, 3), ("ربعا", 2, 4), ("خمسا", 2, 5), ("خمسي", 2, 5), ("سدسا", 2, 6), ("سدسي", 2, 6),
    ];
    // Plural fractions after a number: "خمسة أسداس" = 5/6, "ثلاثة أخماس" = 3/5.
    const PLURAL: [(&str, i128); 7] = [("أثلاث", 3), ("أرباع", 4), ("أخماس", 5), ("أسداس", 6), ("أسباع", 7), ("أثمان", 8), ("أعشار", 10)];
    let plain = |w: &str| w.trim_start_matches('و').trim_matches(|c: char| c.is_ascii_punctuation() || "؟،؛".contains(c)).to_string();
    let first = plain(words[i]);
    if let Some(&(_, n, d)) = FRACS.iter().find(|f| f.0 == first) {
        return Some((Q::new(n, d), 1));
    }
    // Whole numbers: [ones] [عشر] [و tens] [مائة] [ألف / آلاف].
    let mut value: i128 = 0;
    let mut k = i;
    let mut any = false;
    let get = |k: usize| words.get(k).map(|w| plain(w));
    if let Some(n) = get(k).and_then(|w| ONES.iter().find(|o| o.0 == w).map(|o| o.1)) {
        value = n;
        k += 1;
        any = true;
        // 11–19: "اثنا عشر".
        if n < 10 && get(k).is_some_and(|w| w == "عشر" || w == "عشرة") {
            value += 10;
            k += 1;
        }
    }
    if let Some(n) = get(k).and_then(|w| TENS.iter().find(|t| t.0 == w).map(|t| t.1)) {
        value += n;
        k += 1;
        any = true;
    }
    if let Some(w) = get(k) {
        if ["مائة", "مئة", "مائتان", "مائتين"].contains(&w.as_str()) {
            value = if w.starts_with("مائت") { 200 } else { value.max(1) * 100 };
            k += 1;
            any = true;
        }
    }
    if let Some(w) = get(k) {
        if ["ألف", "آلاف", "ألفا", "ألفان", "ألفين"].contains(&w.as_str()) {
            value = if w.starts_with("ألفا") && w != "ألفا" || w == "ألفين" { 2000 } else { value.max(1) * 1000 };
            k += 1;
            any = true;
        }
    }
    if any {
        if let Some(d) = get(k).and_then(|w| PLURAL.iter().find(|p| p.0 == w.trim_start_matches("ال")).map(|p| p.1)) {
            return Some((Q::new(value, d), k + 1 - i));
        }
    }
    any.then(|| (Q::new(value, 1), k - i))
}

/// The ratios stated in a text: "<unit> [=|يساوي|هو] <number> <unit>". Returns them and the
/// words they used.
fn given_ratios(words: &[&str]) -> (Vec<(usize, Q, usize)>, Vec<bool>) {
    let mut used = vec![false; words.len()];
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        if let Some((u1, 1)) = unit_word(words[i]) {
            let mut j = i + 1;
            while j < words.len() && ["=", "يساوي", "تساوي", "هو", "هي", "يعادل", "فيه"].contains(&words[j].trim_start_matches('و')) {
                j += 1;
            }
            if let Some((q, len)) = number_at(words, j) {
                if let Some((u2, k)) = words.get(j + len).and_then(|w| unit_word(w)) {
                    if u2 != u1 && UNITS[u1].dim == UNITS[u2].dim {
                        out.push((u1, q.mul(Q::new(k, 1)), u2));
                        for f in used.iter_mut().take(j + len + 1).skip(i) {
                            *f = true;
                        }
                        i = j + len + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    (out, used)
}

/// 1 `from` in `to`, through the given ratios first, then the table: the factor and the chain.
fn path(from: usize, to: usize, given: &[(usize, Q, usize)]) -> Option<(Q, Vec<(usize, Q, usize)>)> {
    // Edges: given ratios both ways; table ratios only if the given ones do not connect.
    for with_table in [false, true] {
        let mut edges: Vec<(usize, Q, usize)> = Vec::new();
        for &(a, q, b) in given {
            edges.push((a, q, b));
            edges.push((b, q.inv(), a));
        }
        if with_table {
            for a in 0..UNITS.len() {
                for b in 0..UNITS.len() {
                    if a != b && UNITS[a].dim == UNITS[b].dim && !given.iter().any(|g| (g.0 == a || g.2 == a) && (g.0 == b || g.2 == b)) {
                        let (n1, d1) = UNITS[a].ratio;
                        let (n2, d2) = UNITS[b].ratio;
                        edges.push((a, Q::new((n1 * d2) as i128, (d1 * n2) as i128), b));
                    }
                }
            }
        }
        // Breadth first: the shortest chain.
        let mut prev: Vec<Option<(usize, Q)>> = vec![None; UNITS.len()];
        let mut seen = vec![false; UNITS.len()];
        seen[from] = true;
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(u) = queue.pop_front() {
            for &(a, q, b) in edges.iter().filter(|e| e.0 == u) {
                if !seen[b] {
                    seen[b] = true;
                    prev[b] = Some((a, q));
                    queue.push_back(b);
                }
            }
        }
        if seen[to] {
            let mut chain = Vec::new();
            let mut u = to;
            while u != from {
                let (a, q) = prev[u]?;
                chain.push((a, q, u));
                u = a;
            }
            chain.reverse();
            let f = chain.iter().fold(Q(1, 1), |acc, c| acc.mul(c.1));
            return Some((f, chain));
        }
    }
    None
}

/// Converts amounts ("2 ميل + 2/3 فرسخ") into `to` with the given ratios.
fn convert_given(amounts: &[(Q, usize)], to: usize, given: &[(usize, Q, usize)], lang: Lang) -> Result<Worked, MathError> {
    let nm = |i: usize| name(Any::Islamic(i), lang);
    let shown = amounts.iter().map(|(q, u)| format!("{} {}", q.show(), nm(*u))).collect::<Vec<_>>().join(" + ");
    let question = format!("{} {shown} {} {}", tr(lang, "q"), tr(lang, "to"), nm(to));
    let mut steps = Vec::new();
    if !given.is_empty() {
        let g = given.iter().map(|(a, q, b)| format!("1 {} = {} {}", nm(*a), q.show(), nm(*b))).collect::<Vec<_>>().join(" ; ");
        steps.push(format!("{} : {g}", tr(lang, "given")));
    }
    let mut total = Q(0, 1);
    for &(q, u) in amounts {
        let (f, chain) = path(u, to, given).ok_or(MathError::Unsupported)?;
        let factors = chain.iter().map(|c| c.1.show()).collect::<Vec<_>>().join(" × ");
        let v = q.mul(f);
        steps.push(if chain.len() > 1 || q != Q(1, 1) {
            format!("{} {} = {} × {factors} {} = {} {}", q.show(), nm(u), q.show(), nm(to), v.show(), nm(to))
        } else {
            format!("1 {} = {} {}", nm(u), v.show(), nm(to))
        });
        total = total.add(v);
    }
    if amounts.len() > 1 {
        steps.push(format!("{} = {} {}", tr(lang, "total"), total.show(), nm(to)));
    }
    let answer = format!("{shown} = {} {}", total.show(), nm(to));
    let iso = |s: String| if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s };
    Ok(Worked { question: iso(question), steps: steps.into_iter().map(iso).collect(), answer: iso(answer), verified: true })
}

/// A conversion with ratios given in the text: "الفرسخ ثلاثة أميال والميل أربعة آلاف ذراع
/// والذراع 24 إصبعا. كم إصبعا في الفرسخ؟". None when the text gives no ratio.
fn answer_given(text: &str, lang: Lang) -> Option<(Worked, String)> {
    let t = text.replace(['؟', '?', '،', ',', ':', '.', '"', '«', '»', '(', ')'], " ");
    let words: Vec<&str> = t.split_whitespace().collect();
    let (given, used) = given_ratios(&words);
    if given.is_empty() {
        return None;
    }
    // The rest: amounts ("ميلان وثلثا فرسخ", "38400 إصبع") and the unit asked ("كم إصبعا").
    let mut amounts: Vec<(Q, usize)> = Vec::new();
    let mut target = None;
    let mut i = 0;
    while i < words.len() {
        if used[i] {
            i += 1;
            continue;
        }
        if let Some((q, len)) = number_at(&words, i) {
            if let Some((u, k)) = words.get(i + len).and_then(|w| unit_word(w)) {
                amounts.push((q.mul(Q::new(k, 1)), u));
                i += len + 1;
                continue;
            }
        }
        if let Some((u, k)) = unit_word(words[i]) {
            let asked = i > 0 && ["كم", "بال", "إلى", "الى"].iter().any(|w| words[i - 1].ends_with(w));
            if k == 2 {
                amounts.push((Q::new(2, 1), u));
            } else if asked {
                target = Some(u);
            } else if target.is_none() && amounts.is_empty() && words[i..].iter().any(|w| ["في", "يساوي", "تساوي"].contains(w)) {
                // "كم إصبعا في الفرسخ": the first unit is the one asked.
                target = Some(u);
            } else {
                amounts.push((Q(1, 1), u));
            }
        }
        i += 1;
    }
    let to = target?;
    if amounts.is_empty() {
        return None;
    }
    let w = convert_given(&amounts, to, &given, lang).ok()?;
    let cmd = format!(
        "measure {} {} ; {}",
        amounts.iter().map(|(q, u)| format!("{} {}", q.show(), UNITS[*u].names[0])).collect::<Vec<_>>().join(" + "),
        UNITS[to].names[0],
        given.iter().map(|(a, q, b)| format!("{} = {} {}", UNITS[*a].names[0], q.show(), UNITS[*b].names[0])).collect::<Vec<_>>().join(" ; ")
    );
    Some((w, cmd))
}

/// One Islamic unit in the metric unit `m`.
fn to_metric(a: usize, m: usize) -> f64 {
    // The tables give kg (capacity), g (weight) or m (length).
    let si = if UNITS[a].dim == Dim::Weight { UNITS[a].metric * 0.001 } else { UNITS[a].metric };
    si / METRIC[m].2
}

/// "كم كيلوغراما في 3 أوسق؟", "حول 7 مثاقيل إلى دراهم", "convertir 2 sâ' en kg".
pub fn answer(text: &str, lang: Lang) -> Option<(Worked, String)> {
    // Ratios given in the text: answer with them or not at all (never with the table's).
    {
        let t = text.replace(['؟', '?', '،', ',', ':', '.', '"', '«', '»', '(', ')'], " ");
        let words: Vec<&str> = t.split_whitespace().collect();
        if !given_ratios(&words).0.is_empty() {
            return answer_given(text, lang);
        }
    }
    let t = text.replace(['؟', '?', '،', ',', ':'], " ");
    let words: Vec<&str> = t.split_whitespace().collect();
    let mut units: Vec<(usize, Any)> = Vec::new();
    // Words with another meaning in a math or physics question (ميل: slope, فرق: difference,
    // مرحلة: stage…) are units only right after a number.
    const AMBIGUOUS: [&str; 8] = ["مد", "قسط", "فرق", "نش", "باع", "ميل", "بريد", "مرحلة"];
    let asked = ["كم", "حول", "حوّل", "يساوي", "يعادل", "بالكيلوغرام", "بالغرام", "بالمتر", "convertir", "combien", "convert", "how many"].iter().any(|k| t.contains(k));
    for (k, w) in words.iter().enumerate() {
        if let Some(u) = find(w) {
            let after_number = k > 0 && words[k - 1].replace(',', ".").parse::<f64>().is_ok();
            if let Any::Islamic(i) = u {
                if AMBIGUOUS.contains(&UNITS[i].names[0]) && !after_number {
                    continue;
                }
            }
            // A lone "t", "g" or "m" is too ambiguous unless it follows a number or "en/إلى".
            if matches!(u, Any::Metric(_)) && w.chars().count() == 1 && !(k > 0 && matches!(words[k - 1], "en" | "to" | "إلى" | "الى" | "in")) {
                continue;
            }
            units.push((k, u));
        }
    }
    let first_islamic = units.iter().position(|(_, u)| matches!(u, Any::Islamic(_)))?;
    let number_first = units.iter().any(|(k, u)| matches!(u, Any::Islamic(_)) && *k > 0 && words[k - 1].replace(',', ".").parse::<f64>().is_ok());
    if !asked && !number_first {
        return None;
    }
    // The number: the one just before a unit, else 1.
    let number_before = |k: usize| k.checked_sub(1).and_then(|j| words[j].replace(',', ".").parse::<f64>().ok());
    let (from_k, from, to) = {
        let with_n: Vec<&(usize, Any)> = units.iter().filter(|(k, _)| number_before(*k).is_some()).collect();
        match (with_n.first(), units.len()) {
            (Some(&&(k, u)), _) => {
                let other = units.iter().find(|(j, _)| *j != k).map(|x| x.1);
                (k, u, other)
            }
            (None, _) => {
                let (k, u) = units[first_islamic];
                (k, u, units.iter().find(|(j, _)| *j != k).map(|x| x.1))
            }
        }
    };
    let n = number_before(from_k).unwrap_or(1.0);
    let to = to.or_else(|| match from {
        Any::Islamic(i) => Some(Any::Metric(match UNITS[i].dim {
            Dim::Capacity => 0,
            Dim::Weight => 2,
            Dim::Length => if UNITS[i].metric > 1000.0 { 5 } else { 4 },
        })),
        _ => None,
    })?;
    // "كم درهما في 7 مثاقيل": the unit asked comes first, the given one after the number.
    let w = convert(n, from, to, lang).ok()?;
    let unit_cmd = |a: Any| match a {
        Any::Islamic(i) => UNITS[i].names[0].to_string(),
        Any::Metric(i) => METRIC[i].3.to_string(),
    };
    Some((w, format!("measure {} {} {}", num(n, Lang::En), unit_cmd(from), unit_cmd(to))))
}

/// A conversion question: the right value, the inverse ratio, a neighbouring unit's.
pub fn quiz(seed: u64, lang: Lang) -> Result<crate::quiz::Quiz, MathError> {
    let mut r = crate::exercises::Rng::new(seed);
    const PAIRS: [(&str, &str); 10] = [("وسق", "صاع"), ("صاع", "مد"), ("مثقال", "درهم"), ("درهم", "دانق"), ("رطل", "أوقية"), ("فرسخ", "ميل"), ("بريد", "فرسخ"), ("وسق", "kg"), ("صاع", "kg"), ("ميل", "m")];
    let (a, b) = PAIRS[r.range(0, PAIRS.len() as i64 - 1) as usize];
    let ua = UNITS.iter().position(|u| u.names[0] == a).ok_or(MathError::Unsupported)?;
    // Multiples of 7 so mithqal ↔ dirham stays whole.
    let n = [2, 3, 5, 7, 10, 14, 21][r.range(0, 6) as usize] as f64;
    let w = measure(&format!("{} {a} {b}", n), lang)?;
    let to = find(b).ok_or(MathError::Unsupported)?;
    let right = w.answer.replace(['\u{2066}', '\u{2069}'], "");
    let value = |v: f64| format!("{} {} {} {} {}", num(n, lang), name(Any::Islamic(ua), lang), if right.contains('≈') { "≈" } else { "=" }, num(v, lang), name(to, lang));
    let v: f64 = right.split(['=', '≈']).nth(1).and_then(|s| s.split_whitespace().next()).and_then(|s| s.replace(',', ".").parse().ok()).ok_or(MathError::Unsupported)?;
    let mut choices = vec![right.clone()];
    // Classic slips: another ratio of the table (×3, ×2, ÷2), one item more, a power of ten.
    for c in [v * 3.0, v / n * (n + 1.0), v * 2.0, v / 2.0, v * 10.0] {
        let c = value(c);
        if !choices.contains(&c) && choices.len() < 4 {
            choices.push(c);
        }
    }
    let k = r.range(0, choices.len() as i64 - 1) as usize;
    choices.swap(0, k);
    let iso = |s: String| if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s };
    let choices = choices.into_iter().map(iso).collect();
    Ok(crate::quiz::Quiz { worked: w, choices, right: k })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> String {
        s.replace(['\u{2066}', '\u{2069}'], "")
    }

    #[test]
    fn conversions() {
        assert_eq!(plain(&measure("3 وسق صاع", Lang::Ar).unwrap().answer), "3 وسق = 180 صاع");
        assert_eq!(plain(&measure("7 مثقال درهم", Lang::Ar).unwrap().answer), "7 مثقال = 10 درهم");
        assert_eq!(plain(&measure("2 درهم دانق", Lang::Ar).unwrap().answer), "2 درهم = 12 دانق");
        assert_eq!(plain(&measure("3 وسق kg", Lang::Ar).unwrap().answer), "3 وسق ≈ 450 kg");
        assert_eq!(plain(&measure("1 أوقية g", Lang::Ar).unwrap().answer), "1 أوقية ≈ 119 g");
        assert_eq!(plain(&measure("2 رطل kg", Lang::Fr).unwrap().answer), "2 ratl ≈ 0,8568 kg");
        assert_eq!(plain(&measure("48 ميل km", Lang::Ar).unwrap().answer), "48 ميل ≈ 77,232 km");
        assert_eq!(plain(&measure("450 kg وسق", Lang::Ar).unwrap().answer), "450 kg ≈ 3 وسق");
        assert!(measure("3 وسق m", Lang::Ar).is_err());
    }

    #[test]
    fn words_of_the_student() {
        let (w, cmd) = answer("كم درهما في 7 مثاقيل؟", Lang::Ar).unwrap();
        assert_eq!(cmd, "measure 7 مثقال درهم");
        assert_eq!(plain(&w.answer), "7 مثقال = 10 درهم");
        let (_, cmd) = answer("حول 5 أوسق إلى الكيلوغرام", Lang::Ar).unwrap();
        assert_eq!(cmd, "measure 5 وسق kg");
        let (_, cmd) = answer("كم يساوي الصاع بالكيلوغرام", Lang::Ar).unwrap();
        assert_eq!(cmd, "measure 1 صاع kg");
        assert!(answer("احسب 3 + 4", Lang::Ar).is_none());
        assert!(answer("احسب ميل المستقيم المار بالنقطتين", Lang::Ar).is_none());
        assert!(answer("ما الفرق بين الدرهم والدينار", Lang::Ar).is_none());
    }

    #[test]
    fn ratios_given_in_the_question() {
        // Bac LO 2023, exercise 2: Yaqut's ratios, not the table's (1 mil = 3500 dhira').
        const Y: &str = "يقول ياقوت: والفرسخ ثلاثة أميال، والميل أربعة آلاف ذراع. فالفرسخ اثنا عشر ألف ذراع، والذراع أربع وعشرون إصبعا، والإصبع ست حبات شعير مصفوفة بطون بعضها إلى بعض.";
        let ask = |q: &str| plain(&answer(&format!("{Y} {q}"), Lang::Ar).unwrap().0.answer);
        assert!(ask("كم إصبعا في الفرسخ؟").ends_with("= 288000 إصبع"), "{}", ask("كم إصبعا في الفرسخ؟"));
        assert!(ask("3 فراسخ تساوي كم ذراعا؟").ends_with("= 36000 ذراع"));
        assert!(ask("ميلان وثلثا فرسخ تساوي كم ذراعا؟").ends_with("= 16000 ذراع"), "{}", ask("ميلان وثلثا فرسخ تساوي كم ذراعا؟"));
        assert!(ask("مسافة 38400 إصبع تساوي كم ميلا؟").ends_with("= 2/5 ميل"));
        assert!(ask("خمسة أسداس ذراع تساوي كم إصبعا؟").ends_with("= 20 إصبع"), "{}", ask("خمسة أسداس ذراع تساوي كم إصبعا؟"));
        assert!(ask("2022 حبة تساوي كم إصبعا؟").ends_with("= 337 إصبع"));
        // The command form, and the table when nothing is given.
        assert!(plain(&measure("2 ميل + 2/3 فرسخ ذراع ; فرسخ = 3 ميل ; ميل = 4000 ذراع", Lang::Ar).unwrap().answer).ends_with("= 16000 ذراع"));
        assert_eq!(plain(&measure("1 ذراع إصبع", Lang::Ar).unwrap().answer), "1 ذراع = 24 إصبع");
    }

    #[test]
    fn quizzes() {
        for seed in 0..60 {
            for lang in [Lang::Ar, Lang::Fr, Lang::En] {
                let q = quiz(seed, lang).unwrap();
                assert!(q.choices.len() >= 3, "{seed}: {:?}", q.choices);
                assert_eq!(plain(&q.choices[q.right]), plain(&q.worked.answer), "{seed}");
            }
        }
    }
}
