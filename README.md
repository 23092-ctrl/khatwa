# KHATWA (خطوة, "step")

**AI that checks the reasoning, not just the answer.** A student types a worked math solution
line by line, as in their notebook. KHATWA finds the **first wrong step**, names the **mistake
behind it**, and gives a **hint instead of the answer**. It runs entirely in the browser and
works offline, in English, French and Arabic.

**Try it:** https://23092-ctrl.github.io/khatwa/ (pick an example, press *Check my steps*).

```
1  3(x − 2) = 10      •  starting point
2  3x − 2 = 10        ✗  first mistake
3  3x = 12            ↳  correct from line 2
4  x = 4              ↳  correct from line 2

Distributing only to the first term            VERIFIED
Replaying this mistake on line 1 gives exactly your line.
1. Check how you multiplied the number in front of the bracket: it multiplies every term inside.
2. You multiplied 3 by the first term. What do you get when you multiply 3 by (−2)?
3. Example: 4(y + 5) = 4y + 20. The 4 multiplies both y and 5.
```

## The problem

Most tools, AI or not, check the final answer or show a full solution. A student learns most
from finding their **own first mistake**, which teachers find one notebook at a time. A chatbot
can explain, but it can also be confidently wrong, and an answer handed over teaches little.

KHATWA is built for secondary students working alone on bac-level exercises: linear and
quadratic equations, expressions, and derivatives. It is designed for places where data is
expensive: after the first visit it needs no connection.

## How it works

Three layers, each with one job:

1. **An exact math engine decides right or wrong.** Each line is compared with the line before:
   - expressions: equal;
   - equations: the same solutions. Polynomial equations are compared over ℂ, and a step may
     lose or gain solutions only when it divides or multiplies by an expression in x; such a
     step gets a warning, not a ✗;
   - derivatives: correct.

   The first line that fails is the first mistake. Every later line is checked against the line
   before it, so a student whose method was right after one slip sees "correct from line 2".
   Nothing here is guessed.

2. **Verified diagnosis: replaying known mistakes.** KHATWA knows twelve common misconceptions:

   | | |
   |---|---|
   | Distributing to the first term only | Sign of a term moved across = |
   | Dividing only part of a side | (a + b)² = a² + b² |
   | √(a + b) = √a + √b | Adding numerators and denominators |
   | Exponent rules | Cancelling a term instead of a factor |
   | Chain rule forgotten | (uv)′ = u′v′ |
   | Basic derivative rules | Calculation slip |

   For each one, it **replays the mistake** on the line before, using the line as written. If
   a replay gives exactly the student's line (checked by the engine), the diagnosis is shown as
   **Verified**. This is the "buggy rules" idea from intelligent tutoring research, carried out
   with an exact engine.

3. **Our own small model, as a second opinion.**
   - When no replay matches, a 1.8M-parameter transformer trained by us suggests a **Likely**
     mistake. It speaks only at ≥ 95% confidence, and the label says it is a guess.
   - Otherwise KHATWA names nothing and gives a general hint: *"put x = 1 into both lines: do
     they give the same result?"*

**Responsible use, by design:**
- The model never decides whether a step is right or wrong; the engine does.
- A named mistake is either proved (Verified) or marked as a guess (Likely).
- The corrected line is shown only after three tries, or when the student insists.
- Unreadable lines are "can't check", never "wrong".

## Results

Measured by `training/eval_mc.py` through the same Rust code the web app runs (full tables in
[docs/eval.md](docs/eval.md)). Every step in these sets is one the engine has proved wrong; the
question is whether KHATWA names the right mistake.

| Test set | Steps | Named | Correct when named |
|---|---|---|---|
| **Blind set**, written before measuring; the rules were not tuned on it | 40 | 37 (92%) | **100%** (36 Verified, 1 Likely) |
| First hand-written set, seen while writing the rules | 66 | 62 (94%) | 94% |
| Engine-generated steps, in shapes the model never saw | 5,200 | 85% | 82% |

On the blind set, the model alone would have been right 68% of the time. Replaying mistakes is
what makes the diagnosis reliable; the model adds coverage at the edges.

**Our model on its own:**
- architecture: MajorBacAI's small GPT, 4 layers, d = 192, 1.8M parameters, int8 export,
  1.9 MB on disk;
- training: 176,000 engine-checked mistakes, on CPU;
- input: the line before, the student's line, and the engine's correction of it;
- scores: 89.6% on its validation split, 27% on step shapes it never saw. We report this
  because it is why the model is only a second opinion.

