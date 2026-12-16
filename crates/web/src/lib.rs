//! WebAssembly exports for the KHATWA web app. Plain C ABI, text in and JSON out:
//!
//! - `kh_alloc(len) -> ptr`, `kh_free(ptr, len)`: buffers the page writes into;
//! - `kh_load_model(ptr, len) -> 1 | 0`;
//! - `kh_analyze(ptr, len, lang) -> (ptr << 32) | len` of a JSON result. Input: the solution's
//!   lines separated by `\n`. `lang`: 0 English, 1 French, 2 Arabic.
//!
//! An engine panic (a number too large) aborts the instance; the page catches the trap and
//! starts a fresh one.

use khatwa::analyze::analyze;
use khatwa::check::{Verdict, Warn};
use khatwa::diagnose::diagnose;
use khatwa::hints::{hint, name};
use khatwa::labels::Label;
use khatwa::mistake::{ABSTAIN, classify_mistake};
use mathe::Lang;
use std::sync::Mutex;
use tutor::Model;

static MODEL: Mutex<Option<Model>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub extern "C" fn kh_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `len` come from `kh_alloc`, or from a result of `kh_analyze`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kh_free(ptr: *mut u8, len: usize) {
    unsafe { drop(Vec::from_raw_parts(ptr, 0, len.max(1))) };
}

/// # Safety
/// `ptr..ptr+len` is a buffer the page filled with the model file.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kh_load_model(ptr: *const u8, len: usize) -> i32 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    match Model::load(bytes) {
        Ok(m) => {
            *MODEL.lock().unwrap() = Some(m);
            1
        }
        Err(_) => 0,
    }
}

/// # Safety
/// `ptr..ptr+len` is UTF-8 text the page wrote.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kh_analyze(ptr: *const u8, len: usize, lang: u32) -> u64 {
    let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }).into_owned();
    let out = analyze_json(&text, lang).into_bytes().into_boxed_slice();
    let n = out.len();
    let p = Box::into_raw(out) as *mut u8;
    ((p as u64) << 32) | n as u64
}

/// # Safety
/// `ptr..ptr+len` is the UTF-8 code of a misconception (e.g. `distrib_first`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kh_practice(ptr: *const u8, len: usize, seed: u32) -> u64 {
    let code = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }).into_owned();
    let out = practice_json(&code, seed as u64).into_bytes().into_boxed_slice();
    let n = out.len();
    let p = Box::into_raw(out) as *mut u8;
    ((p as u64) << 32) | n as u64
}

/// `{"task":"solve","line":"4(x+5)=8","label":"distrib_first"}`, or `null`.
pub fn practice_json(code: &str, seed: u64) -> String {
    let label = Label::from_code(code).unwrap_or(Label::Other);
    match khatwa::practice::practice(label, seed) {
        Some(e) => format!("{{\"task\":{},\"line\":{},\"label\":{}}}", esc(e.task), esc(&e.line), esc(e.label.code())),
        None => "null".into(),
    }
}

/// `{"distrib_first":"Distributing only to the first term", …}` in language `lang`.
#[unsafe(no_mangle)]
pub extern "C" fn kh_names(lang: u32) -> u64 {
    let lang = lang_of(lang);
    let body: Vec<String> = khatwa::labels::ALL.iter().map(|l| format!("{}:{}", esc(l.code()), esc(name(*l, lang)))).collect();
    let out = format!("{{{}}}", body.join(",")).into_bytes().into_boxed_slice();
    let n = out.len();
    let p = Box::into_raw(out) as *mut u8;
    ((p as u64) << 32) | n as u64
}

fn lang_of(code: u32) -> Lang {
    match code {
        1 => Lang::Fr,
        2 => Lang::Ar,
        _ => Lang::En,
    }
}

