//! Inheritance shares (Mathématiques 7AS Lettres originales, « تنظيم المعطيات », unit 1): the
//! shares are given (as in the textbook, which takes them from fiqh); the engine does the
//! arithmetic: the common denominator (أصل المسألة), the parts of each heir, ʿawl when they
//! add up to more than the whole, the remainder for the residuary heir (تعصيب), and the
//! amounts and percentages of the estate. It never decides who inherits what.
//!
//! Command: `heritage 460000 ; الزوج 1/2 ; الأم 1/6 ; الشقيقتان 2/3 ; الأخ rest`
//! (the amount is optional).

use crate::steps::{isolate_math, Lang};
use crate::{MathError, Worked};

fn gcd(a: u128, b: u128) -> u128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn lcm(a: u128, b: u128) -> u128 {
    a / gcd(a, b) * b
}

fn frac(n: u128, d: u128) -> String {
    let g = gcd(n, d).max(1);
    if d / g == 1 { format!("{}", n / g) } else { format!("{}/{}", n / g, d / g) }
}

/// An amount `n/d` as the textbook writes it: whole, or with two decimals.
fn amount(n: u128, d: u128) -> String {
    if n % d == 0 {
        group(n / d)
    } else {
        let c = (n * 100 + d / 2) / d;
        format!("{},{:02}", group(c / 100), c % 100)
    }
}

/// 460000 → "460000" (no separators: the student's own notation varies).
fn group(n: u128) -> String {
    n.to_string()
}

