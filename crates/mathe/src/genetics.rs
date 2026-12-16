//! Genetics crosses (Natural sciences, 7AS Série D): the gametes of each parent, the cross
//! table and the proportions of genotypes and phenotypes, counted exactly.
//!
//! Notations: `Aa × aa`, `AaBb × aabb` (independent genes), `A//a × a//a`, `AB//ab × ab//ab`
//! (linked genes, no crossing-over) and `XAXa × XaY` or `X^A X^a × X^a Y` (sex-linked).

use crate::steps::{isolate_math, Lang};
use crate::{MathError, Worked};

/// A parent: its chromosomes as allele strings (one letter per gene), or sex chromosomes.
#[derive(Clone, Debug)]
struct Parent {
    /// Gametes with their weight.
    gametes: Vec<(String, u64)>,
    shown: String,
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn frac(n: u64, d: u64) -> String {
    let g = gcd(n, d).max(1);
    if d / g == 1 { format!("{}", n / g) } else { format!("{}/{}", n / g, d / g) }
}

/// "AaBb" → independent genes; every combination of one allele per gene, equally likely.
fn independent(g: &str) -> Option<Parent> {
    let c: Vec<char> = g.chars().collect();
    if c.is_empty() || c.len() % 2 != 0 || !c.iter().all(|x| x.is_ascii_alphabetic()) {
        return None;
    }
    let mut gametes = vec![(String::new(), 1u64)];
    for p in c.chunks(2) {
        if p[0].to_ascii_lowercase() != p[1].to_ascii_lowercase() {
            return None;
        }
        let mut next = Vec::new();
        for (s, w) in &gametes {
            for a in [p[0], p[1]] {
                next.push((format!("{s}{a}"), *w));
            }
        }
        gametes = next;
    }
    Some(Parent { gametes: merge(gametes), shown: g.to_string() })
}

/// "AB//ab": two homologous chromosomes, genes linked (no crossing-over).
fn linked(g: &str) -> Option<Parent> {
    let (a, b) = g.split_once("//")?;
    let (a, b) = (a.trim_matches(['(', ')', ' ']), b.trim_matches(['(', ')', ' ']));
    if a.is_empty() || a.len() != b.len() || !a.chars().chain(b.chars()).all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if !a.chars().zip(b.chars()).all(|(x, y)| x.to_ascii_lowercase() == y.to_ascii_lowercase()) {
        return None;
    }
    Some(Parent { gametes: merge(vec![(a.to_string(), 1), (b.to_string(), 1)]), shown: format!("{a}//{b}") })
}

/// "XAXa", "X^A X^a", "XaY": a gene on the X chromosome.
fn sex_linked(g: &str) -> Option<Parent> {
    let t: String = g.chars().filter(|c| !matches!(c, '^' | ' ' | '(' | ')')).collect();
    let mut chroms = Vec::new();
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            'X' if i + 1 < c.len() && c[i + 1].is_ascii_alphabetic() && c[i + 1] != 'X' && c[i + 1] != 'Y' => {
                chroms.push(format!("X{}", c[i + 1]));
                i += 2;
            }
            'Y' => {
                chroms.push("Y".to_string());
                i += 1;
            }
            _ => return None,
        }
    }
    if chroms.len() != 2 || chroms.iter().all(|c| c == "Y") {
        return None;
    }
    let shown = chroms.iter().map(|c| if c == "Y" { "Y".to_string() } else { format!("X^{}", &c[1..]) }).collect::<Vec<_>>().join(" ");
    Some(Parent { gametes: merge(chroms.into_iter().map(|c| (c, 1)).collect()), shown })
}

fn merge(v: Vec<(String, u64)>) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for (s, w) in v {
        match out.iter_mut().find(|(t, _)| *t == s) {
            Some(e) => e.1 += w,
            None => out.push((s, w)),
        }
    }
    out
}

