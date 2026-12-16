//! Physics and chemistry: numerical applications of the 7AS relations.
//!
//! The relations live in `phys/formulas.txt`, each written once per unknown, so the engine
//! never rearranges a formula itself: it picks the relation that links the unknown to the
//! data, converts the units, does the numerical application and checks the result by
//! putting it back into the other forms of the same relation. It can chain relations (T0
//! from L and C, then f from T0).

use std::sync::OnceLock;

use crate::steps::{isolate_math, Lang};
use crate::{MathError, Worked};

// ---- relations ------------------------------------------------------------------------------

pub struct Var {
    pub sym: String,
    pub unit: String,
    /// Names in French, Arabic and English.
    pub names: [String; 3],
    /// This symbol in terms of the others.
    pub expr: String,
}

pub struct Rel {
    pub id: String,
    pub chapter: String,
    /// The relation as written in class.
    pub shown: String,
    pub names: [String; 3],
    /// Worked example: "m = 200 g ; k = 20 N/m ? T0".
    pub ex: String,
    pub vars: Vec<Var>,
}

impl Rel {
    fn var(&self, sym: &str) -> Option<&Var> {
        self.vars.iter().find(|v| v.sym == sym)
    }
}

pub fn relations() -> &'static [Rel] {
    static RELS: OnceLock<Vec<Rel>> = OnceLock::new();
    RELS.get_or_init(|| {
        let mut out: Vec<Rel> = Vec::new();
        for line in include_str!("../phys/formulas.txt").lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some(h) = t.strip_prefix("@ ") {
                let p: Vec<&str> = h.split('|').map(str::trim).collect();
                out.push(Rel { id: p[0].into(), chapter: p[1].into(), shown: p[2].into(), names: Default::default(), ex: String::new(), vars: vec![] });
            } else if let Some(r) = out.last_mut() {
                if let Some(e) = t.strip_prefix("ex: ") {
                    r.ex = e.trim().into();
                } else if let Some((k, v)) = t.split_once(": ").filter(|(k, _)| matches!(*k, "fr" | "ar" | "en")) {
                    r.names[match k { "fr" => 0, "ar" => 1, _ => 2 }] = v.trim().into();
                } else {
                    let p: Vec<&str> = t.split('|').map(str::trim).collect();
                    r.vars.push(Var { sym: p[0].into(), unit: p[1].into(), names: [p[2].into(), p[3].into(), p[4].into()], expr: p[5].into() });
                }
            }
        }
        out
    })
}

// ---- numeric expressions --------------------------------------------------------------------

const FUNCS: [&str; 8] = ["sqrt", "ln", "log", "sin", "cos", "tan", "acos", "exp"];

struct P<'a> {
    s: &'a [u8],
    i: usize,
    env: &'a dyn Fn(&str) -> Option<f64>,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i] == b' ' {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.prod()?;
        while let Some(c @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let r = self.prod()?;
            v = if c == b'+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn prod(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        while let Some(c @ (b'*' | b'/')) = self.peek() {
            self.i += 1;
            let r = self.unary()?;
            v = if c == b'*' { v * r } else { v / r };
        }
        Some(v)
    }
    fn unary(&mut self) -> Option<f64> {
        if self.peek() == Some(b'-') {
            self.i += 1;
            return Some(-self.unary()?);
        }
        let b = self.atom()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            return Some(b.powf(self.unary()?));
        }
        Some(b)
    }
    fn atom(&mut self) -> Option<f64> {
        let c = self.peek()?;
        if c == b'(' {
            self.i += 1;
            let v = self.sum()?;
            (self.peek() == Some(b')')).then(|| self.i += 1)?;
            return Some(v);
        }
        let st = self.i;
        if c.is_ascii_digit() || c == b'.' {
            while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
                self.i += 1;
            }
            return std::str::from_utf8(&self.s[st..self.i]).ok()?.parse().ok();
        }
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') {
            self.i += 1;
        }
        let id = std::str::from_utf8(&self.s[st..self.i]).ok()?;
        if id.is_empty() {
            return None;
        }
        if FUNCS.contains(&id) {
            let a = self.atom()?;
            return Some(match id {
                "sqrt" => a.sqrt(),
                "ln" => a.ln(),
                "log" => a.log10(),
                "sin" => a.sin(),
                "cos" => a.cos(),
                "tan" => a.tan(),
                "acos" => a.acos(),
                _ => a.exp(),
            });
        }
        if id == "pi" {
            return Some(std::f64::consts::PI);
        }
        if id == "e" && self.peek() == Some(b'^') {
            return Some(std::f64::consts::E);
        }
        (self.env)(id)
    }
}

pub fn eval(expr: &str, env: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
    let mut p = P { s: expr.as_bytes(), i: 0, env };
    let v = p.sum()?;
    (p.peek().is_none() && v.is_finite()).then_some(v)
}

/// The symbols an expression uses.
fn deps(expr: &str) -> Vec<String> {
    let b = expr.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphabetic() {
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let id = &expr[st..i];
            let euler = id == "e" && expr[i..].trim_start().starts_with('^');
            if !FUNCS.contains(&id) && id != "pi" && !euler && !out.iter().any(|o| o == id) {
                out.push(id.to_string());
            }
        } else if b[i].is_ascii_digit() {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.') {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

// ---- units ----------------------------------------------------------------------------------

/// (unit as written, SI base, factor to the base).
const UNITS: &[(&str, &str, f64)] = &[
    ("kg", "kg", 1.0), ("g", "kg", 1e-3), ("mg", "kg", 1e-6), ("t", "kg", 1e3), ("u", "kg", 1.66054e-27),
    ("كغ", "kg", 1.0), ("كلغ", "kg", 1.0), ("غ", "kg", 1e-3),
    ("m", "m", 1.0), ("cm", "m", 1e-2), ("mm", "m", 1e-3), ("km", "m", 1e3), ("µm", "m", 1e-6), ("um", "m", 1e-6),
    ("nm", "m", 1e-9), ("pm", "m", 1e-12), ("dm", "m", 0.1), ("م", "m", 1.0), ("سم", "m", 1e-2),
    ("s", "s", 1.0), ("ms", "s", 1e-3), ("µs", "s", 1e-6), ("us", "s", 1e-6), ("ns", "s", 1e-9), ("min", "s", 60.0),
    ("h", "s", 3600.0), ("j", "s", 86400.0), ("jours", "s", 86400.0), ("days", "s", 86400.0), ("ans", "s", 3.15576e7),
    ("an", "s", 3.15576e7), ("années", "s", 3.15576e7), ("years", "s", 3.15576e7), ("ث", "s", 1.0), ("سنة", "s", 3.15576e7),
    ("m/s", "m/s", 1.0), ("m.s-1", "m/s", 1.0), ("km/h", "m/s", 1.0 / 3.6), ("km.h-1", "m/s", 1.0 / 3.6), ("cm/s", "m/s", 1e-2),
    ("km/s", "m/s", 1e3), ("م/ث", "m/s", 1.0),
    ("m/s^2", "m/s^2", 1.0), ("m/s2", "m/s^2", 1.0), ("m.s-2", "m/s^2", 1.0), ("N/kg", "m/s^2", 1.0), ("N.kg-1", "m/s^2", 1.0),
    ("N", "N", 1.0), ("mN", "N", 1e-3), ("kN", "N", 1e3),
    ("J", "J", 1.0), ("kJ", "J", 1e3), ("mJ", "J", 1e-3), ("MJ", "J", 1e6),
    ("eV", "J", 1.602176634e-19), ("keV", "J", 1.602176634e-16), ("MeV", "J", 1.602176634e-13),
    ("W", "W", 1.0), ("kW", "W", 1e3), ("mW", "W", 1e-3),
    ("N/m", "N/m", 1.0), ("N.m-1", "N/m", 1.0),
    ("rad/s", "rad/s", 1.0), ("rad.s-1", "rad/s", 1.0),
    ("Hz", "Hz", 1.0), ("kHz", "Hz", 1e3), ("MHz", "Hz", 1e6),
    ("V", "V", 1.0), ("mV", "V", 1e-3), ("kV", "V", 1e3),
    ("A", "A", 1.0), ("mA", "A", 1e-3), ("µA", "A", 1e-6), ("uA", "A", 1e-6),
    ("ohm", "ohm", 1.0), ("Ω", "ohm", 1.0), ("kΩ", "ohm", 1e3), ("kohm", "ohm", 1e3), ("MΩ", "ohm", 1e6),
    ("F", "F", 1.0), ("mF", "F", 1e-3), ("µF", "F", 1e-6), ("uF", "F", 1e-6), ("nF", "F", 1e-9), ("pF", "F", 1e-12),
    ("H", "H", 1.0), ("mH", "H", 1e-3),
    ("T", "T", 1.0), ("mT", "T", 1e-3), ("µT", "T", 1e-6),
    ("Wb", "Wb", 1.0), ("C", "C", 1.0), ("Bq", "Bq", 1.0),
    ("m^2", "m^2", 1.0), ("m2", "m^2", 1.0), ("cm^2", "m^2", 1e-4), ("cm2", "m^2", 1e-4),
    ("mol", "mol", 1.0), ("mmol", "mol", 1e-3),
    ("L", "L", 1.0), ("l", "L", 1.0), ("mL", "L", 1e-3), ("ml", "L", 1e-3), ("cL", "L", 1e-2), ("dL", "L", 0.1), ("cm^3", "L", 1e-3), ("cm3", "L", 1e-3),
    ("mol/L", "mol/L", 1.0), ("mol.L-1", "mol/L", 1.0), ("mmol/L", "mol/L", 1e-3), ("mol.l-1", "mol/L", 1.0),
    ("g/mol", "g/mol", 1.0), ("g.mol-1", "g/mol", 1.0),
    ("1/s", "1/s", 1.0), ("s-1", "1/s", 1.0), ("s^-1", "1/s", 1.0), ("an-1", "1/s", 1.0 / 3.15576e7), ("j-1", "1/s", 1.0 / 86400.0),
    ("°", "rad", std::f64::consts::PI / 180.0), ("deg", "rad", std::f64::consts::PI / 180.0), ("rad", "rad", 1.0),
    ("%", "1", 0.01), ("1", "1", 1.0),
];

fn unit(u: &str) -> Option<(&'static str, f64)> {
    UNITS.iter().find(|(k, _, _)| *k == u).map(|&(_, b, f)| (b, f))
}

/// The SI base of a unit written in formulas.txt.
fn base(u: &str) -> &'static str {
    match u {
        "1" => "1",
        "g" => "kg",
        "eV" => "J",
        _ => unit(u).map_or("?", |(b, _)| b),
    }
}

/// Constants, used when the exercise does not give them: (symbol, value, unit, base).
const CONSTS: &[(&str, f64, &str, &str)] = &[
    ("g", 9.8, "m/s²", "m/s^2"),
    ("G", 6.67e-11, "N·m²/kg²", "G"),
    ("c", 3.0e8, "m/s", "m/s"),
    ("h", 6.63e-34, "J·s", "J.s"),
];

// ---- reading an exercise --------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Datum {
    /// Possible symbols, best first.
    syms: Vec<String>,
    si: f64,
    base: &'static str,
    /// As written by the student.
    shown: String,
    unit: String,
    /// Written as "SYM = value".
    explicit: bool,
}

fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            '’' => '\'',
            '-' => ' ',
            _ => c.to_lowercase().next().unwrap_or(c),
        })
        .collect()
}

/// Greek letters and indices as students type them → symbols of formulas.txt.
fn normalize(s: &str) -> String {
    let mut t = s.to_string();
    for (a, b) in [
        ("λ", "lambda"), ("τ", "tau"), ("ω₀", "w0"), ("ω0", "w0"), ("ω", "w0"), ("Φ", "Phi"), ("φ", "Phi"), ("ν₀", "nu0"), ("ν0", "nu0"),
        ("ν", "nu"), ("α", "alpha"), ("θ", "alpha"), ("Δm", "dm"), ("₀", "0"), ("t1/2", "thalf"), ("t½", "thalf"), ("[H3O+]", "H3O"),
        ("[H₃O⁺]", "H3O"), ("[A-]", "Ab"), ("[A⁻]", "Ab"), ("[AH]", "AH"), ("×10^", "e"), ("×10", "e"), ("x10^", "e"), ("·10^", "e"), ("*10^", "e"), ("⁻", "-"), ("¹", "1"), ("²", "2"), ("³", "3"),
        ("⁴", "4"), ("⁵", "5"), ("⁶", "6"), ("⁷", "7"), ("⁸", "8"), ("⁹", "9"), ("⁰", "0"), ("·", "."), ("−", "-"), ("’", "'"),
    ] {
        t = t.replace(a, b);
    }
    t
}

/// A number at the start of `s` ("2,5", "1,6.10-19", "3e8", "6.63e-34", "10^-3") and its length.
fn number(s: &str) -> Option<(f64, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut m = String::new();
    while i < b.len() && (b[i].is_ascii_digit() || ((b[i] == b',' || b[i] == b'.') && i + 1 < b.len() && b[i + 1].is_ascii_digit() && !s[i + 1..].starts_with("10") )) {
        m.push(if b[i] == b',' { '.' } else { b[i] as char });
        i += 1;
    }
    // "2,5" where the decimal part starts with 10 ("1,105"): accept plain digits after a comma.
    if i < b.len() && b[i] == b',' && s[i + 1..].starts_with("10") && !s[i + 3..].starts_with(['-', '^']) {
        m.push('.');
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            m.push(b[i] as char);
            i += 1;
        }
    }
    if m.is_empty() || m == "." {
        return None;
    }
    let mut v: f64 = m.parse().ok()?;
    // Power of ten: ".10-19", "e-19", "x10^8", "10^-3" alone.
    let rest = &s[i..];
    let exp_start = if rest.starts_with(['e', 'E']) && rest[1..].starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '+') {
        Some(1)
    } else if (rest.starts_with(".10") || rest.starts_with("x10") || rest.starts_with("*10")) && rest[3..].starts_with(['-', '^', '+']) {
        Some(3)
    } else if m == "10" && rest.starts_with('^') {
        v = 1.0;
        Some(0)
    } else {
        None
    };
    if let Some(k) = exp_start {
        let r = &rest[k..];
        let r2 = r.strip_prefix('^').unwrap_or(r);
        let r3 = r2.strip_prefix('(').unwrap_or(r2);
        let sign_len = usize::from(r3.starts_with(['-', '+']));
        let digits = r3[sign_len..].bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            let e: i32 = r3[..sign_len + digits].parse().ok()?;
            let mut used = (rest.len() - r3.len()) + sign_len + digits;
            if r3.len() != r2.len() && rest[used..].starts_with(')') {
                used += 1;
            }
            v *= 10f64.powi(e);
            i += used;
        }
    }
    Some((v, i))
}

/// The unit right after a number, if it is one we know: the longest known prefix.
fn unit_after(s: &str) -> Option<(String, usize)> {
    let t = s.trim_start();
    let skip = s.len() - t.len();
    let tok: String = t.chars().take_while(|c| !c.is_whitespace() && !",;)(:?!".contains(*c)).collect();
    let mut best: Option<(String, usize)> = None;
    for (k, _, _) in UNITS {
        if tok.starts_with(k) && best.as_ref().is_none_or(|(b, _)| k.len() > b.len()) {
            // A unit ends where the token ends or at a final period ("20 N/m.").
            let after = &tok[k.len()..];
            if after.is_empty() || after == "." || after == "'" {
                best = Some((k.to_string(), skip + k.len()));
            }
        }
    }
    best
}

/// Every (fr, ar, en) name of a symbol: (folded name, symbol, base).
fn names() -> &'static [(String, String, &'static str)] {
    static N: OnceLock<Vec<(String, String, &'static str)>> = OnceLock::new();
    N.get_or_init(|| {
        let mut v: Vec<(String, String, &'static str)> = Vec::new();
        for r in relations() {
            for var in &r.vars {
                for n in &var.names {
                    let f = fold(n);
                    // "f.é.m." is also written "fem".
                    let bare = f.split(' ').next().unwrap_or("").replace('.', "");
                    let alt = if f.contains('.') && bare.chars().count() > 1 { Some(bare) } else { None };
                    // Arabic with a possessive: "طول الموجة" is also "طول موجته", "الكتلة" "كتلته".
                    // Without the article too: "احسب طاقة فوتون".
                    let plain = f.contains("ال").then(|| f.split(' ').map(|w| w.strip_prefix("ال").unwrap_or(w)).collect::<Vec<_>>().join(" "));
                    let poss = plain.as_ref().filter(|j| j.ends_with('ه')).map(|j| format!("{}ت", &j[..j.len() - 'ه'.len_utf8()]));
                    for f in [Some(f), alt, plain, poss].into_iter().flatten() {
                        if f.len() > 1 && !v.iter().any(|(a, s, _)| *a == f && *s == var.sym) {
                            v.push((f, var.sym.clone(), base(&var.unit)));
                        }
                    }
                }
            }
        }
        // Shorter everyday names: "de longueur 2,5 m", "find its speed", "طاقة الحركة".
        for (n, sym, b) in [("longueur", "l", "m"), ("length", "l", "m"), ("speed", "v", "m/s"), ("طاقة الحركة", "Ec", "J"), ("التردد", "f", "Hz"), ("تردد", "f", "Hz"), ("fraction", "frac", "1"), ("النسبة", "frac", "1"),
            // "une période de 2 s" for a pendulum, "نواس طوله 1 m", "موجة طولها 2 m".
            ("période", "T0", "s"), ("period", "T0", "s"), ("دور", "T0", "s"), ("طوله", "l", "m"), ("طولها", "lambda", "m"), ("سرعتها", "v", "m/s"),
            // "durée de la chute", "temps de chute", "how long does it take to fall".
            ("durée de la chute", "t", "s"), ("temps de chute", "t", "s"), ("durée de chute", "t", "s"), ("fall time", "t", "s"), ("time of fall", "t", "s"), ("زمن السقوط", "t", "s")] {
            let f = fold(n);
            if !v.iter().any(|(a, s, _)| *a == f && s == sym) {
                v.push((f, sym.to_string(), b));
            }
        }
        // Longest names first, so "période propre" wins over "période".
        v.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()));
        v
    })
}