fn percent(n: u128, d: u128) -> String {
    if (n * 100) % d == 0 {
        format!("{} %", n * 100 / d)
    } else {
        let c = (n * 10000 + d / 2) / d;
        format!("{},{:02} %", c / 100, c % 100)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heir {
    pub name: String,
    /// The fixed share, or None for the residuary heir.
    pub share: Option<(u128, u128)>,
}

fn tr(lang: Lang, k: &str) -> &'static str {
    let i = match lang { Lang::Fr => 0, Lang::Ar | Lang::Mey => 1, Lang::En => 2 };
    let t: [&str; 3] = match k {
        "q" => ["Partager la succession", "قسّم التركة", "Share the estate"],
        "of" => ["de", "البالغة", "of"],
        "between" => ["entre", "على", "between"],
        "rest" => ["le reste", "الباقي", "the rest"],
        "Rest" => ["Reste", "الباقي", "Remainder"],
        "base" => ["Dénominateur commun des parts (asl al-mas'ala)", "أصل المسألة، أي المضاعف المشترك الأصغر للمقامات", "Common denominator of the shares (asl al-mas'ala)"],
        "parts" => ["Parts (sihâm) sur", "السهام من", "Parts (siham) out of"],
        "sum" => ["Somme des parts", "مجموع السهام", "Sum of the parts"],
        "equal" => ["La somme est égale au dénominateur : le problème est juste (ʿâdila).", "مجموع السهام يساوي الأصل: المسألة عادلة.", "The sum equals the denominator: the problem is exact (ʿadila)."],
        "awl" => ["La somme dépasse le dénominateur : ʿawl, le dénominateur devient", "مجموع السهام أكبر من الأصل: المسألة عائلة، تعول إلى", "The sum exceeds the denominator: ʿawl, the denominator becomes"],
        "short" => ["La somme est inférieure au dénominateur (nâqisa) ; reste", "مجموع السهام أقل من الأصل، المسألة ناقصة، والباقي", "The sum is below the denominator (naqisa); remainder"],
        "to_rest" => ["par ta'sîb pour :", "يأخذه بالتعصيب", "by ta'sib for:"],
        "nothing_left" => ["Il ne reste rien pour", "لا يبقى شيء لـ", "Nothing is left for"],
        "no_asib" => ["aucun héritier résiduaire n'est donné", "لا عاصب في المعطيات", "no residuary heir is given"],
        "share_of" => ["Part —", "نصيب", "Share —"],
        "check" => ["Vérification : la somme des parts", "التحقق: مجموع الأنصبة", "Check: the shares add up to"],
        _ => ["", "", ""],
    };
    t[i]
}

/// Parses the command after `heritage`.
pub fn parse(rest: &str) -> Result<(Option<u128>, Vec<Heir>), MathError> {
    let mut total = None;
    let mut heirs = Vec::new();
    for (k, part) in rest.split([';', '؛']).map(str::trim).filter(|p| !p.is_empty()).enumerate() {
        if k == 0 {
            let digits: String = part.chars().filter(|c| !c.is_whitespace()).collect();
            if let Ok(n) = digits.parse::<u128>() {
                total = Some(n);
                continue;
            }
        }
        let (name, val) = part.rsplit_once(char::is_whitespace).ok_or(MathError::Parse(0))?;
        let share = match val {
            "rest" | "reste" | "الباقي" => None,
            v => Some(fraction(v).ok_or(MathError::Parse(0))?),
        };
        heirs.push(Heir { name: name.trim().to_string(), share });
    }
    if heirs.len() < 2 || heirs.iter().filter(|h| h.share.is_none()).count() > 1 || heirs.iter().all(|h| h.share.is_none()) {
        return Err(MathError::Unsupported);
    }
    Ok((total, heirs))
}

fn fraction(v: &str) -> Option<(u128, u128)> {
    let (n, d) = v.split_once('/')?;
    let (n, d) = (n.trim().parse::<u128>().ok()?, d.trim().parse::<u128>().ok()?);
    (n > 0 && d > 0 && n <= d && d <= 1000).then_some((n, d))
}

/// What each heir gets: (name, parts, out of). The last element is the final denominator.
pub fn distribute(heirs: &[Heir]) -> (Vec<(String, u128)>, u128, u128) {
    let base = heirs.iter().filter_map(|h| h.share).fold(1, |a, (_, d)| lcm(a, d));
    let mut parts: Vec<(String, u128)> = heirs.iter().map(|h| (h.name.clone(), h.share.map_or(0, |(n, d)| n * base / d))).collect();
    let sum: u128 = parts.iter().map(|p| p.1).sum();
    if sum < base {
        if let Some(i) = heirs.iter().position(|h| h.share.is_none()) {
            parts[i].1 = base - sum;
        }
    }
    let total = parts.iter().map(|p| p.1).sum::<u128>().max(base);
    (parts, base, total)
}

pub fn heritage(rest: &str, lang: Lang) -> Result<Worked, MathError> {
    let (total, heirs) = parse(rest)?;
    let (parts, base, den) = distribute(&heirs);
    let fixed: u128 = heirs.iter().zip(&parts).filter(|(h, _)| h.share.is_some()).map(|(_, p)| p.1).sum();
    let asib = heirs.iter().find(|h| h.share.is_none()).map(|h| h.name.clone());
    let list = heirs
        .iter()
        .map(|h| format!("{} {}", h.name, h.share.map_or(tr(lang, "rest").to_string(), |(n, d)| frac(n, d))))
        .collect::<Vec<_>>()
        .join(" ; ");
    let question = match total {
        Some(t) => format!("{} {} {} {} : {list}", tr(lang, "q"), tr(lang, "of"), group(t), tr(lang, "between")),
        None => format!("{} {} : {list}", tr(lang, "q"), tr(lang, "between")),
    };
    let mut steps = vec![format!("{} : {base}", tr(lang, "base"))];
    let shown = heirs.iter().zip(&parts).filter(|(h, _)| h.share.is_some()).map(|(h, p)| format!("{} {}/{base}", h.name, p.1));
    steps.push(format!("{} {base} : {}", tr(lang, "parts"), shown.collect::<Vec<_>>().join(if matches!(lang, Lang::Ar | Lang::Mey) { " ؛ " } else { " ; " })));
    steps.push(format!("{} = {fixed}", tr(lang, "sum")));
    match fixed.cmp(&base) {
        std::cmp::Ordering::Equal => {
            steps.push(tr(lang, "equal").to_string());
            if let Some(a) = &asib {
                steps.push(format!("{} {a}.", tr(lang, "nothing_left")));
            }
        }
        std::cmp::Ordering::Greater => {
            steps.push(format!("{} {fixed}.", tr(lang, "awl")));
            if let Some(a) = &asib {
                steps.push(format!("{} {a}.", tr(lang, "nothing_left")));
            }
        }
        std::cmp::Ordering::Less => match &asib {
            Some(a) => {
                let r = frac(base - fixed, base);
                let r = if r == format!("{}/{base}", base - fixed) { r } else { format!("{}/{base} = {r}", base - fixed) };
                steps.push(format!("{} : {r}, {} {a}.", tr(lang, "Rest"), tr(lang, "to_rest")))
            }
            None => steps.push(format!("{} {} : {}.", tr(lang, "short"), frac(base - fixed, base), tr(lang, "no_asib"))),
        },
    }
    let sep = if matches!(lang, Lang::Ar | Lang::Mey) { " ؛ " } else { " ; " };
    let mut answer = Vec::new();
    let mut sum_n = 0u128;
    for (name, p) in &parts {
        let mut s = format!("{name} {}", frac(*p, den));
        if let Some(t) = total {
            s += &format!(" = {}", amount(t * p, den));
            sum_n += t * p;
        }
        s += &format!(" ({})", percent(*p, den));
        steps.push(format!("{} {s}", tr(lang, "share_of")));
        answer.push(s);
    }
    let allocated: u128 = parts.iter().map(|p| p.1).sum();
    if let Some(t) = total {
        steps.push(format!("{} = {}", tr(lang, "check"), amount(sum_n, den)) + if allocated == den && sum_n == t * den { " ✓" } else { "" });
    }
    let iso = |s: String| if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&s) } else { s };
    Ok(Worked {
        question: iso(question),
        steps: steps.into_iter().map(iso).collect(),
        answer: iso(answer.join(sep)),
        // Exact: every part is an integer number of the final denominator and they add up
        // to it (or the missing remainder is stated).
        verified: allocated == den || asib.is_none(),
    })
}