fn parent(g: &str) -> Option<Parent> {
    if g.contains("//") {
        linked(g)
    } else if g.starts_with('X') && (g.contains('Y') || g.matches('X').count() == 2) {
        sex_linked(g)
    } else {
        independent(g)
    }
}

/// Child genotype from two gametes, dominant allele first for each gene.
fn child(a: &str, b: &str, linked: bool) -> String {
    if a.starts_with('X') || a == "Y" {
        let mut v = [a, b];
        // X before Y, dominant before recessive.
        v.sort_by_key(|c| (*c == "Y", c.chars().nth(1).is_some_and(|x| x.is_ascii_lowercase())));
        return v.iter().map(|c| if *c == "Y" { "Y".to_string() } else { format!("X^{}", &c[1..]) }).collect::<Vec<_>>().join(" ");
    }
    if linked {
        let (x, y) = if a <= b { (a, b) } else { (b, a) };
        return format!("{x}//{y}");
    }
    a.chars().zip(b.chars()).map(|(x, y)| if x.is_ascii_uppercase() || y.is_ascii_lowercase() { format!("{x}{y}") } else { format!("{y}{x}") }).collect()
}

/// Phenotype: [A] when a dominant allele is present, [a] otherwise; with the sex for X genes.
fn phenotype(g: &str, lang: Lang) -> String {
    if g.contains('X') || g.contains('Y') {
        let male = g.contains('Y');
        let dom = g.contains("X^") && g.split(' ').any(|c| c.len() > 2 && c.chars().nth(2).is_some_and(|x| x.is_ascii_uppercase()));
        let letter = g.split(' ').find(|c| c.starts_with("X^")).and_then(|c| c.chars().nth(2)).unwrap_or('a');
        let p = if dom { letter.to_ascii_uppercase() } else { letter.to_ascii_lowercase() };
        let sex = match (lang, male) {
            (Lang::Fr, true) => "mâle",
            (Lang::Fr, false) => "femelle",
            (Lang::En, true) => "male",
            (Lang::En, false) => "female",
            (_, true) => "ذكر",
            (_, false) => "أنثى",
        };
        return format!("[{p}] {sex}");
    }
    let alleles: Vec<char> = g.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let mut genes: Vec<char> = Vec::new();
    for c in &alleles {
        let l = c.to_ascii_lowercase();
        if !genes.contains(&l) {
            genes.push(l);
        }
    }
    let p: String = genes.iter().map(|l| if alleles.contains(&l.to_ascii_uppercase()) { l.to_ascii_uppercase() } else { *l }).collect();
    format!("[{p}]")
}

fn tr(lang: Lang, k: &str) -> &'static str {
    let i = match lang { Lang::Fr => 0, Lang::Ar | Lang::Mey => 1, Lang::En => 2 };
    let t: [&str; 3] = match k {
        "q" => ["Croisement", "التزاوج", "Cross"],
        "gam" => ["Gamètes de", "أمشاج", "Gametes of"],
        "table" => ["Échiquier de croisement", "شبكة التزاوج", "Punnett square"],
        "geno" => ["Génotypes de la descendance", "الأنماط الوراثية للخلف", "Offspring genotypes"],
        "pheno" => ["Phénotypes de la descendance", "الأنماط الظاهرية للخلف", "Offspring phenotypes"],
        "indep" => ["Gènes indépendants : chaque gamète reçoit un allèle de chaque gène, au hasard.", "مورثات مستقلة: يتلقى كل مشيج حليلًا واحدًا من كل مورثة بالصدفة.", "Independent genes: each gamete gets one allele of each gene, at random."],
        "link" => ["Gènes liés, sans crossing-over : chaque gamète reçoit un des deux chromosomes.", "مورثات مرتبطة دون عبور: يتلقى كل مشيج أحد الصبغيين.", "Linked genes, no crossing-over: each gamete gets one of the two chromosomes."],
        "sex" => ["Gène porté par le chromosome X : le mâle (XY) n'a qu'un allèle.", "مورثة محمولة على الصبغي X: للذكر (XY) حليل واحد فقط.", "Gene on the X chromosome: the male (XY) has a single allele."],
        "dom" => ["L'allèle en majuscule est dominant.", "الحليل المكتوب بحرف كبير سائد.", "The capital-letter allele is dominant."],
        _ => ["", "", ""],
    };
    t[i]
}

