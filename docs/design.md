# KHATWA: design

*KHATWA (خطوة, "step"). AI that checks the reasoning, not just the answer.*
SLAY HACKS 2026 entry. Deadline Dec 25 2026, 22:00 UTC. Written Dec 16.

## 1. Intent

A student types their worked solution line by line, the way they write it in their notebook.
KHATWA then:

- finds the **first step that is wrong**;
- says **what kind of mistake** it is (for example, distributing only to the first term);
- gives a **hint, not the answer**, and waits for the student to fix that line;
- tells the student which **later steps were done correctly**, starting from the wrong one.

Why: most tutoring tools, AI or not, check the final answer or give the full solution. A
student learns most from finding their own first mistake. Teachers do this by hand, one
notebook at a time.

Why for SLAY:
- it is a new product, not MajorBacAI entered twice;
- the AI is real and trained by us;
- the listed judge is an educator;
- it reuses a finished, tested engine, so 9 days is enough.

Who it is for: secondary students (bac level, first), working alone on exercises. Teachers
are a secondary audience (a stretch goal).

## 2. Goals, non-goals, anti-goals

**Goals (must ship):**
1. Check a typed solution of 2–10 lines and find the first invalid step. Topics:
   - linear and quadratic equations in one unknown;
   - simplifying and expanding expressions;
   - derivatives.
2. Name the misconception behind that step with our own trained model, and say how confident
   it is.
3. Hints at three levels:
   - name the rule;
   - ask a targeted question;
   - show a micro-example with *different* numbers.

   The corrected line appears only after 3 tries, or when the student asks for it.
4. Mark the steps after an error that are consistent with the line before them (error carried
   forward).
5. French, English and Arabic interface and hints. Arabic is right-to-left; formulas stay
   left-to-right.
6. Runs entirely in the browser and works offline after the first visit. Public live link.
7. An honest evaluation in the README: held-out accuracy, a confusion matrix, abstention
   rate, and results on a small set of hand-written realistic mistakes.

**Non-goals (for this deadline):**
- photo or handwriting input;
- accounts, a server, synchronisation;
- topics beyond the list above, such as limits, integrals and systems; and the teacher class
  view (stretch goal only, if time remains);
- an Android app.

**Anti-goals (failure even if it "works"):**
- **marking a wrong step as correct.** The engine's verdict decides validity; the model only
  names the mistake;
- **giving away the solution** before the student tries, or before they ask;
- **inventing a misconception** when the model isn't sure. Below the threshold, it says "this
  step changes the value" and gives a generic, engine-backed hint;
- numbers in the video or README that were not measured;
- using IPN textbooks or bac past papers as data; generating Hassaniya text.

## 3. Constraints

- 9 days, one developer plus Claude Code. CPU only (i5-1135G7); no GPU.
- The engine is MajorBacAI's `mathe` crate (Rust, zero dependencies). The model inference
  comes from its `tutor` crate (an int8 transformer, zero dependencies).
- **The MajorBacAI repo is not changed** until Ryze judging ends; its version must stay
  intact. KHATWA is a new public repo (MIT) with a copy of the two crates, and it credits
  MajorBacAI.
- To build for the browser, the WebAssembly standard library must be installed. On Arch:
  `sudo pacman -S rust-wasm`. The user runs this, since it needs sudo.
- Training needs a CPU-only PyTorch install in a venv.
- SLAY's rubric differs between the page (30/30/20/20) and the rules (25/25/20/15/15). Build
  to satisfy both.

## 4. Approaches considered (for where the AI is)

| | Approach | Trade-off | Decision |
|---|---|---|---|
| A | **Own misconception model.** The engine generates correct steps, mutates them with known misconceptions (each checked wrong by the engine), and a small transformer learns to name the misconception | Real AI, offline, trained by us. Data is synthetic: we must say so and test on hand-written mistakes | **Chosen by the user** |
| B | A cloud LLM writes the hints | Little work; needs internet, may leak the answer, unverified | Rejected |
| C | Rules only | Simplest; weak on the AI criteria | Rejected |

## 5. How it works

### 5.1 Step checking (engine, deterministic)

Each line is parsed as one of three kinds:
- an **equation** (`3x - 6 = 10`);
- an **expression** (`= 3x - 6`, continuing the previous one);
- a **derivative statement** (`f'(x) = …`).

Between line k and line k+1:

| Kind | Valid when |
|---|---|
| Expression → expression | `expand(a − b) = 0`. Otherwise, equal at random complex points (for ln, exp, sqrt) |
| Equation → equation | Same solution set (the engine's `solve` on both). If the set only grew or shrank, for example after squaring or dividing by x, the verdict is **"valid with a warning"**, not "wrong". *(Builder's call)* If `solve` fails on either side, fall back to checking that (L₁ − R₁) / (L₂ − R₂) is a non-zero constant at random points; if that is inconclusive, "can't check", never "wrong" |
| `f'(x) = …` | `check_derivative` |
| Final `x = …` | Substitution into the original equation (`check_roots`) |
| A line the engine can't parse | "I can't read this line." It is never counted as wrong |

The first line whose check fails is the **first wrong step**. Every later line is checked
against the line just before it, to mark error carried forward.

### 5.2 Misconception model (AI, trained)

**Classes (about 12):**
- distributing to the first term only;
- sign error when moving a term to the other side;
- dividing only one term;
- (a+b)² = a² + b²;
- √(a+b) = √a + √b;
- adding fractions numerator + numerator, denominator + denominator;
- exponent rules;
- cancelling a term instead of a factor;
- derivative: missing chain rule;
- derivative: wrong product rule;
- derivative: ln, exp or power rule;
- arithmetic slip;
- **other** (abstain).

