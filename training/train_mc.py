#!/usr/bin/env python3
"""Trains KHATWA's misconception model: (line before, wrong line) → the misconception.

The model is MajorBacAI's small GPT. A sample is
    <bos> before ⟶ after <sep> <label> <eos>
and the loss is on the label token only. Labels are extra tokens at the end of the vocabulary.

    python3 train_mc.py --data ../data/train.jsonl --steps 3000
    python3 train_mc.py --export ckpt_mc.pt --out ../web/model/khatwa.mbai
"""
import argparse
import json
import random
import struct
import time
from collections import Counter, defaultdict

import torch
import torch.nn.functional as F

from model import Config, Tutor
from tokenizer import BOS, EOS, PAD, SEP, Tokenizer, train as train_bpe

ARROW = " ⟶ "
LABELS = ["distrib_first", "sign_move", "divide_one_term", "square_sum", "sqrt_sum", "frac_add",
          "exponent", "cancel_term", "chain_rule", "product_rule", "basic_deriv", "arith_slip", "other"]


def label_token(l):
    return f"<{l}>"


def prompt(before, after, fix):
    """`before ⟶ after | fix`: fix is the engine's correction of the student's line."""
    return before + ARROW + after + " | " + fix


def read(path):
    return [json.loads(l) for l in open(path, encoding="utf-8")]


def dedupe(rows):
    """One sample per (before, after). A pair generated under two labels is ambiguous: dropped."""
    by = defaultdict(Counter)
    fixes = {}
    for r in rows:
        fixes[(r["before"], r["after"])] = r.get("fix", "")
        by[(r["before"], r["after"])][r["label"]] += 1
    out, ambiguous = [], 0
    for (b, a), c in by.items():
        if len(c) > 1:
            ambiguous += 1
            continue
        out.append({"before": b, "after": a, "fix": fixes[(b, a)], "label": next(iter(c))})
    return out, ambiguous


def build_tokenizer(rows, size):
    tok = train_bpe([prompt(r["before"], r["after"], r["fix"]) for r in rows], size)
    for l in LABELS:
        tok.vocab.append(label_token(l))
    return Tokenizer(tok.vocab, tok.merges)


def encode(tok, r, ctx):
    seq = [BOS] + tok.encode(prompt(r["before"], r["after"], r["fix"])) + [SEP]
    if len(seq) + 2 > ctx:
        return None
    return seq, LABELS.index(r["label"])


def batch(items, device):
    t = max(len(s) for s, _ in items)
    x = torch.full((len(items), t), PAD, dtype=torch.long)
    last = torch.zeros(len(items), dtype=torch.long)
    y = torch.zeros(len(items), dtype=torch.long)
    for i, (s, lab) in enumerate(items):
        x[i, :len(s)] = torch.tensor(s)
        last[i] = len(s) - 1
        y[i] = lab
    return x.to(device), last.to(device), y.to(device)


def label_logits(model, x, last, label_ids):
    """Logits at the <sep> position, restricted to the label tokens."""
    logits = model(x)  # (b, t, vocab)
    at = logits[torch.arange(x.shape[0]), last]
    return at[:, label_ids]


@torch.no_grad()
def predict(model, tok, rows, ctx, label_ids, bs=512):
    model.eval()
    out = []
    for i in range(0, len(rows), bs):
        enc = [encode(tok, r, ctx) for r in rows[i:i + bs]]
        x, last, _ = batch([e if e else ([BOS, SEP], 0) for e in enc], "cpu")
        p = F.softmax(label_logits(model, x, last, label_ids), dim=-1)
        conf, idx = p.max(dim=-1)
        out += [(LABELS[j], c) for j, c in zip(idx.tolist(), conf.tolist())]
    model.train()
    return out