fn all_syms() -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<(&str, &str)> = Vec::new();
    for r in relations() {
        for var in &r.vars {
            v.push((&var.sym, base(&var.unit)));
        }
    }
    v
}

/// Symbols with this name in the text before `end` (nearest name wins).
fn named_before(text: &str, end: usize, b: &str) -> Vec<String> {
    // After the separator, whatever its width in bytes ('،' is two).
    let start = text[..end].char_indices().rev().find(|(_, c)| matches!(c, '.' | ';' | '\n' | '،')).map_or(0, |(k, c)| k + c.len_utf8());
    let win = fold(&text[start..end]);
    let mut best: Option<(usize, usize)> = None; // (position, name length)
    let mut out = Vec::new();
    for (n, s, nb) in names() {
        if *nb != b && b != "?" {
            continue;
        }
        if let Some(p) = win.rfind(n.as_str()) {
            let key = (p + n.len(), n.len());
            if best.is_none_or(|bk| key > bk) {
                best = Some(key);
                out.clear();
            }
            if best == Some(key) && !out.contains(s) {
                out.push(s.clone());
            }
        }
    }
    out
}

/// The symbol a bare value of this unit usually is, when several share the unit.
fn usual(base: &str) -> Option<&'static str> {
    Some(match base {
        "kg" => "m",
        "m/s" => "v",
        "V" => "U",
        "rad" => "alpha",
        "F" => "C",
        "H" => "L",
        "T" => "B",
        "L" => "V",
        "mol" => "n",
        "s" => "t",
        "N" => "F",
        "A" => "I",
        "ohm" => "R",
        _ => return None,
    })
}

/// The data of an exercise: "m = 200 g", "une raideur de 20 N/m", "λ = 600 nm"…
fn read_data(text: &str, lang: Lang) -> Vec<Datum> {
    let t = normalize(text);
    let syms = all_syms();
    let mut out: Vec<Datum> = Vec::new();
    let b = t.as_bytes();
    let mut i = 0;
    while i < t.len() {
        let ok_start = t.is_char_boundary(i)
            && (b[i].is_ascii_digit() || (b[i] == b'-' && i + 1 < t.len() && b[i + 1].is_ascii_digit()))
            && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.' || b[i - 1] == b','));
        if !ok_start {
            i += 1;
            continue;
        }
        let neg = b[i] == b'-';
        let Some((v, len)) = number(&t[i + usize::from(neg)..]) else {
            i += 1;
            continue;
        };
        let v = if neg { -v } else { v };
        let after = i + usize::from(neg) + len;
        let (u, ulen) = unit_after(&t[after..]).unwrap_or_default();
        let (b0, f) = if u.is_empty() { ("?", 1.0) } else { unit(&u).unwrap_or(("?", 1.0)) };
        // "SYM = value": the symbol written before the sign.
        let before = t[..i].trim_end();
        let mut cands: Vec<String> = Vec::new();
        let mut explicit = false;
        if let Some(lhs) = before.strip_suffix('=').map(str::trim_end) {
            let id: String = lhs.chars().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
            let glued = lhs[..lhs.len() - id.len()].chars().next_back().is_some_and(char::is_alphabetic);
            if !id.is_empty() && !glued {
                explicit = true;
                // λ written for the decay constant, T for T0…: same letter, matching unit.
                let exact = syms.iter().any(|(s, sb)| *s == id && (*sb == b0 || b0 == "?"));
                let fam = |s: &str| s == id || (!exact && (s.trim_end_matches(['0', 'r']) == id || id.trim_end_matches('0') == s));
                for (s, sb) in &syms {
                    if fam(s) && (*sb == b0 || b0 == "?") && !cands.iter().any(|c| c == s) {
                        if *s == id { cands.insert(0, s.to_string()) } else { cands.push(s.to_string()) }
                    }
                }
                if id == "C" && b0 == "mol/L" {
                    cands.extend(["Ca".to_string(), "Cb".to_string()]);
                }
                if cands.is_empty() {
                    cands.push(id);
                }
            }
        }
        if cands.is_empty() {
            cands = named_before(&t, i, b0);
        }
        if cands.is_empty() && b0 != "?" {
            // Only the unit: the symbols with this unit, if there is just one.
            let mut s: Vec<String> = syms.iter().filter(|(_, sb)| *sb == b0).map(|(s, _)| s.to_string()).collect();
            s.dedup();
            s.sort();
            s.dedup();
            if s.len() == 1 {
                cands = s;
            } else if b0 == "mol/L" {
                // A concentration: of the acid or of the base, the context word decides below.
                cands = vec!["Ca".to_string(), "Cb".to_string()];
            } else if let Some(u) = usual(b0).filter(|u| s.iter().any(|x| x == u) || *u == "alpha") {
                // Several symbols share the unit: the usual one ("72 km/h" is a speed v).
                cands = vec![u.to_string()];
            }
        }
        // A spring stretched or compressed by a length: its extension Δl.
        if cands.is_empty() && b0 == "m" {
            let near = fold(before);
            let near = &near[near.len().saturating_sub(40)..];
            if ["allong", "compri", "etire", "stretch", "compress", "استطال", "انضغاط", "ينضغط", "يستطيل", "ضغط"].iter().any(|w| near.contains(&fold(w))) {
                cands = vec!["dl".to_string()];
            }
        }
        // A bare height in a free fall ("chute libre depuis 80 m") is the height of the fall.
        if cands.is_empty() && b0 == "m" && ["chute libre", "free fall", "سقوط", "يسقط"].iter().any(|w| fold(&t).contains(&fold(w))) {
            cands = vec!["h".to_string()];
        }
        // "une solution de HCl de concentration C": C is the acid's concentration.
        if b0 == "mol/L" && cands.iter().any(|c| c == "C") {
            cands.extend(["Ca".to_string(), "Cb".to_string()]);
        }
        // Acid or base: the context word decides between Ca and Cb.
        if cands.len() > 1 {
            let f = fold(&t);
            let acid = ["acide", "acid", "حمض", "hcl", "hno3", "chlorhydrique", "nitrique"].iter().any(|w| f.contains(w));
            let basic = ["base", "soude", "hydroxyde", "اساس", "naoh", "koh", "الصودا"].iter().any(|w| f.contains(w));
            if acid && !basic {
                cands.retain(|c| c != "Cb");
            } else if basic && !acid {
                cands.retain(|c| c != "Ca" && c != "H3O");
            }
        }
        // "carbone 14", "l'iode 131", "uranium 238": a mass number, not a datum.
        let prev_word = fold(before).rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_string();
        if u.is_empty() && ["carbone", "carbon", "iode", "iodine", "uranium", "cobalt", "radium", "polonium", "potassium", "phosphore", "phosphorus", "strontium", "cesium", "radon", "thorium", "plutonium", "sodium", "كربون", "الكربون", "اليود", "يود", "اليورانيوم", "الكوبالت", "الراديوم", "البولونيوم"].contains(&prev_word.as_str()) {
            i = after + ulen.max(1);
            continue;
        }
        let shown = format!("{}{}", fmt(v, lang), if u.is_empty() { String::new() } else if u == "°" { u.clone() } else { format!(" {}", unit_pretty(&u)) });
        if !cands.is_empty() {
            out.push(Datum { syms: cands, si: v * f, base: b0, shown, unit: u, explicit });
        }
        i = after + ulen.max(1);
    }
    // An electron or a proton: its mass and charge are known, not given ("un électron v = …").
    let f = fold(&t);
    let particle = if ["electron", "إلكترون", "الكترون"].iter().any(|w| f.contains(&fold(w))) {
        Some((9.1e-31, "9,1×10⁻³¹ kg"))
    } else if ["proton", "بروتون"].iter().any(|w| f.contains(w)) {
        Some((1.67e-27, "1,67×10⁻²⁷ kg"))
    } else {
        None
    };
    // Around the Earth: its mass is known, not given ("un satellite autour de la Terre").
    if ["terre", "earth", "الارض", "الأرض"].iter().any(|w| f.contains(&fold(w))) && f.contains("satellite") && !out.iter().any(|d| d.base == "kg") {
        out.push(Datum { syms: vec!["M".into()], si: 5.97e24, base: "kg", shown: if lang == Lang::En { "5.97×10²⁴ kg".into() } else { "5,97×10²⁴ kg".into() }, unit: "kg".into(), explicit: true });
    }
    // "Après 3 demi-vies", "after 3 half-lives", "بعد 3 أعمار نصف": a time counted in
    // half-lives, t = 3·t½, with no duration given.
    if !out.iter().any(|d| d.base == "s") {
        let marks = ["demi-vie", "demi vie", "demi-vies", "half-li", "half li", "أعمار نصف", "اعمار نصف", "عمر نصف", "أنصاف أعمار", "انصاف اعمار"];
        let n = marks.iter().find_map(|m| {
            let m = fold(m);
            let p = f.find(&m)?;
            let before: String = f[..p].trim_end().chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
            before.parse::<u32>().ok().filter(|n| (1..=30).contains(n))
        });
        if let Some(n) = n {
            out.retain(|d| !(d.base == "?" || d.base == "1") || d.explicit || d.si != n as f64);
            let th = "t½";
            out.push(Datum { syms: vec!["thalf".into()], si: 1.0, base: "s", shown: th.into(), unit: "s".into(), explicit: true });
            out.push(Datum { syms: vec!["t".into()], si: n as f64, base: "s", shown: format!("{n}·{th}"), unit: "s".into(), explicit: true });
        }
    }
    // Starting from rest: the initial speed is 0 ("un mobile part du repos").
    if ["repos", "from rest", "at rest", "sans vitesse initiale", "without initial", "دون سرعة ابتدائية", "بدون سرعة ابتدائية", "من السكون", "من سكون"].iter().any(|w| f.contains(&fold(w)))
        && !out.iter().any(|d| d.syms.iter().any(|s| s == "v0"))
    {
        out.push(Datum { syms: vec!["v0".into()], si: 0.0, base: "m/s", shown: "0 m/s".into(), unit: "m/s".into(), explicit: true });
    }
    if let Some((m, shown)) = particle {
        let shown_q = if lang == Lang::En { "1.6×10⁻¹⁹ C" } else { "1,6×10⁻¹⁹ C" };
        if !out.iter().any(|d| d.base == "kg") {
            out.push(Datum { syms: vec!["m".into()], si: m, base: "kg", shown: (if lang == Lang::En { shown.replace(',', ".") } else { shown.to_string() }), unit: "kg".into(), explicit: true });
        }
        if !out.iter().any(|d| d.base == "C") {
            out.push(Datum { syms: vec!["q".into()], si: 1.6e-19, base: "C", shown: shown_q.into(), unit: "C".into(), explicit: true });
        }
    }
    // A value given again ("et si m = 500 g ?") replaces the first one. Two volumes read only
    // from their unit ("on dilue 10 mL … 250 mL") are both kept: they are different volumes.
    let mut kept: Vec<Datum> = Vec::new();
    for d in out.into_iter().rev() {
        if !kept.iter().any(|k| k.syms[0] == d.syms[0] && (k.explicit || d.explicit)) {
            kept.insert(0, d);
        }
    }
    kept
}