/// The cross of two genotypes ("Aa x aa").
pub fn cross(p1: &str, p2: &str, lang: Lang) -> Result<Worked, MathError> {
    let (a, b) = (parent(p1.trim()).ok_or(MathError::Parse(0))?, parent(p2.trim()).ok_or(MathError::Parse(0))?);
    let is_linked = p1.contains("//");
    let is_sex = a.gametes[0].0.starts_with('X');
    if is_linked != p2.contains("//") || is_sex != b.gametes.iter().any(|g| g.0.starts_with('X')) {
        return Err(MathError::Unsupported);
    }
    if !is_sex && a.gametes[0].0.to_lowercase() != b.gametes[0].0.to_lowercase().chars().take(a.gametes[0].0.len()).collect::<String>() {
        // The two parents must carry the same genes.
        let genes = |p: &Parent| p.gametes[0].0.to_lowercase();
        if genes(&a) != genes(&b) {
            return Err(MathError::Unsupported);
        }
    }
    let ta: u64 = a.gametes.iter().map(|g| g.1).sum();
    let tb: u64 = b.gametes.iter().map(|g| g.1).sum();
    let show_g = |s: &str| if s.starts_with('X') { format!("X^{}", &s[1..]) } else { s.to_string() };
    let mut steps = vec![tr(lang, if is_sex { "sex" } else if is_linked { "link" } else { "indep" }).to_string(), tr(lang, "dom").to_string()];
    for (p, t) in [(&a, ta), (&b, tb)] {
        let g: Vec<String> = p.gametes.iter().map(|(s, w)| format!("{} ({})", show_g(s), frac(*w, t))).collect();
        steps.push(format!("{} {} : {}", tr(lang, "gam"), p.shown, g.join(" ; ")));
    }
    // The table: one line per gamete of the first parent.
    let mut kids: Vec<(String, u64)> = Vec::new();
    let mut rows = Vec::new();
    for (ga, wa) in &a.gametes {
        let mut row = Vec::new();
        for (gb, wb) in &b.gametes {
            let c = child(ga, gb, is_linked);
            row.push(c.clone());
            kids.push((c, wa * wb));
        }
        rows.push(format!("{} → {}", show_g(ga), row.join(" | ")));
    }
    steps.push(format!("{} ({} × {}) : {}", tr(lang, "table"), b.gametes.iter().map(|g| show_g(&g.0)).collect::<Vec<_>>().join(", "), "…", rows.join(" ; ")).replace(" × …)", ")"));
    let kids = merge(kids);
    let total = ta * tb;
    let geno: Vec<String> = kids.iter().map(|(k, w)| format!("{k} : {}", frac(*w, total))).collect();
    steps.push(format!("{} : {}", tr(lang, "geno"), geno.join(" ; ")));
    let mut ph: Vec<(String, u64)> = Vec::new();
    for (k, w) in &kids {
        let p = phenotype(k, lang);
        match ph.iter_mut().find(|(q, _)| *q == p) {
            Some(e) => e.1 += w,
            None => ph.push((p, *w)),
        }
    }
    ph.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
    let pheno = ph.iter().map(|(p, w)| format!("{p} : {}", frac(*w, total))).collect::<Vec<_>>().join(" ; ");
    steps.push(format!("{} : {pheno}", tr(lang, "pheno")));
    let iso = |s: String| if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s };
    // Check: the proportions add up to 1.
    let sum: u64 = kids.iter().map(|k| k.1).sum();
    Ok(Worked {
        question: iso(format!("{} : {} × {}", tr(lang, "q"), a.shown, b.shown)),
        steps: steps.into_iter().map(iso).collect(),
        answer: iso(pheno),
        verified: sum == total,
    })
}

