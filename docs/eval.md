# KHATWA diagnosis: evaluation

Measured by `training/eval_mc.py` through the same Rust code the web app runs. Every sample is
a step the exact engine has already proved wrong; this measures only how the mistake is named.

- **Verified**: a known misconception, replayed on the line before, gives exactly the student's
  line (checked by the engine). Shown as "Verified".
- **Likely**: no replay matches; the trained model's guess, shown only when its confidence is at
  least 0.9, and labelled as a guess.
- Otherwise KHATWA names nothing and gives a general hint.

| Test set | Steps | Verified | Verified correct | Likely | Likely correct | Named (any) | Named correct | Model alone, top-1 |
|---|---|---|---|---|---|---|---|---|
| Blind hand-written set (written before measuring, rules not tuned on it) | 40 | 36 (90%) | 100% | 1 | 100% | 92% | 100% | 68% |
| First hand-written set (seen while writing the rules) | 66 | 58 (88%) | 95% | 4 | 75% | 94% | 94% | 62% |
| Engine-generated, held-out step shapes | 5200 | 4120 (79%) | 85% | 298 | 42% | 85% | 82% | 27% |

## Blind set, per misconception (shown label correct / steps)

| Misconception | Correct / total |
|---|---|
| distrib_first | 3 / 4 |
| sign_move | 4 / 4 |
| divide_one_term | 3 / 3 |
| square_sum | 3 / 3 |
| sqrt_sum | 3 / 3 |
| frac_add | 3 / 3 |
| exponent | 3 / 3 |
| cancel_term | 3 / 3 |
| chain_rule | 4 / 4 |
| product_rule | 3 / 3 |
| basic_deriv | 3 / 3 |
| arith_slip | 2 / 3 |
| other | 0 / 1 |

`other` steps should get no name: a correct result for them is to abstain, so they count 0 here.

## Precision, recall and F1

Per misconception, on the blind set and on the engine-generated held-out set. "KHATWA" is what
the app shows (verified replay, else a confident model guess, else nothing); "model" is the
model's top answer alone. Macro-F1 averages the labels present in the set.

**Blind set**: macro-F1 KHATWA 0.90, model alone 0.68

| Misconception | Steps | KHATWA precision | KHATWA recall | KHATWA F1 | Model F1 |
|---|---|---|---|---|---|
| distrib_first | 4 | 1.00 | 0.75 | 0.86 | 0.40 |
| sign_move | 4 | 1.00 | 1.00 | 1.00 | 0.75 |
| divide_one_term | 3 | 1.00 | 1.00 | 1.00 | 0.80 |
| square_sum | 3 | 1.00 | 1.00 | 1.00 | 0.80 |
| sqrt_sum | 3 | 1.00 | 1.00 | 1.00 | 1.00 |
| frac_add | 3 | 1.00 | 1.00 | 1.00 | 0.80 |
| exponent | 3 | 1.00 | 1.00 | 1.00 | 0.86 |
| cancel_term | 3 | 1.00 | 1.00 | 1.00 | 1.00 |
| chain_rule | 4 | 1.00 | 1.00 | 1.00 | 0.89 |
| product_rule | 3 | 1.00 | 1.00 | 1.00 | 0.50 |
| basic_deriv | 3 | 1.00 | 1.00 | 1.00 | 0.80 |
| arith_slip | 3 | 1.00 | 0.67 | 0.80 | 0.18 |
| other | 1 | — | 0.00 | 0.00 | 0.00 |

**Engine-generated held-out set**: macro-F1 KHATWA 0.68, model alone 0.26

| Misconception | Steps | KHATWA precision | KHATWA recall | KHATWA F1 | Model F1 |
|---|---|---|---|---|---|
| distrib_first | 400 | 1.00 | 0.53 | 0.69 | 0.02 |
| sign_move | 400 | 0.98 | 1.00 | 0.99 | 0.88 |
| divide_one_term | 400 | 0.95 | 1.00 | 0.97 | 0.68 |
| square_sum | 400 | 0.70 | 1.00 | 0.82 | 0.81 |
| sqrt_sum | 400 | 1.00 | 0.19 | 0.32 | 0.53 |
| frac_add | 400 | 1.00 | 1.00 | 1.00 | 0.00 |
| exponent | 400 | — | 0.00 | 0.00 | 0.00 |
| cancel_term | 400 | 1.00 | 1.00 | 1.00 | 0.22 |
| chain_rule | 400 | 1.00 | 1.00 | 1.00 | 0.00 |
| product_rule | 400 | 0.67 | 1.00 | 0.80 | 0.00 |
| basic_deriv | 400 | 0.99 | 1.00 | 1.00 | 0.00 |
| arith_slip | 400 | 0.24 | 0.31 | 0.27 | 0.18 |
| other | 400 | — | 0.00 | 0.00 | 0.00 |

## Model calibration (held-out set)

Does the model's confidence match how often it is right? Expected calibration error: 0.530.

| Confidence | Steps | Mean confidence | Accuracy |
|---|---|---|---|
| 0.2–0.4 | 10 | 0.38 | 0.60 |
| 0.4–0.6 | 703 | 0.54 | 0.16 |
| 0.6–0.8 | 1807 | 0.70 | 0.12 |
| 0.8–1.0 | 2680 | 0.94 | 0.40 |

## Limits

- Hand-written sets are small and written by us, not collected from students.
- The model is trained on engine-generated steps (synthetic data). On step shapes it never saw,
  it is weak; that is why it only speaks when no replay matches and it is very confident.
- Replays cover the twelve misconceptions listed; other mistakes get a general hint.
