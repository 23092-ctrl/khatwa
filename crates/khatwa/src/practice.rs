//! Targeted practice: a fresh exercise for the misconception a student just showed, drawn from
//! the same templates as the training data (so every exercise is one the engine can check).

use crate::datagen::{Rng, TEMPLATES};
use crate::labels::Label;
use crate::line::{Line, classify};

#[derive(Clone, Debug, PartialEq)]
pub struct Exercise {
    /// "solve", "simplify" or "differentiate".
    pub task: &'static str,
    /// The first line the student starts from.
    pub line: String,
    pub label: Label,
}

/// An exercise that exercises `label`. Mistakes without templates of their own (calculation
/// slips, unknown mistakes) get a linear equation.
pub fn practice(label: Label, seed: u64) -> Option<Exercise> {
    let want = match label {
        Label::ArithSlip | Label::Other => Label::SignMove,
        l => l,
    };
    let pool: Vec<_> = TEMPLATES.iter().filter(|t| t.label == want).collect();
    let mut r = Rng::new(seed);
    for _ in 0..20 {
        let t = pool[(r.next() % pool.len() as u64) as usize];
        let Some((before, _, _)) = (t.make)(&mut r) else { continue };
        let task = match classify(&before) {
            Line::Equation { .. } => "solve",
            Line::FunDef { .. } => "differentiate",
            Line::Expr { .. } => "simplify",
            _ => continue,
        };
        return Some(Exercise { task, line: before, label });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::ALL;

    #[test]
    fn practice_every_label_gets_a_checkable_exercise() {
        for l in ALL {
            for seed in 0..5 {
                let e = practice(l, seed).unwrap_or_else(|| panic!("{l:?}"));
                assert!(!matches!(classify(&e.line), Line::Unreadable { .. }), "{e:?}");
            }
        }
        assert_eq!(practice(Label::ChainRule, 1).unwrap().task, "differentiate");
        assert_eq!(practice(Label::SignMove, 1).unwrap().task, "solve");
        assert_ne!(practice(Label::DistribFirst, 1), practice(Label::DistribFirst, 2));
    }
}
