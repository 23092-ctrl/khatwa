# KHATWA: 3-minute demo

Everything shown is the live app (https://23092-ctrl.github.io/khatwa/), recorded in Chromium by
`docs/video/record.mjs`. Nothing is hardcoded for the video: each diagnosis and exercise comes
from the engine and the model at recording time.

| # | Time | Screen | Narration (summary) |
|---|---|---|---|
| 1 | 0:00 | Title card | KHATWA, "step" in Arabic: checks the reasoning, not just the answer |
| 2 | 0:07 | Card: "Most apps: ✗ Wrong" vs KHATWA | Apps say "wrong" or show the solution; neither shows where the reasoning broke |
| 3 | 0:20 | App in **French**: a series-D student types `3(x−2)=10 → 3x−2=10 → 3x=12 → x=4`, then *Vérifier* | Line 2 is the first mistake. Lines 3–4 follow correctly: they are not extra mistakes |
| 4 | 0:36 | The hint card: **Vérifié**, then hints 1, 2, 3 | Verified by replaying the mistake; hints in French, the student's own numbers, no answer |
| 5 | 0:54 | *M'entraîner sur cette erreur*: a new exercise appears; the student solves it, all ✓ | A fresh exercise on the same mistake, checked by the same engine |
| 6 | 1:12 | *Mes progrès* panel | Recurring mistakes and topics, stored on the device only |
| 7 | 1:22 | Switch to **Arabic** | Arabic right to left, formulas left to right |
| 8 | 1:30 | Network cut, page reloaded, a fraction mistake checked | Works offline: WebAssembly in the browser, no server, no account |
| 9 | 1:42 | "How it works" card | Engine decides right or wrong; 12 replayed mistakes; our own model as a labelled second opinion |
| 10 | 2:03 | "Measured" card | Blind set: 92% named, 100% correct; the model alone 68% |
| 11 | 2:18 | End card | Find your first mistake, and fix it yourself. Link |

## Fallback

If the live site is unreachable during a live demo, serve the same files locally:

```bash
python3 -m http.server -d web 8000
```

Every example in the *Examples* menu is a known, tested case: `cargo test --workspace`, and
`docs/video/record.mjs` checks them all.

## Reproduce the video

See [video/README.md](video/README.md).