/// The asked quantity: "calculer la période", "احسب الدور", "find the wavelength", "T0 = ?".
fn read_target(text: &str) -> Vec<(String, &'static str)> {
    let t = normalize(text);
    // "SYM = ?" or "SYM ?".
    for (s, b) in all_syms() {
        for pat in [format!("{s} = ?"), format!("{s}=?"), format!("{s} ?"), format!("? {s}")] {
            let alone = t.match_indices(&pat).any(|(p, _)| {
                !t[..p].ends_with(|c: char| c.is_alphanumeric() || c == '_') && !t[p + pat.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
            });
            if alone {
                return vec![(s.to_string(), b)];
            }
        }
    }
    let f = fold(&t);
    let keys = [
        "calculer", "calcule", "determiner", "determine", "trouver", "trouve", "quelle est", "quel est", "deduire", "en deduire", "exprimer",
        "evaluer", "donner", "احسب", "أحسب", "اوجد", "حدد", "استنتج", "ما هي", "ما هو", "ما قيمه", "calculate", "compute", "find", "determine",
        "what is", "deduce", "give", "quelle ", "quel ", "what fraction", "how much", "ما النسبه", "formule", "relation", "expression", "قانون", "علاقه", "عباره", "formula",
    ];
    // "What fraction", "ما النسبة": the key holds the name of the unknown, so read from its start.
    let from = keys.iter().filter_map(|k| f.find(&fold(k)).map(|p| if ["what fraction", "ما النسبه"].contains(k) { p + fold(k).find(' ').unwrap_or(0) } else { p + fold(k).len() })).min();
    // No question word: the sentence with the question mark names the unknown ("… d'une
    // hauteur de 5 m. Durée de la chute ?"), or else the whole text ("énergie d'un photon de 600 nm").
    let asked = |s: &str| s.rfind(['?', '؟']).map(|q| s[..q].rfind(['.', '!', ')', '؟']).map_or(0, |p| p + 1));
    let from = from.or_else(|| asked(&f)).unwrap_or(0);
    // A symbol written in the question ("le rayon R", "Calculer Ca") decides.
    {
        let lower: String = t.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
        let start = keys.iter().filter_map(|k| lower.find(&k.to_lowercase())).min().or_else(|| asked(&lower)).unwrap_or(0);
        let start = (0..=start).rev().find(|k| t.is_char_boundary(*k)).unwrap_or(0);
        let clause = &t[start..];
        let clause = &clause[..clause.find(['.', '?', '!', '؟']).unwrap_or(clause.len())];
        let syms = all_syms();
        let mut toks: Vec<(usize, &str)> = Vec::new();
        let mut st: Option<usize> = None;
        for (k, c) in clause.char_indices().chain([(clause.len(), ' ')]) {
            // Whole words, accents included: "résistor" must not give the symbol "r".
            let w = c.is_alphanumeric() || c == '_' || c == '\'';
            match (w, st) {
                (true, None) => st = Some(k),
                (false, Some(a)) => {
                    toks.push((a, &clause[a..k]));
                    st = None;
                }
                _ => {}
            }
        }
        for (at, tok) in toks {
            // A given value ("λ = 600 nm") is not the question.
            let after = clause.get(at + tok.len()..).unwrap_or("").trim_start();
            if after.starts_with('=') && !after[1..].trim_start().starts_with('?') {
                continue;
            }
            // A unit after a number ("9 g") is not a symbol.
            if clause[..at].trim_end().ends_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            if tok.is_empty() || tok.ends_with('\'') || matches!(tok, "a" | "A" | "e" | "y" | "l" | "d" | "s" | "n" | "t" | "m" | "c" | "C" | "L" | "La" | "Le") {
                continue;
            }
            let hits: Vec<(String, &'static str)> = syms.iter().filter(|(s, _)| *s == tok).map(|(s, b)| (s.to_string(), *b)).collect();
            if let Some(h) = hits.first() {
                let mut v = vec![h.clone()];
                for x in hits.into_iter().skip(1) {
                    if !v.iter().any(|y| y.1 == x.1) {
                        v.push(x);
                    }
                }
                return v;
            }
        }
    }
    let rest = &f[from..];
    // "احسب شدة قوة لابلاس": شدة (magnitude) of the quantity named next, not the current's.
    let rest = match rest.trim_start().strip_prefix(&fold("شدة ")) {
        Some(r) if names().iter().any(|(n, _, _)| r.starts_with(n.as_str())) => r,
        _ => rest,
    };
    let mut best: Option<usize> = None;
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for (n, s, b) in names() {
        if let Some(p) = rest.find(n.as_str()) {
            // A name inside a longer word does not count ("masse" in "masses" does).
            if rest[..p].ends_with(|c: char| c.is_alphabetic()) && !rest[..p].ends_with("ال") {
                continue;
            }
            // The start of a longer name is that name: "travail" in "travail d'extraction".
            if names().iter().any(|(n2, _, _)| n2.len() > n.len() && n2.starts_with(n.as_str()) && rest[p..].starts_with(n2.as_str())) {
                continue;
            }
            // A name followed by its value is a given ("travail d'extraction 2,3 ev").
            // Not "l'énergie du niveau n = 3": there the value belongs to n.
            if rest[p + n.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            if best.is_none_or(|bp| p < bp) {
                best = Some(p);
                out.clear();
            }
            if best == Some(p) && !out.iter().any(|(o, _)| o == s) {
                out.push((s.clone(), b));
            }
        }
    }
    // "le rayon" is r of a circle or R of a trajectory: the data decide.
    for (s, b) in out.clone() {
        let up = s.to_uppercase();
        if s.len() == 1 && up != s && all_syms().iter().any(|(t, tb)| *t == up && *tb == b) && !out.iter().any(|(o, _)| *o == up) {
            out.push((up, b));
        }
    }
    // "la période" of an oscillator is its natural period T0 (ω0, ν0 likewise).
    for (s, b) in out.clone() {
        let s0 = format!("{s}0");
        if all_syms().iter().any(|(t, tb)| *t == s0 && *tb == b) && !out.iter().any(|(o, _)| *o == s0) {
            out.push((s0, b));
        }
    }
    out
}

/// How well the words of a relation's name match the text (to prefer "pendule simple").
/// Relations that only hold in a stated situation: a strong acid or base formula never answers
/// a question about a weak one, and pKa = pH only at the half-equivalence.
fn fits(r: &Rel, text: &str) -> bool {
    let f = fold(text);
    let has = |ws: &[&str]| ws.iter().any(|w| f.contains(&fold(w)));
    let mixture = has(&["melang", "mix", "ajoute", "verse", "add", "نمزج", "مزج", "خليط", "نضيف"])
        && has(&["acide", "acid", "حمض"]) && has(&["base", "soude", "hydroxyde", "naoh", "koh", "اساس", "الصودا"]);
    match r.id.as_str() {
        // An acid mixed with a base is a reaction (the pH of the mixture), not the acid alone.
        "strong_acid" | "strong_base" => !has(&["faible", "weak", "ضعيف", "ضعيفة", "pka", " ka "]) && !mixture,
        "weak_acid" => !has(&["fort", "strong", "قوي", "hcl", "hno3", "chlorhydrique", "nitrique"]) && !mixture,
        // F = I·l·B and F = q·v·B hold for a right angle only: an angle given is another case.
        "laplace" | "lorentz" => !has(&["°", "angle", "زاوية", "sin"]) || has(&["perpendicul", "عمودي"]),
        // Free fall needs a fall: not a car accelerating, where g would be made up.
        // Launched horizontally, the speed given is horizontal: only h = ½·g·t² holds.
        "free_fall" | "free_fall_t" if has(&["horizontal", "افقي", "أفقي"]) => false,
        "free_fall" | "free_fall_t" | "free_fall_h" => has(&["chut", "tomb", "lach", "fall", "drop", "سقوط", "يسقط", "سقط", "hauteur", "height", "ارتفاع", "altitude", "lanc", "throw", "قذف", "pesanteur", "gravit", "جاذبي", "g ="]),
        "series" => has(&["serie", "series", "تسلسل", "التوالي", "توالي"]),
        "parallel" => has(&["parallel", "derivation", "توازي", "التوازي", "تفرع"]),
        "half_equivalence" => has(&["demi-equivalence", "demi equivalence", "half-equivalence", "half equivalence", "نصف التكافؤ"]),
        _ => true,
    }
}

fn name_score(r: &Rel, text: &str) -> usize {
    let f = fold(text);
    r.names.iter().map(|n| fold(n).split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 3 && f.contains(*w)).count()).max().unwrap_or(0)
}

// ---- solving --------------------------------------------------------------------------------

#[derive(Clone)]
struct Known {
    si: f64,
    base: &'static str,
    /// Index of the datum, or None for a computed value or a constant.
    datum: Option<usize>,
    constant: bool,
}

struct Derivation {
    rel: usize,
    var: usize,
    si: f64,
}

/// Value of `sym` for use in relation `r` (in that relation's unit), if available.
fn value_for(known: &[(String, Known)], r: &Rel, sym: &str) -> Option<(f64, usize)> {
    let want = r.var(sym).map(|v| (base(&v.unit), unit(&v.unit).map_or(1.0, |(_, f)| f)));
    for (k, (s, kn)) in known.iter().enumerate() {
        if s != sym {
            continue;
        }
        match want {
            Some((b, f)) if kn.base == b || kn.base == "?" => return Some((if kn.base == "?" { kn.si } else { kn.si / f }, k)),
            Some(_) => {}
            None => return Some((kn.si, k)),
        }
    }
    None
}

fn fmt(x: f64, lang: Lang) -> String {
    let sep = if matches!(lang, Lang::En) { "." } else { "," };
    let sup = |s: &str| s.chars().map(|c| match c { '-' => '⁻', '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴', '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', _ => '⁹' }).collect::<String>();
    if x == 0.0 {
        return "0".into();
    }
    let ax = x.abs();
    let trim = |s: String| {
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        s.replace('.', sep)
    };
    if !(1e-3..1e5).contains(&ax) {
        let e = ax.log10().floor() as i32;
        let mut m = x / 10f64.powi(e);
        let mut e = e;
        if (m.abs() * 100.0).round() / 100.0 >= 10.0 {
            m /= 10.0;
            e += 1;
        }
        return format!("{}×10{}", trim(format!("{m:.2}")), sup(&e.to_string()));
    }
    let digits = (2 - ax.log10().floor() as i32).max(0) as usize;
    trim(format!("{x:.digits$}"))
}

/// A formula as shown to the student: π, √, λ, ·, ².
fn pretty(expr: &str) -> String {
    let mut out = String::new();
    let b = expr.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_alphabetic() {
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push_str(match &expr[st..i] {
                "lambda" | "lambdar" => "λ",
                "alpha" => "α",
                "tau" => "τ",
                "w0" => "ω0",
                "Phi" => "Φ",
                "nu" => "ν",
                "nu0" => "ν0",
                "thalf" => "t½",
                "frac" => "N/N0",
                "dm" => "Δm",
                "dl" => "Δl",
                "H3O" => "[H3O+]",
                "Ab" => "[A⁻]",
                "AH" => "[AH]",
                "nexp" => "n_exp",
                "nth" => "n_th",
                "pi" => "π",
                "sqrt" => "√",
                "Pe" => "P",
                s => s,
            });
            continue;
        }
        match c {
            b'*' => out.push('·'),
            b'^' if i + 1 < b.len() && matches!(b[i + 1], b'2' | b'3') && (i + 2 == b.len() || !b[i + 2].is_ascii_digit()) => {
                out.push(if b[i + 1] == b'2' { '²' } else { '³' });
                i += 1;
            }
            _ => out.push(c as char),
        }
        i += 1;
    }
    out
}

/// The expression with each symbol replaced by its value.
fn substitute(expr: &str, val: &dyn Fn(&str) -> Option<f64>, lang: Lang) -> String {
    let mut out = String::new();
    let b = expr.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphabetic() {
            let st = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let id = &expr[st..i];
            if id == "alpha" {
                if let Some(v) = val(id) {
                    out.push_str(&format!("{}°", fmt(v * 180.0 / std::f64::consts::PI, lang)));
                    continue;
                }
            }
            match val(id) {
                Some(v) if !(id == "e" && expr[i..].starts_with('^')) && !FUNCS.contains(&id) && id != "pi" => {
                    let s = fmt(v, lang);
                    if v < 0.0 || s.contains('×') { out.push_str(&format!("({s})")) } else { out.push_str(&s) }
                }
                _ => out.push_str(&pretty(id)),
            }
            continue;
        }
        if b[i] == b'^' && i + 1 < b.len() && matches!(b[i + 1], b'2' | b'3') && (i + 2 == b.len() || !b[i + 2].is_ascii_digit()) {
            out.push(if b[i + 1] == b'2' { '²' } else { '³' });
            i += 2;
            continue;
        }
        out.push_str(&pretty(&expr[i..i + 1]));
        i += 1;
    }
    out
}

