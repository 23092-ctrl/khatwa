#!/usr/bin/env python3
"""MajorBacAI tokenizer: BPE over characters (Arabic, Latin, math symbols).

Digits are never merged, so the model copies numbers digit by digit, exactly.
Words are cut before merging (letters, digits, single symbols; a leading space stays
attached), like GPT-2, so merges stay inside words.

    python3 tokenizer.py train ../data/intents.jsonl --vocab 2048 --out tokenizer.json
"""
import json
import sys
from collections import Counter

DIGITS = set("0123456789")
SPECIALS = ["<pad>", "<bos>", "<sep>", "<eos>", "<unk>"]
PAD, BOS, SEP, EOS, UNK = range(5)

def is_letter(c):
    """Letters of any script (str.isalpha excludes digits, ², and combining marks)."""
    return c.isalpha()


def chunks(text):
    """Runs of letters, single digits, single symbols, runs of spaces. A space just before
    a non-space goes with it (" word"). The Rust engine applies the same rule."""
    out, i, n = [], 0, len(text)
    while i < n:
        j = i
        if text[j] == " " and j + 1 < n and not text[j + 1].isspace():
            j += 1
        c = text[j]
        if c.isspace():
            k = j
            while k < n and text[k].isspace():
                k += 1
            if k < n and k - j > 1 and text[k - 1] == " ":
                k -= 1
        elif is_letter(c):
            k = j
            while k < n and is_letter(text[k]):
                k += 1
        else:
            k = j + 1
        out.append(text[i:k])
        i = k
    return out


class Tokenizer:
    def __init__(self, vocab, merges):
        self.vocab = vocab
        self.id = {t: i for i, t in enumerate(vocab)}
        self.rank = {tuple(m): i for i, m in enumerate(merges)}
        self.merges = merges

    @classmethod
    def load(cls, path):
        d = json.load(open(path, encoding="utf-8"))
        return cls(d["vocab"], d["merges"])

    def save(self, path):
        json.dump({"vocab": self.vocab, "merges": self.merges}, open(path, "w", encoding="utf-8"), ensure_ascii=False)

    def _bpe(self, word):
        parts = list(word)
        while len(parts) > 1:
            best = min(((self.rank.get((a, b), 1 << 30), i) for i, (a, b) in enumerate(zip(parts, parts[1:]))))
            if best[0] == 1 << 30:
                break
            i = best[1]
            parts[i:i + 2] = [parts[i] + parts[i + 1]]
        return parts

    def encode(self, text):
        out = []
        for w in chunks(text):
            for p in self._bpe(w):
                out.append(self.id.get(p, UNK))
        return out

    def decode(self, ids):
        return "".join(self.vocab[i] for i in ids if i >= len(SPECIALS))


def train(texts, size):
    words = Counter()
    for t in texts:
        words.update(chunks(t))
    alphabet = sorted({c for w in words for c in w})
    vocab = SPECIALS + alphabet
    seqs = {w: list(w) for w in words}
    merges = []
    while len(vocab) < size:
        pairs = Counter()
        for w, n in words.items():
            s = seqs[w]
            for a, b in zip(s, s[1:]):
                if not (a.strip() in DIGITS or b.strip() in DIGITS):
                    pairs[(a, b)] += n
        if not pairs:
            break
        (a, b), n = pairs.most_common(1)[0]
        if n < 2:
            break
        merges.append([a, b])
        vocab.append(a + b)
        for w in words:
            s = seqs[w]
            i, out = 0, []
            while i < len(s):
                if i + 1 < len(s) and s[i] == a and s[i + 1] == b:
                    out.append(a + b)
                    i += 2
                else:
                    out.append(s[i])
                    i += 1
            seqs[w] = out
    return Tokenizer(vocab, merges)


if __name__ == "__main__":
    if len(sys.argv) >= 3 and sys.argv[1] == "train":
        path = sys.argv[2]
        size = int(sys.argv[sys.argv.index("--vocab") + 1]) if "--vocab" in sys.argv else 2048
        out = sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else "tokenizer.json"
        texts = []
        for line in open(path, encoding="utf-8"):
            d = json.loads(line)
            texts += [d["q"], d["call"]]
        tok = train(texts, size)
        tok.save(out)
        n_chars = sum(len(t) for t in texts)
        n_toks = sum(len(tok.encode(t)) for t in texts[:20000])
        ratio = sum(len(t) for t in texts[:20000]) / max(1, n_toks)
        print(f"vocab {len(tok.vocab)}, {len(tok.merges)} merges, {ratio:.2f} chars per token → {out} ({n_chars} chars seen)")
    else:
        print(__doc__)