/// A cross written in the student's words: two genotypes around "x", "×" or "et".
pub fn answer(text: &str, lang: Lang) -> Option<Worked> {
    let t = text.replace('×', " x ").replace(" X ", " x ").replace('*', " x ");
    let words: Vec<&str> = t.split_whitespace().collect();
    for (k, w) in words.iter().enumerate() {
        if !matches!(*w, "x" | "et" | "and" | "و" | "avec" | "with" | "مع") || k == 0 {
            continue;
        }
        // Up to two words on each side ("X^A X^a x X^a Y").
        for l in 1..=2usize {
            for r in 1..=2usize {
                if k < l || k + r >= words.len() {
                    continue;
                }
                let left = words[k - l..k].join(" ");
                let right = words[k + 1..=k + r].join(" ");
                let clean = |s: &str| s.trim_matches(|c: char| ",.;:?!".contains(c)).replace("((", "(").to_string();
                let (p1, p2) = (clean(&left), clean(&right));
                // A genotype has at least one heterozygous or explicit notation, and no digits.
                let looks = |s: &str| !s.chars().any(|c| c.is_ascii_digit()) && (s.contains("//") || s.contains("X") || s.chars().any(|c| c.is_ascii_uppercase()) && s.chars().any(|c| c.is_ascii_lowercase()));
                if s_ok(&p1) && s_ok(&p2) && (looks(&p1) || looks(&p2)) {
                    if let Ok(w) = cross(&p1, &p2, lang) {
                        return Some(w);
                    }
                }
            }
        }
    }
    None
}

/// A multiple-choice question: the phenotypes of a classic cross, with other crosses'
/// proportions as wrong choices.
pub fn quiz(seed: u64, lang: Lang) -> Result<crate::quiz::Quiz, MathError> {
    let mut r = crate::exercises::Rng::new(seed);
    const CROSSES: [&str; 9] = ["Aa x Aa", "Aa x aa", "AA x aa", "AaBb x AaBb", "AaBb x aabb", "AB//ab x ab//ab", "XAXa x XAY", "XAXa x XaY", "Aabb x aaBb"];
    let letters = [('a', 'b'), ('r', 't'), ('n', 'l'), ('d', 'e')];
    let (x, y) = letters[r.range(0, 3) as usize];
    let relabel = |s: &str| s.chars().map(|c| match c { 'A' => x.to_ascii_uppercase(), 'a' => x, 'B' => y.to_ascii_uppercase(), 'b' => y, c => c }).collect::<String>();
    let k = r.range(0, CROSSES.len() as i64 - 1) as usize;
    let c = relabel(CROSSES[k]);
    let (p1, p2) = c.split_once(" x ").ok_or(MathError::Parse(0))?;
    let w = cross(p1, p2, lang)?;
    let mut choices = vec![w.answer.clone()];
    let mut j = r.range(0, CROSSES.len() as i64 - 1) as usize;
    for _ in 0..CROSSES.len() * 2 {
        j = (j + 1) % CROSSES.len();
        let o = relabel(CROSSES[j]);
        let Some((a, b)) = o.split_once(" x ") else { continue };
        // Same kind of cross, so every choice uses the same genes.
        if o.contains('X') != c.contains('X') {
            continue;
        }
        if let Ok(v) = cross(a, b, lang) {
            if !choices.contains(&v.answer) && phen_genes(&v.answer) == phen_genes(&w.answer) {
                choices.push(v.answer);
            }
        }
        if choices.len() == 4 {
            break;
        }
    }
    // Classic wrong ratios when the list is short.
    for wrong in ["3/4 ; 1/4", "1/2 ; 1/2", "9/16 ; 7/16", "1/4 ; 3/4"] {
        if choices.len() >= 3 {
            break;
        }
        let first = phen_list(&w.answer);
        if first.len() == 2 {
            let (u, v) = wrong.split_once(" ; ").unwrap_or_default();
            let cand = format!("{} : {u} ; {} : {v}", first[0], first[1]);
            if !choices.contains(&cand) {
                choices.push(cand);
            }
        }
    }
    // Or the right phenotypes with their proportions swapped.
    let parts: Vec<(String, String)> = w.answer.split(" ; ").filter_map(|p| p.rsplit_once(" : ").map(|(a, b)| (a.to_string(), b.to_string()))).collect();
    for shift in 1..parts.len() {
        if choices.len() >= 4 {
            break;
        }
        let cand = parts.iter().enumerate().map(|(i, (n, _))| format!("{n} : {}", parts[(i + shift) % parts.len()].1)).collect::<Vec<_>>().join(" ; ");
        if !choices.contains(&cand) {
            choices.push(cand);
        }
    }
    let ratios: &[&[&str]] = match parts.len() {
        2 => &[&["1/2", "1/2"], &["3/4", "1/4"], &["1/4", "3/4"]],
        3 => &[&["1/3", "1/3", "1/3"], &["1/2", "1/4", "1/4"], &["1/4", "1/2", "1/4"]],
        4 => &[&["9/16", "3/16", "3/16", "1/16"], &["1/4", "1/4", "1/4", "1/4"], &["3/8", "1/8", "3/8", "1/8"], &["1/2", "1/4", "1/8", "1/8"]],
        _ => &[],
    };
    for rs in ratios {
        if choices.len() >= 4 {
            break;
        }
        let cand = parts.iter().zip(rs.iter()).map(|((n, _), f)| format!("{n} : {f}")).collect::<Vec<_>>().join(" ; ");
        if !choices.contains(&cand) {
            choices.push(cand);
        }
    }
    let right = r.range(0, choices.len() as i64 - 1) as usize;
    choices.swap(0, right);
    Ok(crate::quiz::Quiz { worked: w, choices, right })
}