fn tr(lang: Lang, key: &str) -> &'static str {
    let k = match lang { Lang::Fr => 0, Lang::Ar | Lang::Mey => 1, Lang::En => 2 };
    let t: [&str; 3] = match key {
        "data" => ["Données", "المعطيات", "Data"],
        "find" => ["Calculer", "احسب", "Find"],
        "convert" => ["Conversion en unités du système international", "التحويل إلى وحدات النظام الدولي", "Conversion to SI units"],
        "const" => ["On prend", "نأخذ", "We take"],
        "rel" => ["Relation", "العلاقة", "Relation"],
        "an" => ["Application numérique", "تطبيق عددي", "Numerical application"],
        "where" => ["avec", "حيث", "where"],
        "known" => ["Formule du cours", "قانون الدرس", "Formula from the course"],
        _ => ["", "", ""],
    };
    t[k]
}

fn name_of(v: &Var, lang: Lang) -> &str {
    &v.names[match lang { Lang::Fr => 0, Lang::Ar | Lang::Mey => 1, Lang::En => 2 }]
}

fn rel_name(r: &Rel, lang: Lang) -> &str {
    &r.names[match lang { Lang::Fr => 0, Lang::Ar | Lang::Mey => 1, Lang::En => 2 }]
}

fn unit_pretty(u: &str) -> String {
    match u {
        "s-1" | "s^-1" | "1/s" => "s⁻¹".into(),
        "an-1" => "an⁻¹".into(),
        "j-1" => "j⁻¹".into(),
        _ => u.replace("^2", "²").replace("^3", "³").replace("m.s-1", "m·s⁻¹").replace("m.s-2", "m·s⁻²"),
    }
}

fn unit_shown(u: &str) -> String {
    match u {
        "1" => String::new(),
        "ohm" => " Ω".into(),
        "1/s" => " s⁻¹".into(),
        _ => format!(" {}", u.replace("^2", "²").replace("^3", "³")),
    }
}

fn finish(lang: Lang, question: String, steps: Vec<String>, answer: String, verified: bool) -> Worked {
    let iso = |s: String| if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s };
    Worked { question: iso(question), steps: steps.into_iter().map(iso).collect(), answer: iso(answer), verified }
}