// ---- the student's words ------------------------------------------------------------------

const WORDS: [(&str, (u128, u128)); 13] = [
    ("الثلثان", (2, 3)),
    ("ثلثان", (2, 3)),
    ("الثلثين", (2, 3)),
    ("ثلثين", (2, 3)),
    ("ثلثا", (2, 3)),
    ("النصف", (1, 2)),
    ("نصف", (1, 2)),
    ("الربع", (1, 4)),
    ("ربع", (1, 4)),
    ("الثمن", (1, 8)),
    ("ثمن", (1, 8)),
    ("الثلث", (1, 3)),
    ("السدس", (1, 6)),
];

fn word_share(w: &str) -> Option<(u128, u128)> {
    let w = w.trim_start_matches('و').trim_start_matches('ب').trim_start_matches('ف');
    WORDS.iter().find(|(k, _)| w == *k).map(|x| x.1).or_else(|| (w == "ثلث").then_some((1, 3))).or_else(|| (w == "سدس").then_some((1, 6)))
}

/// Words after "ل" that are not heirs ("لوجود الفرع الوارث", "لعدم", "لجهة الأب").
const NOT_HEIRS: [&str; 8] = ["وجود", "عدم", "جهة", "تعدد", "كون", "أن", "ذلك", "حجب"];
const QUALIFIERS: [&str; 10] = ["الشقيق", "الشقيقة", "الشقيقتين", "الشقيقتان", "الشقيقات", "لأم", "لأب", "للأم", "للأب", "الابن"];

/// "للزوجة" → "الزوجة", "لأم" → "أم"; None for a word that is not a heir.
fn heir_word(w: &str) -> Option<String> {
    let w = w.trim_start_matches('و');
    let name = if let Some(r) = w.strip_prefix("لل") {
        format!("ال{r}")
    } else if let Some(r) = w.strip_prefix('ل') {
        r.to_string()
    } else {
        return None;
    };
    let bare = name.trim_start_matches("ال");
    (bare.chars().count() >= 2 && !NOT_HEIRS.contains(&bare) && !NOT_HEIRS.contains(&name.as_str())).then_some(name)
}

