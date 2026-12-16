#!/usr/bin/env python3
"""Evaluates KHATWA's diagnosis through the shipped Rust code and writes docs/eval.md.

Two parts name a mistake once the engine has proved a step wrong:
- verified replays ("buggy rules"): a misconception replayed on the line before gives exactly
  the student's line;
- the trained model, used only when no replay matches, and only above its confidence threshold.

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
    res = []
    for r, o in zip(rows, out):
        rule, lab, conf = o.split("\t")
        res.append({"true": r["label"], "rule": None if rule == "-" else rule, "model": lab, "conf": float(conf)})
    return res


def system(p, th):
    """What KHATWA shows: the verified label, else the model's label above the threshold, else nothing."""
    if p["rule"]:
        return p["rule"], "verified"
    if p["conf"] >= th and p["model"] != "other":
        return p["model"], "likely"
    return None, "abstain"


def stats(ps, th):
    named = [(p["true"], *system(p, th)) for p in ps]
    shown = [(t, y, k) for t, y, k in named if y]
    ver = [(t, y) for t, y, k in shown if k == "verified"]
    lik = [(t, y) for t, y, k in shown if k == "likely"]
    ok = lambda xs: sum(t == y for t, y in xs)
    return {
        "n": len(ps),
        "verified": len(ver), "verified_ok": ok(ver),
        "likely": len(lik), "likely_ok": ok(lik),
        "named": len(shown), "named_ok": ok([(t, y) for t, y, _ in shown]),
        "model_acc": sum(p["true"] == p["model"] for p in ps) / len(ps),
    }


def pct(a, b):
    return f"{a / b:.0%}" if b else "—"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="../web/model/khatwa.mbai")
    ap.add_argument("--threshold", type=float, default=0.95)
    ap.add_argument("--out", default="../docs/eval.md")
    a = ap.parse_args()
    sets = [("Blind hand-written set (written before measuring, rules not tuned on it)", "blind.jsonl"),
            ("First hand-written set (seen while writing the rules)", "handwritten.jsonl"),
            ("Engine-generated, held-out step shapes", "../data/heldout.jsonl")]
    rows, per_label = [], {}
    for name, path in sets:
        try:
            ps = predict(a.model, path)
        except FileNotFoundError:
            continue
        s = stats(ps, a.threshold)
        rows.append(f"| {name} | {s['n']} | {s['verified']} ({pct(s['verified'], s['n'])}) | {pct(s['verified_ok'], s['verified'])} | "
                    f"{s['likely']} | {pct(s['likely_ok'], s['likely'])} | {pct(s['named'], s['n'])} | {pct(s['named_ok'], s['named'])} | {s['model_acc']:.0%} |")
        if path == "blind.jsonl":
            for l in LABELS:
                mine = [p for p in ps if p["true"] == l]
                per_label[l] = (sum(system(p, a.threshold)[0] == l for p in mine), len(mine))
        print(name, s)
    md = f"""# KHATWA diagnosis: evaluation

Measured by `training/eval_mc.py` through the same Rust code the web app runs. Every sample is
a step the exact engine has already proved wrong; this measures only how the mistake is named.

- **Verified**: a known misconception, replayed on the line before, gives exactly the student's
  line (checked by the engine). Shown as "Verified".
- **Likely**: no replay matches; the trained model's guess, shown only when its confidence is at
  least {a.threshold:.1f}, and labelled as a guess.
- Otherwise KHATWA names nothing and gives a general hint.

| Test set | Steps | Verified | Verified correct | Likely | Likely correct | Named (any) | Named correct | Model alone, top-1 |
|---|---|---|---|---|---|---|---|---|
{chr(10).join(rows)}

## Blind set, per misconception (shown label correct / steps)

| Misconception | Correct / total |
|---|---|
{chr(10).join(f"| {l} | {per_label.get(l, (0, 0))[0]} / {per_label.get(l, (0, 0))[1]} |" for l in LABELS)}

`other` steps should get no name: a correct result for them is to abstain, so they count 0 here.

## Limits

- Hand-written sets are small and written by us, not collected from students.
- The model is trained on engine-generated steps (synthetic data). On step shapes it never saw,
  it is weak; that is why it only speaks when no replay matches and it is very confident.
- Replays cover the twelve misconceptions listed; other mistakes get a general hint.
"""
    open(a.out, "w", encoding="utf-8").write(md)
    print("→", a.out)


if __name__ == "__main__":
    main()
