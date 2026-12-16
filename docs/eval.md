# KHATWA misconception model: evaluation

Measured by `training/eval_mc.py` on the shipped int8 model, through the same Rust code the web
app runs. Every sample is a step the engine has proved wrong; the model only names the mistake.

| Set | Samples | Accuracy |
|---|---|---|
| Held-out templates (step shapes never seen in training, engine-generated) | 5200 | 27.1% |
| Hand-written realistic mistakes (written by us, not generated) | 66 | 62.1% |

## Abstention

When its confidence is below the threshold, KHATWA does not name a misconception and gives a
generic, engine-backed hint instead. "Wrong-label rate" is the share of named misconceptions
that are wrong.

| Threshold | Held-out coverage | Held-out wrong-label rate | Hand-written coverage | Hand-written wrong-label rate |
|---|---|---|---|---|
| 0.3 | 80.9% | 66.6% | 98.5% | 36.9% |
| 0.4 | 80.8% | 66.6% | 97.0% | 37.5% |
| 0.5 | 78.8% | 66.4% | 95.5% | 36.5% |
| 0.6 | 70.6% | 64.9% | 89.4% | 33.9% |
| 0.7 | 56.3% | 59.9% | 86.4% | 31.6% |
| 0.8 | 41.2% | 50.2% | 75.8% | 30.0% |
| 0.9 | 29.8% | 37.5% | 57.6% | 15.8% |

Chosen threshold: **0.9** (the lowest with a held-out wrong-label rate ≤ 5%).

## Hand-written set, per misconception

| Misconception | Correct / total |
|---|---|
| distrib_first | 5 / 6 |
| sign_move | 4 / 5 |
| divide_one_term | 2 / 5 |
| square_sum | 4 / 5 |
| sqrt_sum | 5 / 5 |
| frac_add | 4 / 5 |
| exponent | 4 / 5 |
| cancel_term | 5 / 5 |
| chain_rule | 3 / 5 |
| product_rule | 2 / 5 |
| basic_deriv | 2 / 5 |
| arith_slip | 1 / 5 |
| other | 0 / 5 |

## Confusion matrix (held-out)

| true \ predicted | distri | sign_m | divide | square | sqrt_s | frac_a | expone | cancel | chain_ | produc | basic_ | arith_ | other |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| distrib_first | 5 | 0 | 0 | 3 | 0 | 0 | 0 | 2 | 0 | 10 | 0 | 297 | 83 |
| sign_move | 0 | 332 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 64 | 2 |
| divide_one_term | 0 | 1 | 208 | 0 | 0 | 0 | 0 | 0 | 5 | 0 | 0 | 16 | 170 |
| square_sum | 0 | 0 | 0 | 400 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| sqrt_sum | 0 | 0 | 0 | 0 | 143 | 0 | 0 | 0 | 0 | 0 | 0 | 257 | 0 |
| frac_add | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 149 | 85 | 0 | 0 | 166 | 0 |
| exponent | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 86 | 314 |
| cancel_term | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 67 | 0 | 0 | 0 | 21 | 312 |
| chain_rule | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 400 | 0 |
| product_rule | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 400 | 0 |
| basic_deriv | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 190 | 0 | 210 | 0 |
| arith_slip | 3 | 18 | 1 | 5 | 0 | 0 | 0 | 1 | 0 | 9 | 0 | 252 | 111 |
| other | 18 | 0 | 0 | 183 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 199 | 0 |

## Limits

- Training data is synthetic: generated from templates and checked by the engine.
- The hand-written set is small (66 steps) and written by the authors, not collected from students.