/// An inheritance problem in the student's words, with the shares given:
/// "توفي عن زوجة وبنتين وأب وترك 240000. الفروض: الثمن للزوجة و2/3 للبنتين و1/6 للأب والباقي للأب تعصيبا".
/// Returns the worked answer and its command.
pub fn answer(text: &str, lang: Lang) -> Option<(Worked, String)> {
    let low = text.to_lowercase();
    if !["توفي", "تركة", "التركة", "ميراث", "الميراث", "الورثة", "فروض", "héritage", "succession", "inheritance", "estate"].iter().any(|k| low.contains(k)) {
        return None;
    }
    // The shares are given after "فروض" when the text first lists the heirs.
    let from = text.find("فروض").unwrap_or(0);
    let body = &text[from..];
    let total = estate(text);
    let mut heirs: Vec<Heir> = Vec::new();
    let cleaned = body.replace(['،', ',', '.', ':', '؛', ';', '(', ')'], " ");
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut pending: Option<Option<(u128, u128)>> = None;
    let mut k = 0;
    while k < words.len() {
        let w = words[k];
        let share = fraction(w.trim_start_matches('و')).or_else(|| word_share(w));
        let lw = w.to_lowercase();
        let rest = w.trim_start_matches('و') == "الباقي" || w.trim_start_matches('و') == "باقي" || lw == "reste" || lw == "rest";
        // French and English: "1/2 pour le mari", "le reste au frère", "1/6 to the mother".
        let latin_heir = || -> Option<(String, usize)> {
            if !matches!(lw.as_str(), "pour" | "au" | "aux" | "à" | "a" | "to" | "for") {
                return None;
            }
            let mut name = Vec::new();
            let mut j = k + 1;
            while let Some(n) = words.get(j) {
                let ln = n.to_lowercase();
                if matches!(ln.as_str(), "et" | "and" | "le" | "the") && !name.is_empty() || fraction(n).is_some() || name.len() == 4 {
                    break;
                }
                name.push(*n);
                j += 1;
            }
            let name = match lw.as_str() { "au" => format!("le {}", name.join(" ")), "aux" => format!("les {}", name.join(" ")), _ => name.join(" ") };
            (!name.is_empty()).then_some((name, j - 1))
        };
        if share.is_some() || rest {
            pending = Some(share);
        } else if let (Some(p), Some((name, end))) = (pending, latin_heir()) {
            if !heirs.iter().any(|h| h.name == name) {
                heirs.push(Heir { name, share: p });
            }
            pending = None;
            k = end;
        } else if let (Some(p), Some(mut name)) = (pending, heir_word(w)) {
            if let Some(q) = words.get(k + 1).filter(|q| QUALIFIERS.contains(q)) {
                name = format!("{name} {q}");
                k += 1;
            }
            // The father can have a share and the rest: keep the share, add the rest.
            if p.is_none() && heirs.iter().any(|h| h.name == name) {
                heirs.push(Heir { name: format!("{name} (تعصيبا)"), share: None });
            } else if !heirs.iter().any(|h| h.name == name) {
                heirs.push(Heir { name, share: p });
            }
            pending = None;
        }
        k += 1;
    }
    if heirs.len() < 2 || heirs.iter().filter(|h| h.share.is_none()).count() > 1 || heirs.iter().all(|h| h.share.is_none()) {
        return None;
    }
    let cmd = format!(
        "heritage {}{}",
        total.map_or(String::new(), |t| format!("{t} ; ")),
        heirs.iter().map(|h| format!("{} {}", h.name, h.share.map_or("rest".to_string(), |(n, d)| format!("{n}/{d}")))).collect::<Vec<_>>().join(" ; ")
    );
    heritage(cmd.strip_prefix("heritage ")?, lang).ok().map(|w| (w, cmd))
}