**The engine also checks the data.** The hand-written sets found two real engine bugs, both
fixed with tests:
- `(x − 4)² = 0 → x² − 16 = 0` was accepted as a step that only "adds a solution";
- polynomial equations with no real root all looked equivalent until they were compared over ℂ.

## Build and run

Requirements: Rust 1.85+ (edition 2024) with the `wasm32-unknown-unknown` target, and Node 18+
(for the smoke test). Python 3 and PyTorch (CPU) are needed only to retrain the model.

```bash
cargo test --workspace                 # engine, step checking, diagnosis, hints: 74 tests
./scripts/build-web.sh                 # → web/khatwa.wasm
node scripts/wasm-smoke.mjs            # analyzes the demo, survives an engine abort
python3 -m http.server -d web 8000     # open http://localhost:8000
```

To retrain, generate the data and train on CPU (about 45 minutes), then evaluate:

```bash
cargo run --release -p khatwa --bin datagen -- --seed 1 --count 22000 --out data/train.jsonl
cargo run --release -p khatwa --bin datagen -- --seed 9 --count 5200 --heldout --out data/heldout.jsonl
cd training && python3 train_mc.py --data ../data/train.jsonl --steps 2500
python3 train_mc.py --export ckpt_mc.pt --out ../web/model/khatwa.mbai
cargo build --release -p khatwa --example predict && python3 eval_mc.py
```

## Layout

| Path | What it is |
|---|---|
| `crates/mathe` | Exact math engine (parse, expand, solve, differentiate), from MajorBacAI |
| `crates/tutor` | int8 transformer inference in Rust, no dependencies, from MajorBacAI |
| `crates/khatwa/src/line.rs` | What students type (`²`, `×`, `−`, `2,5`, `f'(x)`) → normalized lines |
| `crates/khatwa/src/check.rs` | Step verdicts: equations, expressions, derivatives |
| `crates/khatwa/src/analyze.rs` | First wrong step, carried steps, final answer, corrected line |
| `crates/khatwa/src/syntax.rs` | A line exactly as written, without simplification |
| `crates/khatwa/src/diagnose.rs` | Verified diagnosis: the twelve buggy rules |
| `crates/khatwa/src/mistake.rs` | The model's second opinion |
| `crates/khatwa/src/hints.rs`, `lang/` | Hints at three levels, in EN, FR and AR |
| `crates/khatwa/src/datagen.rs` | Training data: templates, each mistake checked by the engine |
| `crates/web` | WebAssembly API (C ABI, JSON out) |
| `web/` | The app: HTML, CSS, JS, service worker for offline use |
| `training/` | Model training, evaluation, hand-written and blind test sets |

## Related work

- **Buggy rules (mal-rules)** come from intelligent tutoring research: BUGGY and DEBUGGY for
  subtraction in the 1970s–80s, and model-tracing tutors since. KHATWA's contribution is to run
  them through an **exact engine** that proves each replay, next to a trained model that gives a
  labelled second opinion, all **offline in the browser**.
- **Step checkers** such as CheckMySteps, and **LLM-based mistake finders**, also look for the
  first wrong step. An LLM judging a step can itself be wrong; in KHATWA, correctness is never
  left to a model.
- **Misstep**, another SLAY HACKS 2026 entry, also finds the first step that changes the
  solutions and applies mal-rules. KHATWA was designed independently. It differs in:
  - its own trained model, with Verified/Likely labelling;
  - an exact engine that also covers expressions and derivatives;
  - offline WebAssembly;
  - English, French and Arabic;
  - three-level hints that hold back the answer;
  - the steps after a mistake marked as correct from it;
  - a blind evaluation.

## Limits

- Typed input only (no photo or handwriting). One unknown, `x`.
- Topics: equations of degree ≤ 3, expressions, derivatives. No limits, integrals or systems.
- The test sets are small and written by us, not collected from students.
- The model's training data is synthetic: generated from templates and checked by the engine.
- "Likely" guesses are rare, and on unfamiliar shapes they are often wrong (42% correct on the
  generated held-out set). They are labelled as guesses for that reason.

## Credits

- The math engine and the model runtime come from my earlier project
  [MajorBacAI](https://github.com/23092-ctrl/major_bac_AI), an offline bac tutor. KHATWA adds
  step checking, the diagnosis, the misconception model, the hints and the web app.
- Code written with Claude Code (Anthropic), directed, reviewed and tested by me.
- No textbook or past-exam content is used as data.

MIT licence.