fn esc(s: &str) -> String {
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

fn verdict(v: Verdict) -> (&'static str, &'static str) {
    match v {
        Verdict::Valid => ("valid", ""),
        Verdict::ValidWarning(Warn::LostSolutions) => ("warning", "lost"),
        Verdict::ValidWarning(Warn::GainedSolutions) => ("warning", "gained"),
        Verdict::Invalid => ("invalid", ""),
        Verdict::CantCheck => ("cant_check", ""),
        Verdict::Start => ("start", ""),
    }
}

/// The whole result for the page, as JSON.
pub fn analyze_json(text: &str, lang: u32) -> String {
    let lang = lang_of(lang);
    let raw: Vec<&str> = text.split('\n').collect();
    let r = analyze(&raw);
    let lines: Vec<String> = r
        .lines
        .iter()
        .map(|l| {
            let (v, w) = verdict(l.verdict);
            format!("{{\"kind\":{},\"verdict\":{},\"warn\":{},\"carried\":{}}}", esc(l.kind), esc(v), esc(w), l.carried)
        })
        .collect();
    let mut mistake = "null".to_string();
    let mut hints = "[]".to_string();
    if let Some(w) = r.first_wrong {
        let before = (0..w).rev().map(|j| raw[j]).find(|s| !s.trim().is_empty()).unwrap_or("");
        // First the verified replays; the model only when none reproduces the student's line.
        let verified = diagnose(before, raw[w]);
        let (label, conf) = match (&verified, MODEL.lock().unwrap().as_ref()) {
            (Some((l, _)), _) => (*l, 1.0),
            (None, Some(m)) => classify_mistake(m, before, raw[w]),
            (None, None) => (Label::Other, 0.0),
        };
        let abstain = verified.is_none() && (conf < ABSTAIN || label == Label::Other);
        let shown = if abstain { Label::Other } else { label };
        let replay = verified.as_ref().map(|(_, r)| esc(r)).unwrap_or_else(|| "null".into());
        mistake = format!(
            "{{\"label\":{},\"name\":{},\"confidence\":{conf:.3},\"abstain\":{abstain},\"verified\":{},\"replay\":{replay}}}",
            esc(shown.code()),
            esc(name(shown, lang)),
            verified.is_some()
        );
        hints = format!("[{}]", (1..=3).map(|k| esc(&hint(shown, k, lang, before))).collect::<Vec<_>>().join(","));
    }
    let opt = |o: Option<String>| o.map(|s| esc(&s)).unwrap_or_else(|| "null".into());
    let list = |v: &[String]| format!("[{}]", v.iter().map(|x| esc(x)).collect::<Vec<_>>().join(","));
    let fin = r
        .final_check
        .as_ref()
        .map(|f| format!("{{\"correct\":{},\"missing\":{},\"extra\":{}}}", list(&f.correct), list(&f.missing), list(&f.extra)))
        .unwrap_or_else(|| "null".into());
    format!(
        "{{\"lines\":[{}],\"first_wrong\":{},\"later_errors\":[{}],\"final_ok\":{},\"final\":{fin},\"mistake\":{mistake},\"hints\":{hints},\"correction\":{}}}",
        lines.join(","),
        r.first_wrong.map(|w| w.to_string()).unwrap_or_else(|| "null".into()),
        r.later_errors.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","),
        r.final_ok.map(|b| b.to_string()).unwrap_or_else(|| "null".into()),
        opt(r.correction)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_json_shape() {
        let j = analyze_json("3(x-2)=10\n3x-2=10\n3x=12\nx=4", 0);
        assert!(j.starts_with("{\"lines\":["), "{j}");
        assert!(j.contains("\"first_wrong\":1"), "{j}");
        assert!(j.contains("\"final_ok\":false"), "{j}");
        assert!(j.contains("\"later_errors\":[]") && j.contains("\"extra\":[\"4\"]") && j.contains("\"missing\":[\"16/3\"]"), "{j}");
        assert!(j.contains("\"correction\":\"3x - 6 = 10\""), "{j}");
        // Proved by replaying the misconception, with no model loaded.
        assert!(j.contains("\"verified\":true") && j.contains("\"label\":\"distrib_first\""), "{j}");
    }

    #[test]
    fn web_json_escapes() {
        assert_eq!(esc("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
    }
}

#[cfg(test)]
mod unknown {
    #[test]
    fn web_json_abstains_without_replay_or_model() {
        let j = super::analyze_json("x^2=9\nx=9", 0);
        assert!(j.contains("\"abstain\":true") && j.contains("\"verified\":false"), "{j}");
    }
}

#[cfg(test)]
mod practice_api {
    #[test]
    fn web_practice_json() {
        let j = super::practice_json("chain_rule", 3);
        assert!(j.contains("\"task\":\"differentiate\"") && j.contains("\"line\":\"f(x)="), "{j}");
    }
}
