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

## Limits

- Hand-written sets are small and written by us, not collected from students.
- The model is trained on engine-generated steps (synthetic data). On step shapes it never saw,
  it is weak; that is why it only speaks when no replay matches and it is very confident.
- Replays cover the twelve misconceptions listed; other mistakes get a general hint.
