# KHATWA (خطوة, "step")

**Understand every step. Discover every mistake. Master your mathematics.**

A student types a worked math solution line by line, as in their notebook. KHATWA finds the
**first wrong step**, recognises the steps that **follow correctly from it**, names the
**mistake behind it**, and gives a **hint instead of the answer**. Then it gives a **new
exercise** on that mistake. It runs entirely in the browser, works **offline**, and speaks
**French, Arabic and English**. It is built for students preparing the Mauritanian
baccalauréat.

**Try it:** https://23092-ctrl.github.io/khatwa/ (pick an example, press *Check my steps*).

```
1  3(x − 2) = 10      •  starting point
2  3x − 2 = 10        ✗  first mistake
3  3x = 12            ↳  correct from line 2
4  x = 4              ↳  correct from line 2

Line 2 is the first step that is not correct.
Lines 3–4 follow correctly from it: they are not additional mistakes.

Distributing only to the first term            VERIFIED
Replaying this mistake on line 1 gives exactly your line.
1. Check how you multiplied the number in front of the bracket: it multiplies every term inside.
2. You multiplied 3 by the first term. What do you get when you multiply 3 by (−2)?
3. Example: 4(y + 5) = 4y + 20. The 4 multiplies both y and 5.
[Practise this mistake]   Bac chapters: C — Généralités sur les fonctions · D — Étude de fonctions
```

## The problem

Most tools, AI or not, check the final answer or show a full solution. A student learns most
from finding their **own first mistake**, which teachers find one notebook at a time. A chatbot
can explain, but it can also be confidently wrong, and a solution handed over teaches little.
In Mauritania, students prepare the bac in French and Arabic, and mobile data is expensive.

## Features

| | |
|---|---|
| **Exact step checking** | Each line against the one before: expressions, equations (linear, quadratic, cubic, with fractions, roots, exp and ln), derivatives |
| **Fair assessment** | The first mistake; the lines that follow correctly from it (not counted as new mistakes); later, independent mistakes; a right final answer reached by wrong reasoning |
| **Lost and gained solutions** | Dividing by x, squaring, or leaving the domain of the line before gives a warning, not a ✗ |
| **Final answer** | `x = 4`, `x = 2 or x = −2` (`ou`, `أو`), `x = ±2`, `S = {2 ; 3}`, `S = ∅`. Says how many solutions are missing, never which |
| **Verified diagnosis** | 12 common mistakes replayed by the exact engine; a match proves the diagnosis |
| **Our own AI model** | 1.8M-parameter transformer, trained by us, runs in the browser; a labelled second opinion |
| **Hints, not answers** | Three levels; the correct line only after 3 tries or when the student insists |
| **Targeted practice** | A new exercise on the misconception just found, checked by the same engine |
| **Learning history** | Recurring mistakes, topics mastered, recent trend. Stored on the device only (IndexedDB) |
| **Bac curriculum** | Each misconception linked to the 7AS chapters of series C and D where it matters |
| **Three languages** | French, Arabic (right to left, formulas kept left to right), English |
| **Offline** | A PWA: after the first visit, no network is needed for anything |

## How it works

Three layers, each with one job ([architecture](docs/architecture.md)):

1. **An exact math engine decides right or wrong.** Every verdict comes from exact arithmetic,
   polynomial algebra over ℂ, and checks at probe points. Nothing is guessed. A line the engine
   cannot read is "can't check", never "wrong".
2. **Verified diagnosis.** The engine simplifies as it reads, which would erase the mistake. So
   KHATWA keeps each line as written, replays known mistakes on the line before, and has the
   engine compare each replay with the student's line. The twelve mistakes:
   - distributing to the first term only;
   - the sign of a term moved across `=`;
   - dividing only part of a side;
   - (a + b)² = a² + b²;
   - √(a + b) = √a + √b;
   - adding numerators and denominators;
   - exponent rules;
   - cancelling a term instead of a factor;
   - a forgotten chain rule;
   - (uv)′ = u′v′;
   - basic derivative rules;
   - a calculation slip.

   This is the "buggy rules" approach of intelligent tutoring research, carried out with an
   exact engine.
3. **Our model as a second opinion.** When no replay matches, the trained model may suggest a
   **Likely** mistake, only at ≥ 95% confidence, and labelled as a guess. Otherwise KHATWA names
   nothing and gives a general hint ("put x = 1 into both lines").

The model never decides whether a step is right or wrong.

## Results

All numbers come from `training/eval_mc.py`, run through the same Rust code as the web app.
Full tables, per-misconception precision, recall and F1, and calibration are in
[docs/eval.md](docs/eval.md). Every step in these sets is one the engine has proved wrong; the
question is whether KHATWA names the right mistake.

| Test set | Steps | Named | Correct when named | Macro-F1 |
|---|---|---|---|---|
| **Blind set**: written before measuring, rules not tuned on it | 40 | 92% | **100%** | 0.90 |
| First hand-written set, seen while writing the rules | 66 | 94% | 94% | — |
| Engine-generated steps, in shapes the model never saw | 5,200 | 85% | 82% | 0.68 |

