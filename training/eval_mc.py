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


def per_class(ps, key):
    """Precision, recall and F1 per label for one predictor (`key` gives its label or None)."""
    rows = {}
    for l in LABELS:
        tp = sum(1 for p in ps if key(p) == l and p["true"] == l)
        fp = sum(1 for p in ps if key(p) == l and p["true"] != l)
        fn = sum(1 for p in ps if p["true"] == l and key(p) != l)
        prec = tp / (tp + fp) if tp + fp else None
        rec = tp / (tp + fn) if tp + fn else None
        f1 = 2 * prec * rec / (prec + rec) if prec and rec else (0.0 if (tp + fp + fn) else None)
        rows[l] = (prec, rec, f1, tp + fn)
    f1s = [r[2] for r in rows.values() if r[2] is not None and r[3] > 0]
    return rows, (sum(f1s) / len(f1s) if f1s else 0.0)


def calibration(ps, bins=5):
    """Expected calibration error of the model's top confidence, with the per-bin table."""
    table, ece = [], 0.0
    for b in range(bins):
        lo, hi = b / bins, (b + 1) / bins
        inb = [p for p in ps if lo <= p["conf"] < hi or (b == bins - 1 and p["conf"] == 1.0)]
        if not inb:
            continue
        acc = sum(p["model"] == p["true"] for p in inb) / len(inb)
        conf = sum(p["conf"] for p in inb) / len(inb)
        ece += len(inb) / len(ps) * abs(acc - conf)
        table.append(f"| {lo:.1f}–{hi:.1f} | {len(inb)} | {conf:.2f} | {acc:.2f} |")
    return ece, table


def fmt(x):
    return "—" if x is None else f"{x:.2f}"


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
    rows, per_label, detail = [], {}, {}
    for name, path in sets:
        try:
            ps = predict(a.model, path)
        except FileNotFoundError:
            continue
        s = stats(ps, a.threshold)
        rows.append(f"| {name} | {s['n']} | {s['verified']} ({pct(s['verified'], s['n'])}) | {pct(s['verified_ok'], s['verified'])} | "
                    f"{s['likely']} | {pct(s['likely_ok'], s['likely'])} | {pct(s['named'], s['n'])} | {pct(s['named_ok'], s['named'])} | {s['model_acc']:.0%} |")
        detail[path] = ps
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

## Precision, recall and F1

Per misconception, on the blind set and on the engine-generated held-out set. "KHATWA" is what
the app shows (verified replay, else a confident model guess, else nothing); "model" is the
model's top answer alone. Macro-F1 averages the labels present in the set.

{{metrics}}

## Model calibration (held-out set)

Does the model's confidence match how often it is right? Expected calibration error: {{ece}}.

| Confidence | Steps | Mean confidence | Accuracy |
|---|---|---|---|
{{cal}}

## Limits

- Hand-written sets are small and written by us, not collected from students.
- The model is trained on engine-generated steps (synthetic data). On step shapes it never saw,
  it is weak; that is why it only speaks when no replay matches and it is very confident.
- Replays cover the twelve misconceptions listed; other mistakes get a general hint.
"""
    blocks = []
    for path, title in [("blind.jsonl", "Blind set"), ("../data/heldout.jsonl", "Engine-generated held-out set")]:
        if path not in detail:
            continue
        ps = detail[path]
        sysrows, sys_f1 = per_class(ps, lambda p: system(p, a.threshold)[0])
        modrows, mod_f1 = per_class(ps, lambda p: p["model"])
        lines = [f"**{title}**: macro-F1 KHATWA {sys_f1:.2f}, model alone {mod_f1:.2f}", "",
                 "| Misconception | Steps | KHATWA precision | KHATWA recall | KHATWA F1 | Model F1 |", "|---|---|---|---|---|---|"]
        for l in LABELS:
            p_, r_, f_, n = sysrows[l]
            lines.append(f"| {l} | {n} | {fmt(p_)} | {fmt(r_)} | {fmt(f_)} | {fmt(modrows[l][2])} |")
        blocks.append("\n".join(lines))
    ece, cal = calibration(detail.get("../data/heldout.jsonl", []) or [{"conf": 0, "model": "", "true": ""}])
    md = md.replace("{metrics}", "\n\n".join(blocks)).replace("{ece}", f"{ece:.3f}").replace("{cal}", "\n".join(cal))
    open(a.out, "w", encoding="utf-8").write(md)
    print("→", a.out)


if __name__ == "__main__":
    main()
