# KHATWA: technical audit (Dec 16, 2026)

What is verified, with the command or file that shows it, and what is not.

## Scorecard

| Area | Status | Evidence |
|---|---|---|
| Mathematical correctness of step verdicts | **Verified** for the supported topics | `cargo test --workspace` (88 tests); `crates/khatwa/tests/regression.rs` (~70 steps, 9 categories) |
| Error carried forward | **Verified** | `regression_mandatory_acceptance_case`, `analyze_wrong_distribution`, `analyze_independent_later_mistakes` |
| Domain and lost/gained solutions | **Verified** for the listed cases | `regression_lost_and_gained_solutions`, `check_equations` |
| Final-answer analysis | **Verified** | `analyze_final_answer_forms` |
| AI misconception diagnosis | **Verified on our test sets; partial in general** | `training/eval_mc.py` → `docs/eval.md`. Blind set: 92% named, 100% correct. The model alone is weak and overconfident on unseen shapes (ECE 0.53) |
| Offline operation | **Verified** in Chromium, network cut, page reloaded | `docs/video/record.mjs`, scene `s08`; `web/sw.js` |
| WebAssembly engine resilience | **Verified** | `node scripts/wasm-smoke.mjs` (survives an engine abort) |
| Speed on long equations | **Verified** (< 0.4 s in WASM on the worst cases measured) | `diagnose_long_non_polynomial_equation_is_fast`, `regression_large_expression_is_checked_quickly` |
| French and Arabic | **Verified** (interface, hints, right-to-left layout, formula direction) | screenshots from `record.mjs` scenes `s03`–`s07`; `hints_every_label_level_language_exists` |
| Learning history (IndexedDB) | **Verified**: persists across reloads | browser check (history shown after reload) |
| Bac curriculum coverage | **Partial** | Chapter titles of series C and D only (`web/curriculum.json`); LM/LO not mapped; no official marking scheme |
| Real-student accuracy | **Missing** | No student data collected yet |
| Low-end Android performance | **Unverified** | Tested on a laptop (Chromium) and at phone width; not on a real low-end device |
| PWA installation | **Unverified** on a phone | Manifest and service worker present; offline verified in desktop Chromium |
| Competition eligibility | **Unverified by us** | Depends on the entrant (students only, age of majority). The deadline on the Devpost page (Dec 25, 22:00 UTC) differs from the rules text (Dec 7); the page was used |
| Reproducibility | **Verified** | Every number in README and eval.md comes from `eval_mc.py`; data from `datagen`; model from `train_mc.py` (commands in README) |

## Known limitations

- **Supported:** linear, quadratic and cubic equations (others numerically), expressions and
  derivatives.
- **Not supported:** inequalities, systems, limits, integrals and sequences. Steps there get
  "can't check", never a wrong verdict.
- **Numeric parts** use probe points and a root scan on ±10⁴. A root beyond that, or an
  identity true only at the probe points, could be missed. No such case is known in bac-level
  exercises.
- **Model:** trained on synthetic data, and overconfident on unfamiliar shapes. It is used
  only as a labelled second opinion, at ≥ 0.95 confidence.
- **Hand-written test sets** are small (40 and 66 steps) and written by the authors.
- **One unknown (`x`); typed input only.**

## Provenance

- `crates/mathe` and `crates/tutor` come from MajorBacAI (same author).
- Everything else in the repository is new for KHATWA.
- KaTeX is vendored under its MIT licence.
- No textbook, past-exam content or student data is in the repository.