What the model adds, and doesn't:
- On the blind set, the model alone would have been right 68% of the time (macro-F1 0.68).
- On unfamiliar shapes it is right 27% of the time, and **overconfident**: expected
  calibration error 0.53.
- This is why it only speaks when no replay matches, and why its answers are labelled as
  guesses.

**Tests:** 88 automated tests (`cargo test --workspace`).
- They include `crates/khatwa/tests/regression.rs`: about 70 steps across nine categories
  (linear equations, fractions, quadratics, lost and gained solutions, exponents and logs,
  derivatives, notation, large expressions) and the reference case above.
- The browser checks (offline reload, Arabic layout, phone width) are scripted in
  `docs/video/record.mjs` and were run in Chromium.

| Kind of evidence | Where |
|---|---|
| Unit and regression tests | `cargo test --workspace` |
| Synthetic evaluation (engine-generated) | `data/heldout.jsonl`, created by `datagen --heldout` |
| Hand-written evaluation (by us) | `training/blind.jsonl`, `training/handwritten.jsonl` |
| Real student data | none yet: see Limits |

## Build and run

Requirements: Rust 1.85+ with the `wasm32-unknown-unknown` target, and Node 18+ (for the smoke
test). Python 3 and PyTorch (CPU) are needed only to retrain the model.

```bash
cargo test --workspace                 # engine, checking, diagnosis, hints, practice: 88 tests
./scripts/build-web.sh                 # → web/khatwa.wasm
node scripts/wasm-smoke.mjs            # analyzes the demo, survives an engine abort
python3 -m http.server -d web 8000     # open http://localhost:8000
```

**Offline use:**
1. Open the site once.
2. Wait for "Works offline" at the bottom.
3. Switch to airplane mode: everything still works, including after a reload.

On a phone, "Add to home screen" installs it as an app.

**Retraining and evaluation** (CPU, about 45 minutes):

```bash
cargo run --release -p khatwa --bin datagen -- --seed 1 --count 22000 --out data/train.jsonl
cargo run --release -p khatwa --bin datagen -- --seed 9 --count 5200 --heldout --out data/heldout.jsonl
cd training && python3 train_mc.py --data ../data/train.jsonl --steps 2500
python3 train_mc.py --export ckpt_mc.pt --out ../web/model/khatwa.mbai
cargo build --release -p khatwa --example predict && python3 eval_mc.py
```

**Demo:** [docs/demo-script.md](docs/demo-script.md) is the 3-minute walkthrough.
[docs/video/](docs/video/) has the scripts that recorded the video from the live site.

## Layout

| Path | What it is | Origin |
|---|---|---|
| `crates/mathe` | Exact math engine: parse, expand, solve, differentiate | MajorBacAI |
| `crates/tutor` | int8 transformer inference in Rust, no dependencies | MajorBacAI |
| `crates/khatwa` | Step checking, analysis, diagnosis, model use, hints, practice, data generator | **new** |
| `crates/khatwa/tests/regression.rs` | Regression suite by category | **new** |
| `crates/web` | WebAssembly API (C ABI, JSON out) | **new** |
| `web/` | The app: HTML, CSS, JS, service worker, KaTeX (vendored) | **new** |
| `training/` | Model training, evaluation, hand-written and blind test sets | **new** (model code adapted from MajorBacAI) |
| `docs/` | Architecture, evaluation, demo script, audit | **new** |

## Related work

- **Buggy rules (mal-rules)** come from intelligent tutoring research: BUGGY and DEBUGGY for
  subtraction in the 1970s–80s, and model-tracing tutors since. KHATWA's contribution is to run
  them through an **exact engine** that proves each replay, next to a trained model that gives a
  labelled second opinion, all **offline in the browser**.
- **Step checkers** and **LLM-based mistake finders** also look for the first wrong step. An LLM
  judging a step can itself be wrong; in KHATWA, correctness is never left to a model.

## Limits

- **Input:** typed only (no photo or handwriting). One unknown, `x`.
- **Topics:**
  - equations of degree ≤ 3 (and others solved numerically), expressions, derivatives;
  - not yet: inequalities, systems, limits, integrals, sequences.
- **Curriculum:** only chapter *titles* of series C and D are mapped; series LM and LO are not
  yet. The mapping is ours, not an official one. KHATWA does not award marks, because no
  official marking scheme was available to us.
- **Data:**
  - the test sets are small and written by us, not collected from students;
  - the model's training data is synthetic (generated from templates, checked by the engine);
  - nothing here measures accuracy on real student work yet.
- **Model:** overconfident on step shapes it has not seen (see above).

## Credits

- The math engine and the model runtime come from my earlier project
  [MajorBacAI](https://github.com/23092-ctrl/major_bac_AI), an offline bac tutor. KHATWA adds
  step checking, fair assessment, the diagnosis, the misconception model, hints, practice,
  history and the web app.
- Math typesetting: [KaTeX](https://katex.org) (MIT), bundled in `web/vendor/katex`.
- Code written with Claude Code (Anthropic), directed, reviewed and tested by me.
- No textbook or past-exam content is used as data. Only chapter titles of the 7AS programme
  are used, for the curriculum links.

MIT licence.