fn phen_list(a: &str) -> Vec<String> {
    a.split(" ; ").filter_map(|p| p.rsplit_once(" : ").map(|(n, _)| n.to_string())).collect()
}

fn phen_genes(a: &str) -> usize {
    phen_list(a).first().map_or(0, |p| p.chars().filter(|c| c.is_ascii_alphabetic()).count())
}

fn s_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 16 && parent(s).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ans(q: &str) -> String {
        answer(q, Lang::Fr).unwrap_or_else(|| panic!("{q}")).answer
    }

    #[test]
    fn crosses() {
        assert_eq!(ans("Croisement Aa x Aa"), "[A] : 3/4 ; [a] : 1/4");
        assert_eq!(ans("On croise Aa × aa"), "[A] : 1/2 ; [a] : 1/2");
        assert_eq!(ans("Croisement AaBb x AaBb"), "[AB] : 9/16 ; [Ab] : 3/16 ; [aB] : 3/16 ; [ab] : 1/16");
        assert_eq!(ans("test-cross AaBb x aabb"), "[AB] : 1/4 ; [Ab] : 1/4 ; [aB] : 1/4 ; [ab] : 1/4");
        assert_eq!(ans("AB//ab x ab//ab"), "[AB] : 1/2 ; [ab] : 1/2");
        assert_eq!(ans("X^A X^a x X^A Y"), "[A] femelle : 1/2 ; [A] mâle : 1/4 ; [a] mâle : 1/4");
        assert!(answer("Calculer la dérivée de x^2 + 3x", Lang::Fr).is_none());
        assert!(answer("Résoudre 2x + 3 = 0 et x > 1", Lang::Fr).is_none());
        for seed in 0..30 {
            let q = quiz(seed, Lang::Fr).unwrap();
            assert!(q.choices.len() >= 3 && q.choices[q.right] == q.worked.answer, "{:?}", q.choices);
        }
    }
}