/// The formula asked for, with what each letter means ("formule de la période du pendule simple").
fn explain(target: &[(String, &'static str)], text: &str, lang: Lang) -> Option<Worked> {
    let rels = relations();
    let (r, _) = rels
        .iter()
        .filter(|r| target.iter().any(|(s, b)| r.var(s).is_some_and(|v| base(&v.unit) == *b)))
        .map(|r| (r, name_score(r, text)))
        .max_by_key(|(_, s)| *s)?;
    let legend: Vec<String> = r
        .vars
        .iter()
        .map(|v| match unit_shown(&v.unit).trim() {
            "" => format!("{} : {}", pretty(&v.sym), name_of(v, lang)),
            u => format!("{} : {} ({u})", pretty(&v.sym), name_of(v, lang)),
        })
        .collect();
    let mut steps = vec![format!("{} : {}", rel_name(r, lang), r.shown)];
    steps.push(format!("{} {}", tr(lang, "where"), legend.join(" ; ")));
    for (s, _) in target {
        if let Some(v) = r.var(s) {
            steps.push(format!("{} = {}", pretty(&v.sym), pretty(&v.expr)));
        }
    }
    Some(finish(lang, format!("{} : {}", tr(lang, "known"), rel_name(r, lang)), steps, r.shown.clone(), true))
}

/// A physics or chemistry exercise in the student's words, if it is one.
pub fn answer(text: &str, lang: Lang) -> Option<Worked> {
    answer_id(text, lang).map(|(w, _)| w)
}

/// Like [`answer`], with the relation used (`spring_T`), or "" for a formula shown.
pub fn answer_id(text: &str, lang: Lang) -> Option<(Worked, String)> {
    let mut target = read_target(text);
    let f = fold(text);
    // "Chargé à 63 %": the time constant, by definition.
    if f.contains("63") && f.contains('%') && ["condensateur", "capacitor", "مكثف", "rc"].iter().any(|w| f.contains(w)) {
        target = vec![("tau".to_string(), "s")];
    }
    // "Calculer sa concentration": of the acid or of the base, as the text says.
    if target.iter().any(|(s, _)| s == "C") && ["acide", "acid", "حمض", "soude", "hydroxyde", "base", "اساس"].iter().any(|w| f.contains(w)) {
        let base = ["soude", "hydroxyde", "base", "اساس", "naoh", "koh"].iter().any(|w| f.contains(w));
        target = vec![(if base { "Cb" } else { "Ca" }.to_string(), "mol/L")];
    }
    if target.is_empty() {
        return None;
    }
    let data = read_data(text, lang);
    if data.is_empty() {
        let f = fold(text);
        let asks_formula = ["formule", "relation", "expression", "loi ", "قانون", "علاقه", "عباره", "formula", "law", "equation"].iter().any(|k| f.contains(k));
        return if asks_formula { explain(&target, text, lang).map(|w| (w, String::new())) } else { None };
    }
    // A math question with numbers but no physical unit is not for us.
    let chem = |d: &Datum| d.syms.iter().any(|s| ["pH", "pKa", "Ka"].contains(&s.as_str()));
    if data.iter().all(|d| (d.base == "?" || d.base == "1") && !d.explicit && !chem(d)) {
        return None;
    }
    let (target, data) = dilution(text, target, data);
    let (target, data) = resistors(text, target, data);
    solve_id(&target, &data, text, lang).ok()
}

/// Two resistors "de 6 Ω et 3 Ω montées en parallèle": R1 and R2 in the order written, and
/// the resistance asked is the equivalent one.
fn resistors(text: &str, target: Vec<(String, &'static str)>, mut data: Vec<Datum>) -> (Vec<(String, &'static str)>, Vec<Datum>) {
    let f = fold(text);
    let combo = ["serie", "series", "parallel", "derivation", "تسلسل", "توالي", "توازي", "تفرع"].iter().any(|w| f.contains(&fold(w)));
    let rs: Vec<usize> = (0..data.len()).filter(|&k| data[k].base == "ohm" && !data[k].explicit).collect();
    if !combo || rs.len() != 2 {
        return (target, data);
    }
    data[rs[0]].syms = vec!["R1".into()];
    data[rs[1]].syms = vec!["R2".into()];
    let target = if target.iter().any(|(s, _)| s == "R" || s == "Req") || target.is_empty() { vec![("Req".to_string(), "ohm")] } else { target };
    (target, data)
}

/// A dilution told in words ("on prélève 10 mL de la solution à 0,5 mol/L et on complète à
/// 250 mL"): the volume taken is the smaller one, the final volume the larger, and the mother
/// solution is the more concentrated.
fn dilution(text: &str, target: Vec<(String, &'static str)>, mut data: Vec<Datum>) -> (Vec<(String, &'static str)>, Vec<Datum>) {
    let f = fold(text);
    if !["dilu", "تخفيف", "نخفف", "يخفف"].iter().any(|w| f.contains(w)) || data.iter().any(|d| d.explicit) {
        return (target, data);
    }
    let vols: Vec<usize> = (0..data.len()).filter(|&k| data[k].base == "L").collect();
    let concs: Vec<usize> = (0..data.len()).filter(|&k| data[k].base == "mol/L").collect();
    let asks = |b: &str| target.iter().any(|(_, tb)| *tb == b);
    let by = |ks: &[usize], data: &[Datum]| {
        let mut ks = ks.to_vec();
        ks.sort_by(|a, b| data[*a].si.total_cmp(&data[*b].si));
        ks
    };
    if vols.len() == 2 && concs.len() == 1 && asks("mol/L") {
        let v = by(&vols, &data);
        data[v[0]].syms = vec!["V1".into()];
        data[v[1]].syms = vec!["V2".into()];
        data[concs[0]].syms = vec!["C1".into()];
        return (vec![("C2".into(), "mol/L")], data);
    }
    if vols.len() == 1 && concs.len() == 2 && (asks("L") || ["volume", "prelever", "حجم"].iter().any(|w| f.contains(w))) {
        let c = by(&concs, &data);
        data[c[1]].syms = vec!["C1".into()];
        data[c[0]].syms = vec!["C2".into()];
        data[vols[0]].syms = vec!["V2".into()];
        return (vec![("V1".into(), "L")], data);
    }
    (target, data)
}

fn solve(target: &[(String, &'static str)], data: &[Datum], text: &str, lang: Lang) -> Result<Worked, MathError> {
    solve_id(target, data, text, lang).map(|(w, _)| w)
}

/// Like [`solve`], with the id of the relation that gives the answer.
fn solve_id(target: &[(String, &'static str)], data: &[Datum], text: &str, lang: Lang) -> Result<(Worked, String), MathError> {
    let rels = relations();
    let mut known: Vec<(String, Known)> = Vec::new();
    for (k, d) in data.iter().enumerate() {
        for s in &d.syms {
            known.push((s.clone(), Known { si: d.si, base: d.base, datum: Some(k), constant: false }));
        }
    }
    for (s, v, _, b) in CONSTS {
        known.push((s.to_string(), Known { si: *v, base: b, datum: None, constant: true }));
    }
    let is_target = |s: &str, b: &str| target.iter().any(|(t, tb)| t == s && (*tb == b || *tb == "?"));
    let given = |known: &[(String, Known)], s: &str, b: &str| known.iter().any(|(k, kn)| k == s && !kn.constant && (kn.base == b || kn.base == "?"));
    let mut derivs: Vec<Derivation> = Vec::new();
    let mut found = None;
    for _round in 0..4 {
        // Every value computable now: (score, relation, variable, value, symbols used).
        let mut cands: Vec<(i64, usize, usize, f64)> = Vec::new();
        for (ri, r) in rels.iter().enumerate() {
            if !fits(r, text) {
                continue;
            }
            for (vi, v) in r.vars.iter().enumerate() {
                let vb = base(&v.unit);
                if given(&known, &v.sym, vb) || derivs.iter().any(|d| rels[d.rel].vars[d.var].sym == v.sym && base(&rels[d.rel].vars[d.var].unit) == vb) {
                    continue;
                }
                let ds = deps(&v.expr);
                let vals: Option<Vec<(f64, usize)>> = ds.iter().map(|s| value_for(&known, r, s)).collect();
                let Some(vals) = vals else { continue };
                let env = |s: &str| ds.iter().position(|d| d == s).map(|k| vals[k].0);
                let Some(x) = eval(&v.expr, &env) else { continue };
                let used_data = vals.iter().filter(|(_, k)| known[*k].1.datum.is_some()).count() as i64;
                let used_consts = vals.iter().filter(|(_, k)| known[*k].1.constant).count() as i64;
                let score = used_data * 10 - used_consts * 5 + name_score(r, text) as i64 * 3;
                cands.push((score, ri, vi, x));
            }
        }
        if cands.is_empty() {
            break;
        }
        cands.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some(&(_, ri, vi, x)) = cands.iter().find(|(_, ri, vi, _)| is_target(&rels[*ri].vars[*vi].sym, base(&rels[*ri].vars[*vi].unit))) {
            derivs.push(Derivation { rel: ri, var: vi, si: x * unit(&rels[ri].vars[vi].unit).map_or(1.0, |(_, f)| f) });
            found = Some(derivs.len() - 1);
            break;
        }
        for (_, ri, vi, x) in cands {
            let v = &rels[ri].vars[vi];
            if derivs.iter().any(|d| rels[d.rel].vars[d.var].sym == v.sym) {
                continue;
            }
            let si = x * unit(&v.unit).map_or(1.0, |(_, f)| f);
            derivs.push(Derivation { rel: ri, var: vi, si });
            known.push((v.sym.clone(), Known { si, base: base(&v.unit), datum: None, constant: false }));
        }
    }
    let Some(found) = found else { return Err(MathError::Unsupported) };
    // Keep only the derivations the answer needs.
    let mut need = vec![found];
    let mut k = 0;
    while k < need.len() {
        let d = &derivs[need[k]];
        let r = &rels[d.rel];
        for s in deps(&r.vars[d.var].expr) {
            if let Some(j) = derivs.iter().position(|e| rels[e.rel].vars[e.var].sym == s) {
                if !need.contains(&j) && j < need[k] {
                    need.push(j);
                }
            }
        }
        k += 1;
    }
    need.sort();

    // Steps.
    let mut steps = Vec::new();
    let mut convs = Vec::new();
    let mut consts_used = Vec::new();
    let mut known2: Vec<(String, Known)> = known.iter().filter(|(_, kn)| kn.datum.is_some() || kn.constant).cloned().collect();
    let mut lines = Vec::new();
    let mut verified = true;
    for &j in &need {
        let d = &derivs[j];
        let r = &rels[d.rel];
        let v = &r.vars[d.var];
        let ds = deps(&v.expr);
        let mut vals = Vec::new();
        for s in &ds {
            let (x, k) = value_for(&known2, r, s).ok_or(MathError::Unsupported)?;
            let kn = &known2[k].1;
            if let Some(di) = kn.datum {
                let dt = &data[di];
                let target_unit = r.var(s).map(|w| w.unit.as_str()).unwrap_or("");
                let same_factor = unit(&dt.unit).zip(unit(target_unit)).is_some_and(|(a, b)| a == b);
                if !dt.unit.is_empty() && !target_unit.is_empty() && !same_factor && target_unit != "1" {
                    let c = format!("{} = {} = {}{}", pretty(s), dt.shown, fmt(x, lang), unit_shown(target_unit));
                    if !convs.contains(&c) {
                        convs.push(c);
                    }
                }
            }
            if kn.constant {
                if let Some((cs, cv, cu, _)) = CONSTS.iter().find(|c| c.0 == s) {
                    let c = format!("{cs} = {} {cu}", fmt(*cv, lang));
                    if !consts_used.contains(&c) {
                        consts_used.push(c);
                    }
                }
            }
            vals.push((s.clone(), x));
        }
        let env = |s: &str| vals.iter().find(|(n, _)| n == s).map(|(_, x)| *x);
        let x = eval(&v.expr, &env).ok_or(MathError::Domain)?;
        lines.push(if matches!(lang, Lang::Ar | Lang::Mey) {
            format!("{} «{}» : {}", tr(lang, "rel"), rel_name(r, lang), r.shown)
        } else {
            format!("{} ({}) : {}", tr(lang, "rel"), rel_name(r, lang), r.shown)
        });
        let iso_f = format!("{} = {}", pretty(&v.sym), pretty(&v.expr));
        let same = |a: &str| a.replace('−', "-").replace("[A-]", "[A⁻]").replace([' ', '·', '(', ')'], "");
        let iso = if same(&r.shown) == same(&iso_f) || (r.vars[0].sym == v.sym && !r.shown.contains('·') && !r.shown.contains('/')) { String::new() } else { format!(" ⇒ {iso_f}") };
        if !iso.is_empty() {
            let last = lines.pop().unwrap_or_default();
            lines.push(format!("{last}{iso}"));
        }
        let mut sub = substitute(&v.expr, &env, lang);
        if !matches!(lang, Lang::En) {
            sub = sub.replace('.', ",");
        }
        lines.push(format!("{} : {} = {sub} ≈ {}{}", tr(lang, "an"), pretty(&v.sym), fmt(x, lang), unit_shown(&v.unit)));
        // Check: the other forms of the relation give back the values used.
        let mut all = vals.clone();
        all.push((v.sym.clone(), x));
        let env_all = |s: &str| all.iter().find(|(n, _)| n == s).map(|(_, y)| *y);
        for w in &r.vars {
            if w.sym == v.sym {
                continue;
            }
            let (Some(want), Some(got)) = (env_all(&w.sym), eval(&w.expr, &env_all)) else { continue };
            if (want - got).abs() > 1e-6 * want.abs().max(1e-300) {
                verified = false;
            }
        }
        known2.push((v.sym.clone(), Known { si: d.si, base: base(&v.unit), datum: None, constant: false }));
    }
    let res = &derivs[found];
    let rv = &rels[res.rel].vars[res.var];
    let x = res.si / unit(&rv.unit).map_or(1.0, |(_, f)| f);
    let named: Vec<String> = data
        .iter()
        .map(|d| format!("{} = {}", pretty(&d.syms[0]), d.shown))
        .collect();
    let question = if matches!(lang, Lang::Ar | Lang::Mey) {
        format!("{} : {}\n{} {} {}", tr(lang, "data"), named.join(" ; "), tr(lang, "find"), name_of(rv, lang), pretty(&rv.sym))
    } else {
        format!("{} : {}. {} {} ({}).", tr(lang, "data"), named.join(" ; "), tr(lang, "find"), pretty(&rv.sym), name_of(rv, lang))
    };
    if !convs.is_empty() {
        steps.push(format!("{} : {}", tr(lang, "convert"), convs.join(" ; ")));
    }
    if !consts_used.is_empty() {
        steps.push(format!("{} {}", tr(lang, "const"), consts_used.join(" ; ")));
    }
    steps.extend(lines);
    let answer = format!("{} ≈ {}{}", pretty(&rv.sym), fmt(x, lang), unit_shown(&rv.unit));
    Ok((finish(lang, question, steps, answer, verified), rels[res.rel].id.clone()))
}

// ---- examples and quizzes -------------------------------------------------------------------

/// The chapters, in syllabus order.
pub const CHAPTERS: [&str; 14] = [
    "dynamics", "applications", "oscillators", "magnetic", "induction", "electricity", "waves", "interference", "atom",
    "photoelectric", "nuclear", "chemistry", "organic", "acids",
];

fn template(r: &Rel) -> Option<(Vec<Datum>, String)> {
    let (d, t) = r.ex.split_once(" ? ")?;
    Some((read_data(d, Lang::En), t.trim().to_string()))
}

fn target_of(r: &Rel, sym: &str) -> Vec<(String, &'static str)> {
    r.var(sym).map(|v| vec![(sym.to_string(), base(&v.unit))]).unwrap_or_default()
}

/// The worked example of a relation (`physex spring_T`).
pub fn example(id: &str, lang: Lang) -> Result<Worked, MathError> {
    let r = relations().iter().find(|r| r.id == id).ok_or(MathError::Unsupported)?;
    let (data, t) = template(r).ok_or(MathError::Unsupported)?;
    let data: Vec<Datum> = data.into_iter().map(|d| relabel(d, lang)).collect();
    solve(&target_of(r, &t), &data, &rel_name(r, lang).to_string(), lang)
}

/// The datum shown in the student's language (decimal comma).
fn relabel(mut d: Datum, lang: Lang) -> Datum {
    let f = if d.unit.is_empty() { 1.0 } else { unit(&d.unit).map_or(1.0, |(_, f)| f) };
    d.shown = format!("{}{}", fmt(d.si / f, lang), if d.unit.is_empty() { String::new() } else if d.unit == "°" { d.unit.clone() } else { format!(" {}", unit_pretty(&d.unit)) });
    d
}

/// A multiple-choice question on a relation (`spring_T`) or a chapter (`oscillators`): the
/// example's numbers varied, the right value and three classic mistakes.
pub fn quiz(spec: &str, seed: u64, lang: Lang) -> Result<crate::quiz::Quiz, MathError> {
    let mut rng = crate::exercises::Rng::new(seed);
    let pool: Vec<&Rel> = relations().iter().filter(|r| r.id == spec || r.chapter == spec).collect();
    if pool.is_empty() {
        return Err(MathError::Unsupported);
    }
    for _ in 0..10 {
        let r = pool[rng.next_u64() as usize % pool.len()];
        let Some((data, t)) = template(r) else { continue };
        let data: Vec<Datum> = data
            .into_iter()
            .map(|mut d| {
                let k = match d.syms[0].as_str() {
                    "n" => (2 + rng.range(0, 3)) as f64 / d.si,
                    "alpha" => [30.0, 45.0, 60.0][rng.range(0, 2) as usize] / (d.si * 180.0 / std::f64::consts::PI),
                    "pKa" | "pH" => 1.0,
                    _ => [1.0, 2.0, 0.5, 1.5, 3.0, 4.0][rng.range(0, 5) as usize],
                };
                d.si *= k;
                relabel(d, lang)
            })
            .collect();
        let Ok(w) = solve(&target_of(r, &t), &data, &rel_name(r, lang).to_string(), lang) else { continue };
        if !w.verified {
            continue;
        }
        // The value and its unit, from "T0 ≈ 0,628 s".
        let Some((lhs, rhs)) = w.answer.split_once(" ≈ ") else { continue };
        let v = r.var(&t).ok_or(MathError::Unsupported)?;
        let x = data_value(&w, &rhs.replace(unit_shown(&v.unit).as_str(), ""), lang);
        let Some(x) = x else { continue };
        let show = |y: f64| format!("{lhs} ≈ {}{}", fmt(y, lang), unit_shown(&v.unit));
        let right = show(x);
        let mut choices = vec![right.clone()];
        let slips = [1000.0, 0.001, 2.0, 0.5, 10.0, 0.1, std::f64::consts::PI, 4.0];
        let start = rng.range(0, slips.len() as i64 - 1) as usize;
        for k in 0..slips.len() {
            let c = show(x * slips[(start + k) % slips.len()]);
            if !choices.contains(&c) {
                choices.push(c);
            }
            if choices.len() == 4 {
                break;
            }
        }
        let right_at = rng.range(0, 3) as usize;
        choices.swap(0, right_at);
        return Ok(crate::quiz::Quiz { worked: w, choices, right: right_at });
    }
    Err(MathError::Unsupported)
}

/// Reads back a number written by [`fmt`].
fn data_value(_w: &Worked, s: &str, _lang: Lang) -> Option<f64> {
    let s = s.trim().replace(',', ".").replace('\u{2066}', "").replace('\u{2069}', "");
    if let Some((m, e)) = s.split_once("×10") {
        let e: String = e.chars().map(|c| match c { '⁻' => '-', '⁰' => '0', '¹' => '1', '²' => '2', '³' => '3', '⁴' => '4', '⁵' => '5', '⁶' => '6', '⁷' => '7', '⁸' => '8', '⁹' => '9', _ => ' ' }).filter(|c| *c != ' ').collect();
        return Some(m.parse::<f64>().ok()? * 10f64.powi(e.parse().ok()?));
    }
    s.parse().ok()
}

/// `phys <exercise>`: the engine command (the tutor also calls [`answer`] directly).
pub fn run(text: &str, lang: Lang) -> Result<Worked, MathError> {
    answer(text, lang).ok_or(MathError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every form of every relation agrees with the first one.
    #[test]
    fn relations_are_consistent() {
        for r in relations() {
            let mut vals: Vec<(String, f64)> = Vec::new();
            let mut seed = 7u64;
            let mut rnd = || {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                0.3 + ((seed >> 33) % 1000) as f64 / 2000.0
            };
            for v in &r.vars[1..] {
                for d in deps(&v.expr) {
                    if !vals.iter().any(|(n, _)| *n == d) && d != r.vars[0].sym {
                        let x = match d.as_str() { "n" => 3.0, "En" => -1.51, "pH" | "pKa" => 4.0 + rnd(), _ => rnd() };
                        vals.push((d, x));
                    }
                }
            }
            for v in &r.vars {
                for d in deps(&v.expr) {
                    if !vals.iter().any(|(n, _)| *n == d) && d != r.vars[0].sym {
                        let x = rnd();
                        vals.push((d, x));
                    }
                }
            }
            let v0 = &r.vars[0];
            let env = |s: &str| vals.iter().find(|(n, _)| n == s).map(|(_, x)| *x);
            let x0 = eval(&v0.expr, &env).unwrap_or_else(|| panic!("{}: {}", r.id, v0.expr));
            vals.retain(|(n, _)| *n != v0.sym);
            vals.push((v0.sym.clone(), x0));
            for v in &r.vars[1..] {
                let env = |s: &str| vals.iter().find(|(n, _)| n == s).map(|(_, x)| *x);
                let (Some(want), Some(got)) = (env(&v.sym), eval(&v.expr, &env)) else { panic!("{}: {} not computable", r.id, v.sym) };
                assert!((want - got).abs() < 1e-9 * want.abs().max(1.0), "{}: {} = {} gives {got}, want {want}", r.id, v.sym, v.expr);
            }
            assert!(r.names.iter().all(|n| !n.is_empty()), "{} names", r.id);
        }
    }

    fn ask(q: &str) -> Worked {
        answer(q, Lang::Fr).unwrap_or_else(|| panic!("no answer: {q}"))
    }

    #[test]
    fn exercises() {
        for (q, want) in [
            ("Un solide de masse m = 200 g est accroché à un ressort de raideur k = 20 N/m. Calculer la période propre T0.", "T0 ≈ 0,628 s"),
            ("Un pendule simple de longueur l = 1 m. Calculer sa période.", "T0 ≈ 2,01 s"),
            ("Calculer la période d'un pendule simple de longueur 2,5 m", "T0 ≈ 3,17 s"),
            ("Un pendule simple a une période de 2 s. Calculer sa longueur", "l ≈ 0,993 m"),
            ("Une solution d'acide chlorhydrique a un pH de 3. Calculer sa concentration", "Ca ≈ 0,001 mol/L"),
            ("Un condensateur de 5 µF est relié à une résistance de 2 kΩ. Au bout de combien de temps est-il chargé à 63 % ?", "τ ≈ 0,01 s"),
            ("Une force de 10 N fait un angle de 60° avec le déplacement de 5 m. Calculer le travail", "W ≈ 25 J"),
            ("احسب دور نواس بسيط طوله 1 m", "T0 ≈ 2,01 s"),
            ("احسب شدة قوة لابلاس المطبقة على موصل طوله 0,2 m يجتازه تيار شدته 3 A في حقل مغناطيسي شدته 0,5 T", "F ≈ 0,3 N"),
            ("احسب تردد موجة طولها 2 m وسرعتها 340 m/s", "f ≈ 170 Hz"),
            ("Un satellite tourne sur une orbite de rayon 7000 km autour de la Terre. Calculer sa vitesse", "v ≈ 7542 m/s"),
            ("La demi-vie du carbone 14 est 5730 ans. Quelle fraction reste après 11460 ans ?", "N/N0 ≈ 0,25"),
            // Starting from rest: v0 = 0, and no free fall made up with g.
            ("Un mobile part du repos avec une accélération de 2 m/s². Quelle distance parcourt-il en 5 s ?", "x ≈ 25 m"),
            ("A car starts from rest with an acceleration of 3 m/s^2. What is its speed after 4 s?", "v ≈ 12 m/s"),
            // Launched horizontally: the fall time from the height, not from the horizontal speed.
            ("Une bille est lancée horizontalement à 10 m/s d'une hauteur de 5 m (g = 10 m/s²). Durée de la chute ?", "t ≈ 1 s"),
            ("Un ressort de raideur 50 N/m est comprimé de 10 cm. Calculer son énergie potentielle élastique.", "Epe ≈ 0,25 J"),
            ("Deux résistances de 6 Ω et 3 Ω sont montées en parallèle. Résistance équivalente ?", "Req ≈ 2 Ω"),
            ("Deux résistances de 6 Ω et 3 Ω sont montées en série. Calculer la résistance équivalente.", "Req ≈ 9 Ω"),
            ("مقاومتان 6 Ω و 3 Ω مركبتان على التوازي، احسب المقاومة المكافئة", "Req ≈ 2 Ω"),
            ("Calculer la force de Laplace sur un conducteur de longueur 0,1 m parcouru par un courant de 2 A dans un champ de 0,5 T", "F ≈ 0,1 N"),
            ("Calculer l'énergie d'un photon de longueur d'onde λ = 600 nm.", "E ≈ 3,31×10⁻¹⁹ J"),
            ("Calculer la quantité de matière contenue dans m = 9 g d'eau, M = 18 g/mol.", "n ≈ 0,5 mol"),
            ("Calculer le pH d'une solution d'acide chlorhydrique de concentration C = 0,01 mol/L.", "pH ≈ 2"),
            ("Calculer le pH d'une solution de soude de concentration C = 0,01 mol/L.", "pH ≈ 12"),
            ("Une voiture roule à v = 72 km/h. Sa masse est m = 1 t. Calculer son énergie cinétique.", "Ec ≈ 2×10⁵ J"),
            ("Un électron de vitesse v = 2×10^6 m/s entre dans un champ B = 1 mT. m = 9,1.10-31 kg, q = 1,6.10-19 C. Calculer le rayon R de la trajectoire.", "R ≈ 0,0114 m"),
            ("On dose Va = 20 mL d'acide par Cb = 0,1 mol/L. L'équivalence est obtenue pour VbE = 12 mL. Calculer Ca.", "Ca ≈ 0,06 mol/L"),
            ("Calculer l'énergie du niveau n = 3 de l'atome d'hydrogène.", "En ≈ -1,51 eV"),
            ("احسب الدور الذاتي لنواس مرن كتلته m = 200 g وصلابة نابضه k = 20 N/m", "T0 ≈ 0,628 s"),
            ("A spring of stiffness k = 50 N/m oscillates with amplitude Xm = 4 cm. Find the mechanical energy.", "E ≈ 0,04 J"),
        ] {
            let w = ask(q);
            assert_eq!(w.answer, want, "{q}\n{w:?}");
            assert!(w.verified, "{q}");
        }
    }

    #[test]
    fn math_is_left_alone() {
        for q in ["Calculer la dérivée de x^2 ln x", "Calculer la limite de ln(x)/x en +∞", "Calculer 2 puissance 10", "Calculer la distance du point A(1;2) à la droite x + y = 0", "Résoudre x^2 - 4 = 0", "Calculer la période de f(x) = cos(2x)"] {
            assert!(answer(q, Lang::Fr).is_none(), "{q}");
        }
    }
}

#[cfg(test)]
mod quiz_tests {
    use super::*;

    /// Every relation's example is solved and verified, and gives a quiz in every language.
    #[test]
    fn every_example_and_quiz() {
        for r in relations() {
            for lang in [Lang::Fr, Lang::Ar, Lang::En] {
                let w = example(&r.id, lang).unwrap_or_else(|e| panic!("{}: {e:?}", r.id));
                assert!(w.verified, "{}", r.id);
                for seed in 1..6 {
                    let q = quiz(&r.id, seed, lang).unwrap_or_else(|e| panic!("quiz {}: {e:?}", r.id));
                    assert_eq!(q.choices.len(), 4, "{}: {:?}", r.id, q.choices);
                }
            }
        }
        for ch in CHAPTERS {
            assert!(quiz(ch, 3, Lang::Fr).is_ok(), "{ch}");
        }
    }
}