**Data:**
- a generator produces correct step pairs from templates, with random coefficients;
- each misconception operator mutates the *after* line;
- the engine confirms the mutated pair is invalid. If a mutation is accidentally still
  valid, it is dropped;
- about 100–200k labelled pairs.

**Splits:**
- train, and a held-out split by **template**, not just by numbers, so the test uses step
  shapes the model has never seen;
- plus a hand-written set of about 60 realistic student mistakes, written by us; never IPN or
  past-paper material.

**Model:**
- the same small decoder as MajorBacAI (own BPE, int8 export). A prompt `before ⟶ after ⟹`
  is followed by a single label token;
- target size under 2M parameters and about 2 MB on disk, trained on CPU;
- inference reuses `tutor`'s Rust code, compiled to WASM;
- output: the label plus a softmax confidence. Below a threshold, or for "other", it abstains.

**Where the model is and isn't used:** the model is never asked whether a step is valid. It
only runs on steps the engine has already proved wrong. That is the safety design, and it is
the core of the "responsible AI" argument.

### 5.3 Hints

Templates per misconception and level, in FR, EN and AR:

| Level | Example |
|---|---|
| 1. Name the rule | "Check how you multiplied 3 by the bracket." |
| 2. Targeted question | "What does 3 × (−2) give?" (the operands are taken from the student's own line) |
| 3. Micro-example | "4(y + 5) = 4y + 20: every term in the bracket is multiplied." (different numbers) |
| Corrected line | Only after 3 tries or on request. The engine computes it from the previous valid line |

When the model abstains, the hint is generic and backed by the engine, for example "this
line is not equal to the line before. Try x = 1 in both."

### 5.4 Web app

A static site: HTML, CSS and TypeScript, with no framework unless the builder needs one.
- The Rust code (`mathe` + `tutor`, plus a small `khatwa` crate for the step logic) is
  compiled to `wasm32-unknown-unknown`, exposed through plain `extern "C"` functions with
  JSON strings across the boundary.
- A service worker caches the app, the WASM and the model for offline use.
- Hosted on GitHub Pages.

**Screen:**

```
┌ KHATWA ───────────────────────────── FR | EN | ع ┐
│ Exercise: Solve 3(x − 2) = 10        [examples ▾] │
│                                                   │
│ 1  3(x − 2) = 10                ✓ starting point  │
│ 2  3x − 2 = 10                  ✗ first mistake   │
│ 3  3x = 12                      ↳ correct from 2  │
│ 4  x = 4                        ↳ correct from 2  │
│                                                   │
│ ┌ Line 2 · distribution (confidence 0.94) ──────┐ │
│ │ Check how you multiplied 3 by the bracket.    │ │
│ │ [another hint]  [show me]   ✎ fix line 2      │ │
│ └───────────────────────────────────────────────┘ │
│ ● offline ready                                   │
└───────────────────────────────────────────────────┘
```

- Each line has a live math preview, rendered by the engine's printer or a bundled renderer.
- Built-in example exercises, so the judge can try it in 10 seconds.

## 6. Deliverables for SLAY

- the live link (GitHub Pages);
- a public repo, MIT, with a README: problem, how it works, AI section, evaluation, limits,
  credits;
- a 2–4 min video in the LJ Speech voice;
- screenshots;
- the Devpost text. It discloses the engine reuse from MajorBacAI, the AI-assisted
  development, the synthetic training data, and that MajorBacAI is entered in Ryze Hacks.

## 7. Schedule (Dec 16–25)

| Day | Work |
|---|---|
| Dec 16 | Repo, crates copied, WASM toolchain, step checker for equations and expressions (tests first) |
| Dec 17 | Derivative steps, error carried forward, engine-computed correction |
| Dec 18 | Data generator and misconception operators; engine validation of the mutations |
| Dec 19 | Training on CPU, evaluation, int8 export, Rust inference of the label |
| Dec 20 | Web app: input, checking, hints, three languages |
| Dec 21 | Offline (service worker), GitHub Pages, hand-written mistake set, README numbers |
| Dec 22 | Polish, accessibility, examples; buffer |
| Dec 23 | Video and screenshots |
| Dec 24 | Devpost text, submit. Dec 25 is buffer only |

**Cut order if late:**
1. the teacher view (already a stretch goal);
2. Arabic hints (keep the Arabic interface);
3. derivative misconceptions;
4. level-3 micro-examples.

## 8. Left to the builder

- the exact grammar for which line is which kind, and how to type it (e.g. `^`, `sqrt()`, `²`
  accepted);
- the threshold value (pick it from the held-out set so that a wrong misconception label is
  at most 5%);
- model hyperparameters within the size limit;
- the math rendering choice, as long as it is offline;
- the CSS and visual design: original, not modelled on existing grading products.

## Addendum (Dec 16): verified diagnosis

The misconception model alone was measured at 59–62% on hand-written mistakes and 27–32% on
held-out step shapes: it learned the templates, not the mistakes. With the user's approval, the
diagnosis became hybrid:

1. **Buggy rules, verified by the engine** (`diagnose.rs`). Each misconception is replayed on
   the line before, as written (`syntax.rs`). A replay that gives exactly the student's line
   proves the diagnosis.
2. **The model as a labelled second opinion**, only when no replay matches, at ≥ 0.95
   confidence.

Measured on a blind set written before measuring: 92% of mistakes named, 100% of them correctly
(docs/eval.md).
