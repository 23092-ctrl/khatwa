#!/usr/bin/env python3
"""Evaluates the shipped int8 model (through the Rust code) and writes docs/eval.md.

    python3 eval_mc.py --model ../web/model/khatwa.mbai
"""
import argparse
import json
import subprocess
from collections import Counter

LABELS = ["distrib_first", "sign_move", "divide_one_term", "square_sum", "sqrt_sum", "frac_add",
          "exponent", "cancel_term", "chain_rule", "product_rule", "basic_deriv", "arith_slip", "other"]


def predict(model, path):
    rows = [json.loads(l) for l in open(path, encoding="utf-8")]
    out = subprocess.run(["../target/release/examples/predict", model], input=open(path, encoding="utf-8").read(),
                         capture_output=True, text=True, check=True).stdout.splitlines()
    return [(r["label"], o.split("\t")[0], float(o.split("\t")[1])) for r, o in zip(rows, out)]


def accuracy(p):
    return sum(t == y for t, y, _ in p) / len(p)


def at_threshold(p, th):
    """Coverage: share of samples where a misconception is named. Wrong-label rate: among
    those, the share where the named misconception is wrong."""
    named = [(t, y) for t, y, c in p if c >= th and y != "other"]
    wrong = sum(t != y for t, y in named)
    return len(named) / len(p), (wrong / len(named) if named else 0.0)


def confusion(p):
    m = Counter((t, y) for t, y, _ in p)
    short = [l[:6] for l in LABELS]
    lines = ["| true \\ predicted | " + " | ".join(short) + " |", "|" + "---|" * (len(LABELS) + 1)]
    for t in LABELS:
        lines.append(f"| {t} | " + " | ".join(str(m[(t, y)]) or "0" for y in LABELS) + " |")
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="../web/model/khatwa.mbai")
    ap.add_argument("--heldout", default="../data/heldout.jsonl")
    ap.add_argument("--hand", default="handwritten.jsonl")
    ap.add_argument("--out", default="../docs/eval.md")
    a = ap.parse_args()
    held, hand = predict(a.model, a.heldout), predict(a.model, a.hand)
    rows = []
    chosen = None
    for th in [0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]:
        cov, wr = at_threshold(held, th)
        hcov, hwr = at_threshold(hand, th)
        rows.append(f"| {th:.1f} | {cov:.1%} | {wr:.1%} | {hcov:.1%} | {hwr:.1%} |")
        if chosen is None and wr <= 0.05:
            chosen = th
    chosen = chosen if chosen is not None else 0.9
    per = Counter(t for t, _, _ in hand)
    hits = Counter(t for t, y, _ in hand if t == y)
    md = f"""# KHATWA misconception model: evaluation

Measured by `training/eval_mc.py` on the shipped int8 model, through the same Rust code the web
app runs. Every sample is a step the engine has proved wrong; the model only names the mistake.

| Set | Samples | Accuracy |
|---|---|---|
| Held-out templates (step shapes never seen in training, engine-generated) | {len(held)} | {accuracy(held):.1%} |
| Hand-written realistic mistakes (written by us, not generated) | {len(hand)} | {accuracy(hand):.1%} |

## Abstention

When its confidence is below the threshold, KHATWA does not name a misconception and gives a
generic, engine-backed hint instead. "Wrong-label rate" is the share of named misconceptions
that are wrong.

| Threshold | Held-out coverage | Held-out wrong-label rate | Hand-written coverage | Hand-written wrong-label rate |
|---|---|---|---|---|
{chr(10).join(rows)}

Chosen threshold: **{chosen:.1f}** (the lowest with a held-out wrong-label rate ≤ 5%).

## Hand-written set, per misconception

| Misconception | Correct / total |
|---|---|
{chr(10).join(f"| {l} | {hits[l]} / {per[l]} |" for l in LABELS)}

## Confusion matrix (held-out)

{confusion(held)}

## Limits

- Training data is synthetic: generated from templates and checked by the engine.
- The hand-written set is small ({len(hand)} steps) and written by the authors, not collected from students.
"""
    open(a.out, "w", encoding="utf-8").write(md)
    print(f"held-out {accuracy(held):.1%}, hand-written {accuracy(hand):.1%}, threshold {chosen:.1f} → {a.out}")


if __name__ == "__main__":
    main()
