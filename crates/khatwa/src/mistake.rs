//! Names the misconception behind a step the engine has already proved wrong.
//! The model never decides whether a step is right: it only explains a wrong one.

use crate::analyze::analyze;
use crate::labels::{ALL, Label};
use crate::line::normalize;
use tutor::{BOS, Model, SEP, State};

/// Below this confidence KHATWA says it is not sure what the mistake is (value from docs/eval.md).
pub const ABSTAIN: f32 = 0.95;

/// The same prompt the model was trained on: `before ⟶ after | fix`, where `fix` is the
/// engine's correction of `after`. The misconception is in the difference between the two.
pub fn prompt(before: &str, after: &str) -> String {
    let fix = analyze(&[before, after]).correction.unwrap_or_default();
    format!("{} ⟶ {} | {}", normalize(before), normalize(after), normalize(&fix))
}

/// The most likely misconception and its probability among the 13 labels.
pub fn classify_mistake(m: &Model, before: &str, after: &str) -> (Label, f32) {
    let ids: Vec<u32> = std::iter::once(BOS).chain(m.tokenizer.encode(&prompt(before, after))).chain([SEP]).collect();
    let label_ids: Option<Vec<u32>> = ALL.iter().map(|l| m.tokenizer.id_of(&format!("<{}>", l.code()))).collect();
    let Some(label_ids) = label_ids else { return (Label::Other, 0.0) };
    if ids.len() + 1 > m.cfg.ctx {
        return (Label::Other, 0.0);
    }
    let mut st = State::new(m);
    for &t in &ids {
        m.step(&mut st, t);
    }
    let logits = m.logits(&st);
    let z: Vec<f32> = label_ids.iter().map(|&i| logits[i as usize]).collect();
    let max = z.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let e: Vec<f32> = z.iter().map(|v| (v - max).exp()).collect();
    let sum: f32 = e.iter().sum();
    let (best, p) = e.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, v)| (i, v / sum)).unwrap_or((0, 0.0));
    (ALL[best], p)
}

/// The label shown to the student: `Other` when the model is unsure.
pub fn shown(label: Label, confidence: f32) -> Label {
    if confidence < ABSTAIN { Label::Other } else { label }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Option<Model> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/model/khatwa.mbai");
        std::fs::read(path).ok().and_then(|b| Model::load(&b).ok())
    }

    #[test]
    fn mistake_prompt_is_normalized() {
        assert_eq!(prompt("3(x − 2) = 10", "3x − 2 = 10"), "3(x-2)=10 ⟶ 3x-2=10 | 3x-6=10");
    }

    #[test]
    fn mistake_names_distribution() {
        let Some(m) = model() else { panic!("web/model/khatwa.mbai missing: train and export first") };
        let (l, p) = classify_mistake(&m, "3(x-2)=10", "3x-2=10");
        assert_eq!(l, Label::DistribFirst, "p = {p}");
    }

    #[test]
    fn mistake_heldout_sample_accuracy() {
        let Some(m) = model() else { panic!("model missing") };
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/heldout.jsonl");
        let Ok(text) = std::fs::read_to_string(path) else { return };
        let field = |line: &str, k: &str| -> String {
            let key = format!("\"{k}\":\"");
            let s = &line[line.find(&key).unwrap() + key.len()..];
            s[..s.find('"').unwrap()].to_string()
        };
        let rows: Vec<&str> = text.lines().step_by(261).take(20).collect();
        let ok = rows
            .iter()
            .filter(|l| classify_mistake(&m, &field(l, "before"), &field(l, "after")).0.code() == field(l, "label"))
            .count();
        // The held-out shapes are deliberately unlike the training ones: docs/eval.md has the
        // measured rate. This guards against a broken export, not a quality bar.
        assert!(ok >= 3, "{ok}/20");
    }
}
