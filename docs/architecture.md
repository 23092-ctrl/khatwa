# KHATWA architecture

```
 student's lines (browser)
        │
        ▼
 ┌──────────────────────────── web/ (static, offline PWA) ─────────────────────────────┐
 │ app.js: editor, KaTeX previews (tex.js), hint card, practice, progress (IndexedDB)   │
 │ engine.js: loads khatwa.wasm + model/khatwa.mbai, restarts the instance on a trap    │
 └───────────────────────────────┬──────────────────────────────────────────────────────┘
                                 │ C ABI, text in, JSON out (crates/web)
                                 ▼
 ┌──────────────────────────── crates/khatwa (new for KHATWA) ──────────────────────────┐
 │ line.rs      typed text → normalized line: equation, = continuation, f(x)=, f'(x)=    │
 │ check.rs     step verdict: valid / invalid / warning (lost, gained) / can't check     │
 │ analyze.rs   first wrong step, carried steps, later mistakes, final answer, correction│
 │ syntax.rs    the line exactly as written (no simplification)                          │
 │ diagnose.rs  12 buggy rules replayed on the line before, compared by the engine       │
 │ mistake.rs   the model's second opinion (only if no replay matches, ≥ 0.95)           │
 │ hints.rs     3 hint levels × 13 labels × EN/FR/AR (lang/*.txt)                        │
 │ practice.rs  a new exercise for a misconception, from the engine-checked templates    │
 │ datagen.rs   training data: templates × mistakes, each checked by the engine          │
 └───────────────┬───────────────────────────────────────────┬──────────────────────────┘
                 ▼                                           ▼
 ┌──── crates/mathe (from MajorBacAI) ────┐   ┌──── crates/tutor (from MajorBacAI) ────┐
 │ exact rationals, parse, expand, solve  │   │ int8 GPT inference, BPE tokenizer,     │
 │ (degree ≤ 3, ℝ and ℂ), derive, print   │   │ no dependencies                        │
 └────────────────────────────────────────┘   └────────────────────────────────────────┘
```

## Who decides what

| Question | Decided by | Never by |
|---|---|---|
| Is this step right? | `check.rs`, with the exact engine | the model |
| Which mistake is it? | `diagnose.rs` (proved by replay), else `mistake.rs` (labelled "Likely") | a guess shown as fact |
| What should the student see next? | `hints.rs`, levels 1 to 3; the correction only after 3 tries or on request | — |

## Step verdicts (`check.rs`)

| Lines | Valid when |
|---|---|
| expression → `= expression` | exact polynomial equality, else equal at 9 real probe points (non-real values skipped) |
| equation → equation | same multiple of each other, or the same solution set. Polynomials: exact roots over ℂ. Others: a numeric root scan on [−50, 50], extended geometrically to ±10⁴, with roots cross-checked between the two lines |
| a change of solutions | a warning only if, for polynomials, the step divided or multiplied by an expression in x; otherwise a mistake |
| domain | a valid step whose new solutions make the old line undefined is a "gains solutions" warning |
| `f(x) = …` → `f'(x) = …` | central differences at up to 14 probe points |
| `x = a or x = b`, `S = {…}`, `x = ±a`, `S = ∅` | the given values against the solutions of the equation before |
| unreadable, or nothing to decide | "can't check": never "wrong" |

## Diagnosis (`diagnose.rs`)

The engine simplifies as it reads (`x³·x⁴` becomes `x⁷`), which would erase the mistake. So
each line is parsed again by `syntax.rs`, which keeps brackets and structure. A rule rewrites
one node the wrong way (e.g. `k(a + b)` → `ka + b`), and the engine checks whether the result
equals the student's line.

For equations:
- sign errors are searched over every way of moving terms across `=`, memoized by the set of
  wrongly moved terms;
- when several rules reproduce the line, the shape closest to what the student wrote wins.

## Model (`training/`, `mistake.rs`)

- **Architecture:** MajorBacAI's small GPT (4 layers, d = 192, 1.8M parameters), int8 export
  (1.9 MB).
- **Input:** `before ⟶ student line | engine correction`. Output: one of 13 label tokens.
- **Training data:** 176,000 engine-checked mistakes from `datagen.rs`. Templates whose name
  ends in `_h` are held out for testing.
- **Evaluation:** `training/eval_mc.py`, through the shipped Rust code. It reports accuracy,
  precision, recall, F1, macro-F1 and calibration in `docs/eval.md`.

## Offline

`web/sw.js` caches every file the app needs (HTML, JS, CSS, WASM, model, KaTeX and its fonts)
at install, then answers network-first with the cache as fallback. Tested by cutting the
network in Chromium, reloading and checking a solution (`docs/video/record.mjs`, scene 08).

## Decisions

| Decision | Why |
|---|---|
| Correctness by the engine only | A model judging steps can be confidently wrong; a wrong ✓ teaches a wrong method |
| Buggy rules + model, not model alone | The model alone: 68% on the blind set, and overconfident on unfamiliar shapes (ECE 0.53) |
| Zero-dependency Rust → WASM | Small (450 KB), fast, works offline, same code in tests and in the browser |
| No missing solutions revealed | Saying which value is missing would give the answer away |
| Local history only (IndexedDB) | No account, no server, nothing about a student leaves the device |