def train(a):
    random.seed(0)
    torch.manual_seed(0)
    torch.set_num_threads(4)
    rows, amb = dedupe(read(a.data))
    print(f"{len(rows)} unique samples ({amb} ambiguous pairs dropped)")
    tok = build_tokenizer(rows, a.vocab)
    tok.save(a.tok)
    label_ids = torch.tensor([tok.id[label_token(l)] for l in LABELS])
    items = [e for e in (encode(tok, r, a.ctx) for r in rows) if e]
    random.shuffle(items)
    val = items[:1000]
    items = items[1000:]
    c = Config(vocab=len(tok.vocab), ctx=a.ctx, d=a.d, layers=a.layers, heads=a.heads)
    model = Tutor(c)
    n = sum(p.numel() for p in model.parameters())
    print(f"model: {n / 1e6:.2f}M parameters, vocab {c.vocab}")
    opt = torch.optim.AdamW(model.parameters(), lr=a.lr, weight_decay=0.01)
    t0 = time.time()
    for step in range(1, a.steps + 1):
        lr = a.lr * min(1.0, step / 200) * (0.1 + 0.9 * (1 - step / a.steps))
        for g in opt.param_groups:
            g["lr"] = lr
        x, last, y = batch(random.sample(items, a.batch), "cpu")
        loss = F.cross_entropy(label_logits(model, x, last, label_ids), y)
        opt.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        opt.step()
        if step % a.every == 0 or step == a.steps:
            with torch.no_grad():
                model.eval()
                vx, vl, vy = batch(val, "cpu")
                acc = (label_logits(model, vx, vl, label_ids).argmax(-1) == vy).float().mean().item()
                model.train()
            print(f"step {step}  loss {loss.item():.3f}  val acc {acc:.3f}  {time.time() - t0:.0f}s", flush=True)
            torch.save({"config": c.__dict__, "model": model.state_dict()}, a.ckpt)


def export(ckpt, out, tok_path):
    """int8 weights in MajorBacAI's .mbai format (read by the `tutor` crate)."""
    st = torch.load(ckpt, map_location="cpu")
    c = Config(**st["config"])
    w = st["model"]
    buf = bytearray(b"MBAI" + struct.pack("<6I", 1, c.vocab, c.ctx, c.d, c.layers, c.heads))

    def mat(t):
        t = t.float()
        scale = t.abs().amax(dim=1).clamp(min=1e-8) / 127
        q = torch.round(t / scale[:, None]).clamp(-127, 127).to(torch.int8)
        buf.extend(scale.numpy().astype("<f4").tobytes())
        buf.extend(q.numpy().tobytes())

    def vec(t):
        buf.extend(t.float().numpy().astype("<f4").tobytes())

    mat(w["tok.weight"])
    mat(w["pos.weight"])
    for i in range(c.layers):
        p = f"blocks.{i}."
        vec(w[p + "ln1.weight"]); vec(w[p + "ln1.bias"])
        mat(w[p + "qkv.weight"]); vec(w[p + "qkv.bias"])
        mat(w[p + "proj.weight"]); vec(w[p + "proj.bias"])
        vec(w[p + "ln2.weight"]); vec(w[p + "ln2.bias"])
        mat(w[p + "fc.weight"]); vec(w[p + "fc.bias"])
        mat(w[p + "out.weight"]); vec(w[p + "out.bias"])
    vec(w["ln.weight"]); vec(w["ln.bias"])
    tok = Tokenizer.load(tok_path)
    buf.extend(struct.pack("<I", len(tok.vocab)))
    for t in tok.vocab:
        b = t.encode("utf-8")
        buf.extend(struct.pack("<I", len(b)) + b)
    buf.extend(struct.pack("<I", len(tok.merges)))
    for a_, b_ in tok.merges:
        buf.extend(struct.pack("<II", tok.id[a_], tok.id[b_]))
    open(out, "wb").write(buf)
    print(f"{out}: {len(buf) / 1e6:.2f} MB")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--data")
    ap.add_argument("--tok", default="tokenizer_mc.json")
    ap.add_argument("--vocab", type=int, default=512)
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--batch", type=int, default=128)
    ap.add_argument("--lr", type=float, default=1e-3)
    ap.add_argument("--ctx", type=int, default=128)
    ap.add_argument("--d", type=int, default=192)
    ap.add_argument("--layers", type=int, default=4)
    ap.add_argument("--heads", type=int, default=4)
    ap.add_argument("--every", type=int, default=250)
    ap.add_argument("--ckpt", default="ckpt_mc.pt")
    ap.add_argument("--export")
    ap.add_argument("--out", default="../web/model/khatwa.mbai")
    a = ap.parse_args()
    if a.export:
        export(a.export, a.out, a.tok)
    else:
        train(a)