/// The estate: the largest number of at least 100 ("460000", "6 000 000", "600 دينار").
fn estate(text: &str) -> Option<u128> {
    let mut best = None;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let mut s = String::new();
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || (chars[j] == ' ' && chars.get(j + 1).is_some_and(|c| c.is_ascii_digit()) && chars.get(j + 4).is_none_or(|c| !c.is_ascii_digit()) && chars[j + 1..].iter().take(3).all(|c| c.is_ascii_digit()))) {
                if chars[j] != ' ' {
                    s.push(chars[j]);
                }
                j += 1;
            }
            // Not the denominator or numerator of a fraction.
            let in_frac = chars.get(j) == Some(&'/') || (i > 0 && chars[i - 1] == '/');
            if let (false, Ok(n)) = (in_frac, s.parse::<u128>()) {
                if n >= 100 && best.is_none_or(|b| n > b) {
                    best = Some(n);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    best
}

// ---- quiz -----------------------------------------------------------------------------------

/// Textbook situations, the shares given as in the book.
const CASES: [&[(&str, &str, &str, &str)]; 6] = [
    &[("الزوجة", "l'épouse", "the wife", "1/8"), ("البنتان", "les deux filles", "the two daughters", "2/3"), ("الأب", "le père", "the father", "1/6"), ("الأب (تعصيبا)", "le père (ta'sîb)", "the father (ta'sib)", "rest")],
    &[("الزوج", "le mari", "the husband", "1/2"), ("الشقيقتان", "les deux sœurs germaines", "the two full sisters", "2/3")],
    &[("الأم", "la mère", "the mother", "1/6"), ("البنتان", "les deux filles", "the two daughters", "2/3"), ("الأخ الشقيق", "le frère germain", "the full brother", "rest")],
    &[("الزوج", "le mari", "the husband", "1/2"), ("الأم", "la mère", "the mother", "1/6"), ("الشقيقتان", "les deux sœurs germaines", "the two full sisters", "2/3"), ("الإخوة لأم", "les frères utérins", "the maternal siblings", "1/3")],
    &[("الزوجة", "l'épouse", "the wife", "1/4"), ("الشقيقتان", "les deux sœurs germaines", "the two full sisters", "2/3"), ("الأخ لأب", "le frère consanguin", "the paternal brother", "rest")],
    &[("البنت", "la fille", "the daughter", "1/2"), ("بنت الابن", "la fille du fils", "the son's daughter", "1/6"), ("الأخت الشقيقة", "la sœur germaine", "the full sister", "rest")],
];

fn case_cmd(c: &[(&str, &str, &str, &str)], total: u128, lang: Lang) -> String {
    let name = |h: &(&str, &str, &str, &str)| match lang { Lang::Fr => h.1, Lang::En => h.2, _ => h.0 }.to_string();
    format!("{total} ; {}", c.iter().map(|h| format!("{} {}", name(h), h.3)).collect::<Vec<_>>().join(" ; "))
}

/// One heir's amount: the right one, the amount without ʿawl, another heir's, the share
/// taken of the estate as is.
pub fn quiz(seed: u64, lang: Lang) -> Result<crate::quiz::Quiz, MathError> {
    let mut r = crate::exercises::Rng::new(seed);
    let c = CASES[r.range(0, CASES.len() as i64 - 1) as usize];
    let (_, heirs) = parse(&case_cmd(c, 1, lang))?;
    let (parts, base, den) = distribute(&heirs);
    // An estate every share divides exactly.
    let total = lcm(base, den) * [100, 200, 300, 600, 1000, 1200][r.range(0, 5) as usize];
    let mut w = heritage(&case_cmd(c, total, lang), lang)?;
    let k = r.range(0, parts.len() as i64 - 1) as usize;
    let who = &parts[k].0;
    let right = amount(total * parts[k].1, den);
    let mut choices = vec![right.clone()];
    let mut add = |n: u128, d: u128| {
        let a = amount(n, d);
        if d > 0 && !choices.contains(&a) && n > 0 && choices.len() < 4 {
            choices.push(a);
        }
    };
    add(total * parts[k].1, base);
    for (j, p) in parts.iter().enumerate() {
        if j != k {
            add(total * p.1, den);
        }
    }
    if let Some((n, d)) = heirs[k].share {
        add(total * d, n * 10);
    }
    add(total * (den - parts[k].1), den);
    add(total, 2 * parts.len() as u128);
    let q = match lang {
        Lang::Fr => format!("{}\nCalculer la part de {who}.", w.question),
        Lang::En => format!("{}\nFind the share of {who}.", w.question),
        _ => format!("{}\nاحسب نصيب {who}.", w.question),
    };
    w.question = if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&q) } else { q };
    w.answer = if matches!(lang, Lang::Ar | Lang::Mey) { isolate_math(&format!("{who} : {right}")) } else { format!("{who} : {right}") };
    let order = r.range(0, choices.len() as i64 - 1) as usize;
    choices.swap(0, order);
    Ok(crate::quiz::Quiz { worked: w, choices, right: order })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> String {
        s.replace(['\u{2066}', '\u{2069}'], "")
    }

    #[test]
    fn awl_from_the_textbook() {
        // Husband 1/2, mother 1/6, two full sisters 2/3, maternal siblings 1/3: ʿawl from 6 to 10.
        let w = heritage("460000 ; الزوج 1/2 ; الأم 1/6 ; الشقيقتان 2/3 ; الإخوة لأم 1/3", Lang::Ar).unwrap();
        let a = plain(&w.answer);
        assert!(a.contains("الزوج 3/10 = 138000 (30 %)"), "{a}");
        assert!(a.contains("الأم 1/10 = 46000 (10 %)"), "{a}");
        assert!(a.contains("الشقيقتان 2/5 = 184000 (40 %)"), "{a}");
        assert!(w.verified);
        assert!(w.steps.iter().any(|s| plain(s).contains("تعول إلى 10")));
    }

    #[test]
    fn rest_and_share() {
        // Wife 1/8, two daughters 2/3, father 1/6 and the rest: base 24, rest 1/24.
        let w = heritage("240000 ; الزوجة 1/8 ; البنتان 2/3 ; الأب 1/6 ; الأب (تعصيبا) rest", Lang::Fr).unwrap();
        assert!(w.answer.contains("الزوجة 1/8 = 30000"), "{}", w.answer);
        assert!(w.answer.contains("الأب (تعصيبا) 1/24 = 10000"), "{}", w.answer);
        assert!(w.steps.iter().any(|s| s.contains("24")));
        assert!(w.verified);
    }

    #[test]
    fn words_of_the_student() {
        let (w, cmd) = answer("توفي عن زوجة وبنتين وأب وترك 240000 أوقية. فروض المسألة: ثمن للزوجة لوجود الفرع الوارث و2/3 للبنتين و1/6 للأب مع الباقي للأب تعصيبا", Lang::Ar).unwrap();
        assert_eq!(cmd, "heritage 240000 ; الزوجة 1/8 ; البنتين 2/3 ; الأب 1/6 ; الأب (تعصيبا) rest");
        assert!(plain(&w.answer).contains("الأب (تعصيبا) 1/24 = 10000"));
        let (_, cmd) = answer("توفيت عن زوج وأختين شقيقتين. الفروض: النصف للزوج و الثلثان للشقيقتين", Lang::Ar).unwrap();
        assert_eq!(cmd, "heritage الزوج 1/2 ; الشقيقتين 2/3");
        assert!(answer("احسب 1/2 + 1/3", Lang::Ar).is_none());
        let (_, cmd) = answer("Une femme laisse son mari, deux sœurs et 140000 UM en héritage. Parts : 1/2 pour le mari, 1/3 pour la mère et le reste au frère.", Lang::Fr).unwrap();
        assert_eq!(cmd, "heritage 140000 ; le mari 1/2 ; la mère 1/3 ; le frère rest");
        let (_, cmd) = answer("Share an estate of 60000: 1/4 to the wife, 2/3 to the two daughters, the rest to the brother", Lang::En).unwrap();
        assert_eq!(cmd, "heritage 60000 ; the wife 1/4 ; the two daughters 2/3 ; the brother rest");
    }

    #[test]
    fn estate_numbers() {
        assert_eq!(estate("مبلغ 6 000 000 أوقية و 1/6"), Some(6_000_000));
        assert_eq!(estate("ترك 460000 و 3/2"), Some(460000));
    }

    #[test]
    fn quizzes() {
        for seed in 0..40 {
            for lang in [Lang::Ar, Lang::Fr, Lang::En] {
                let q = quiz(seed, lang).unwrap();
                assert!(q.choices.len() >= 3, "{seed}: {:?}", q.choices);
                assert!(plain(&q.worked.answer).ends_with(&q.choices[q.right]), "{seed}: {} {:?}", q.worked.answer, q.choices);
                assert!(q.worked.verified);
            }
        }
    }
}
