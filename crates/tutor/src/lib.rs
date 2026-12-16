//! Inference for the MajorBacAI tutor model (format written by `training/train.py`).
//!
//! The weights stay int8 in memory (one f32 scale per row); activations are f32. All
//! buffers, the KV cache included, are allocated once in [`State`]: generating a token
//! allocates nothing.

pub mod slots;

use std::fmt;

#[derive(Debug)]
pub enum LoadError {
    BadMagic,
    Truncated,
    BadUtf8,
    /// Sizes that the model cannot run with (a corrupt or foreign file).
    BadShape,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

pub const BOS: u32 = 1;
pub const SEP: u32 = 2;
pub const EOS: u32 = 3;
const UNK: u32 = 4;
const SPECIALS: usize = 5;

/// An int8 matrix, rows = outputs.
struct Mat {
    rows: usize,
    cols: usize,
    scale: Vec<f32>,
    q: Vec<i8>,
}

impl Mat {
    /// y = W·x (+ b)
    #[inline]
    fn matvec(&self, x: &[f32], b: Option<&[f32]>, y: &mut [f32]) {
        for (r, out) in y.iter_mut().enumerate().take(self.rows) {
            let row = &self.q[r * self.cols..(r + 1) * self.cols];
            // Four accumulators let the compiler vectorize.
            let mut acc = [0f32; 4];
            let (chunks, rest) = row.split_at(self.cols - self.cols % 4);
            for (i, c) in chunks.chunks_exact(4).enumerate() {
                let xi = &x[i * 4..i * 4 + 4];
                acc[0] += c[0] as f32 * xi[0];
                acc[1] += c[1] as f32 * xi[1];
                acc[2] += c[2] as f32 * xi[2];
                acc[3] += c[3] as f32 * xi[3];
            }
            let mut s = acc[0] + acc[1] + acc[2] + acc[3];
            let base = chunks.len();
            for (j, &c) in rest.iter().enumerate() {
                s += c as f32 * x[base + j];
            }
            *out = s * self.scale[r] + b.map_or(0.0, |b| b[r]);
        }
    }

    fn row_into(&self, r: usize, out: &mut [f32]) {
        let s = self.scale[r];
        for (o, &q) in out.iter_mut().zip(&self.q[r * self.cols..(r + 1) * self.cols]) {
            *o = q as f32 * s;
        }
    }
}

struct Layer {
    ln1: (Vec<f32>, Vec<f32>),
    qkv: (Mat, Vec<f32>),
    proj: (Mat, Vec<f32>),
    ln2: (Vec<f32>, Vec<f32>),
    fc: (Mat, Vec<f32>),
    out: (Mat, Vec<f32>),
}

pub struct Config {
    pub vocab: usize,
    pub ctx: usize,
    pub d: usize,
    pub layers: usize,
    pub heads: usize,
}

pub struct Model {
    pub cfg: Config,
    tok: Mat,
    pos: Mat,
    layers: Vec<Layer>,
    ln: (Vec<f32>, Vec<f32>),
    pub tokenizer: Tokenizer,
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], LoadError> {
        let s = self.b.get(self.at..self.at + n).ok_or(LoadError::Truncated)?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, LoadError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32s(&mut self, n: usize) -> Result<Vec<f32>, LoadError> {
        Ok(self.take(n * 4)?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
    }
    fn mat(&mut self, rows: usize, cols: usize) -> Result<Mat, LoadError> {
        let scale = self.f32s(rows)?;
        let q = self.take(rows * cols)?.iter().map(|&b| b as i8).collect();
        Ok(Mat { rows, cols, scale, q })
    }
    fn lin(&mut self, rows: usize, cols: usize) -> Result<(Mat, Vec<f32>), LoadError> {
        Ok((self.mat(rows, cols)?, self.f32s(rows)?))
    }
    fn norm(&mut self, d: usize) -> Result<(Vec<f32>, Vec<f32>), LoadError> {
        Ok((self.f32s(d)?, self.f32s(d)?))
    }
}

impl Model {
    pub fn load(bytes: &[u8]) -> Result<Model, LoadError> {
        let mut r = Reader { b: bytes, at: 0 };
        if r.take(4)? != b"MBAI" || r.u32()? != 1 {
            return Err(LoadError::BadMagic);
        }
        let [vocab, ctx, d, layers, heads] = [0; 5].map(|_| r.u32().map(|v| v as usize));
        let cfg = Config { vocab: vocab?, ctx: ctx?, d: d?, layers: layers?, heads: heads? };
        // Checked before any allocation: a corrupt header would divide by zero or index out
        // of bounds in `step`.
        if cfg.heads == 0 || cfg.d == 0 || cfg.d % cfg.heads != 0 || cfg.ctx < 2 || cfg.vocab == 0 || cfg.layers == 0 || cfg.d > 4096 || cfg.ctx > 8192 || cfg.layers > 64 {
            return Err(LoadError::BadShape);
        }
        let d = cfg.d;
        let tok = r.mat(cfg.vocab, d)?;
        let pos = r.mat(cfg.ctx, d)?;
        let mut ls = Vec::with_capacity(cfg.layers);
        for _ in 0..cfg.layers {
            ls.push(Layer {
                ln1: r.norm(d)?,
                qkv: r.lin(3 * d, d)?,
                proj: r.lin(d, d)?,
                ln2: r.norm(d)?,
                fc: r.lin(4 * d, d)?,
                out: r.lin(d, 4 * d)?,
            });
        }
        let ln = r.norm(d)?;
        // Tokenizer.
        let n = r.u32()? as usize;
        let mut vocab_s = Vec::with_capacity(n);
        for _ in 0..n {
            let len = r.u32()? as usize;
            vocab_s.push(String::from_utf8(r.take(len)?.to_vec()).map_err(|_| LoadError::BadUtf8)?);
        }
        let m = r.u32()? as usize;
        let mut merges = Vec::with_capacity(m);
        for _ in 0..m {
            merges.push((r.u32()?, r.u32()?));
        }
        if vocab_s.len() != cfg.vocab || merges.iter().any(|&(a, b)| a as usize >= vocab_s.len() || b as usize >= vocab_s.len()) {
            return Err(LoadError::BadShape);
        }
        let tokenizer = Tokenizer::new(vocab_s, merges);
        Ok(Model { cfg, tok, pos, layers: ls, ln, tokenizer })
    }
}

/// Working memory for one generation: activations and the KV cache.
pub struct State {
    x: Vec<f32>,
    h: Vec<f32>,
    qkv: Vec<f32>,
    att: Vec<f32>,
    y: Vec<f32>,
    mlp: Vec<f32>,
    logits: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    len: usize,
}

impl State {
    pub fn new(m: &Model) -> State {
        let c = &m.cfg;
        State {
            x: vec![0.0; c.d],
            h: vec![0.0; c.d],
            qkv: vec![0.0; 3 * c.d],
            att: vec![0.0; c.ctx],
            y: vec![0.0; c.d],
            mlp: vec![0.0; 4 * c.d],
            logits: vec![0.0; c.vocab],
            k: vec![0.0; c.layers * c.ctx * c.d],
            v: vec![0.0; c.layers * c.ctx * c.d],
            len: 0,
        }
    }

    pub fn reset(&mut self) {
        self.len = 0;
    }
}

fn layer_norm(x: &[f32], (w, b): &(Vec<f32>, Vec<f32>), out: &mut [f32]) {
    let n = x.len() as f32;
    let mean = x.iter().sum::<f32>() / n;
    let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n;
    let inv = 1.0 / (var + 1e-5).sqrt();
    for i in 0..x.len() {
        out[i] = (x[i] - mean) * inv * w[i] + b[i];
    }
}

fn gelu(x: f32) -> f32 {
    0.5 * x * (1.0 + (0.797_884_6 * (x + 0.044_715 * x * x * x)).tanh())
}

impl Model {
    /// Feeds one token at the next position; the logits of the next token are in `st.logits`.
    pub fn step(&self, st: &mut State, token: u32) {
        let c = &self.cfg;
        let (d, hd) = (c.d, c.d / c.heads);
        let t = st.len;
        assert!(t < c.ctx, "context full");
        self.tok.row_into(token as usize, &mut st.x);
        self.pos.row_into(t, &mut st.h);
        for i in 0..d {
            st.x[i] += st.h[i];
        }
        let scale = 1.0 / (hd as f32).sqrt();
        for (li, l) in self.layers.iter().enumerate() {
            layer_norm(&st.x, &l.ln1, &mut st.h);
            l.qkv.0.matvec(&st.h, Some(&l.qkv.1), &mut st.qkv);
            let base = li * c.ctx * d;
            st.k[base + t * d..base + (t + 1) * d].copy_from_slice(&st.qkv[d..2 * d]);
            st.v[base + t * d..base + (t + 1) * d].copy_from_slice(&st.qkv[2 * d..3 * d]);
            for h in 0..c.heads {
                let q = &st.qkv[h * hd..(h + 1) * hd];
                let mut max = f32::NEG_INFINITY;
                for s in 0..=t {
                    let k = &st.k[base + s * d + h * hd..base + s * d + (h + 1) * hd];
                    let a = q.iter().zip(k).map(|(a, b)| a * b).sum::<f32>() * scale;
                    st.att[s] = a;
                    max = max.max(a);
                }
                let mut sum = 0.0;
                for a in &mut st.att[..=t] {
                    *a = (*a - max).exp();
                    sum += *a;
                }
                let y = &mut st.y[h * hd..(h + 1) * hd];
                y.fill(0.0);
                for s in 0..=t {
                    let w = st.att[s] / sum;
                    let v = &st.v[base + s * d + h * hd..base + s * d + (h + 1) * hd];
                    for (yi, vi) in y.iter_mut().zip(v) {
                        *yi += w * vi;
                    }
                }
            }
            l.proj.0.matvec(&st.y, Some(&l.proj.1), &mut st.h);
            for i in 0..d {
                st.x[i] += st.h[i];
            }
            layer_norm(&st.x, &l.ln2, &mut st.h);
            l.fc.0.matvec(&st.h, Some(&l.fc.1), &mut st.mlp);
            for v in &mut st.mlp {
                *v = gelu(*v);
            }
            l.out.0.matvec(&st.mlp, Some(&l.out.1), &mut st.h);
            for i in 0..d {
                st.x[i] += st.h[i];
            }
        }
        layer_norm(&st.x, &self.ln, &mut st.h);
        // Tied output projection.
        self.tok.matvec(&st.h, None, &mut st.logits);
        st.len += 1;
    }

    pub fn logits<'s>(&self, st: &'s State) -> &'s [f32] {
        &st.logits
    }

    /// Greedy decoding of the command for a question.
    pub fn command(&self, st: &mut State, question: &str) -> String {
        st.reset();
        let mut ids = vec![BOS];
        ids.extend(self.tokenizer.encode(question));
        ids.push(SEP);
        for t in fit(&ids, self.cfg.ctx - self.cfg.ctx / 3) {
            self.step(st, t);
        }
        let mut out = Vec::with_capacity(64);
        while st.len < self.cfg.ctx {
            let next = argmax(&st.logits) as u32;
            if next == EOS {
                break;
            }
            out.push(next);
            self.step(st, next);
        }
        self.tokenizer.decode(&out)
    }
}

fn argmax(v: &[f32]) -> usize {
    let mut best = 0;
    for i in 1..v.len() {
        if v[i] > v[best] {
            best = i;
        }
    }
    best
}

// ---- tokenizer (same rules as training/tokenizer.py) ---------------------------------------------

pub struct Tokenizer {
    vocab: Vec<String>,
    id: std::collections::HashMap<String, u32>,
    rank: std::collections::HashMap<(u32, u32), u32>,
}

impl Tokenizer {
    /// The id of a whole token, e.g. a label token `<sign_move>` (KHATWA).
    pub fn id_of(&self, token: &str) -> Option<u32> {
        self.id.get(token).copied()
    }
}

/// Letters of any script, like Python's `str.isalpha` (combining marks excluded).
fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !matches!(c as u32, 0x0300..=0x036F | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED)
}

impl Tokenizer {
    fn new(vocab: Vec<String>, merges: Vec<(u32, u32)>) -> Tokenizer {
        let id = vocab.iter().enumerate().map(|(i, t)| (t.clone(), i as u32)).collect();
        let rank = merges.iter().enumerate().map(|(i, &p)| (p, i as u32)).collect();
        Tokenizer { vocab, id, rank }
    }

    /// Same rule as `chunks` in training/tokenizer.py: runs of letters, single digits,
    /// single symbols, runs of spaces; a space just before a non-space goes with it.
    fn chunks(text: &str) -> Vec<&str> {
        let cs: Vec<(usize, char)> = text.char_indices().collect();
        let n = cs.len();
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            let mut j = i;
            if cs[j].1 == ' ' && j + 1 < n && !cs[j + 1].1.is_whitespace() {
                j += 1;
            }
            let c = cs[j].1;
            let k = if c.is_whitespace() {
                let mut k = j;
                while k < n && cs[k].1.is_whitespace() {
                    k += 1;
                }
                if k < n && k - j > 1 && cs[k - 1].1 == ' ' { k - 1 } else { k }
            } else if is_letter(c) {
                let mut k = j;
                while k < n && is_letter(cs[k].1) {
                    k += 1;
                }
                k
            } else {
                j + 1
            };
            let end = cs.get(k).map_or(text.len(), |c| c.0);
            out.push(&text[cs[i].0..end]);
            i = k;
        }
        out
    }

    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut out = Vec::new();
        for w in Self::chunks(text) {
            let mut parts: Vec<u32> = w.chars().map(|c| *self.id.get(c.to_string().as_str()).unwrap_or(&UNK)).collect();
            loop {
                let best = parts.windows(2).enumerate().filter_map(|(i, p)| self.rank.get(&(p[0], p[1])).map(|&r| (r, i))).min();
                let Some((_, i)) = best else { break };
                let merged = format!("{}{}", self.vocab[parts[i] as usize], self.vocab[parts[i + 1] as usize]);
                parts[i] = *self.id.get(&merged).unwrap_or(&UNK);
                parts.remove(i + 1);
            }
            out.extend(parts);
        }
        out
    }

    pub fn decode(&self, ids: &[u32]) -> String {
        ids.iter().filter(|&&i| i as usize >= SPECIALS).map(|&i| self.vocab[i as usize].as_str()).collect()
    }
}

// ---- router: keywords pick the command, the model fills in the arguments -----------------------

/// The keyword lexicon (`lexicon.txt`): one line per command.
pub struct Router {
    entries: Vec<(String, Vec<String>)>,
}

impl Default for Router {
    fn default() -> Self {
        Router::parse(include_str!("../lexicon.txt"))
    }
}

impl Router {
    pub fn parse(text: &str) -> Router {
        let entries = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| l.split_once('|'))
            .map(|(c, kws)| {
                let mut v: Vec<String> = kws.split(',').map(|k| k.trim_start().to_lowercase()).filter(|k| !k.trim().is_empty()).collect();
                // Arabic: "لـ + المستقيم" is written "للمستقيم", so also match without the article.
                let extra: Vec<String> = v.iter().filter_map(|k| k.strip_prefix("ال").map(str::to_string)).filter(|k| k.chars().count() >= 3).collect();
                v.extend(extra);
                (c.trim().to_string(), v)
            })
            .collect();
        Router { entries }
    }

    /// The command whose longest matching keyword is the longest (ties: most matches).
    pub fn route(&self, question: &str) -> Option<&str> {
        let q = question.to_lowercase();
        // A matrix is `[1 2 ; 3 4]`, not an interval like `]0 ; +∞[` or `[1 ; 3]`.
        let has_matrix = q.match_indices('[').any(|(i, _)| {
            let inner: String = q[i + 1..].chars().take_while(|&c| c != ']').collect();
            let first_row = inner.split(';').next().unwrap_or("");
            first_row.split_whitespace().filter(|t| t.parse::<f64>().is_ok()).count() >= 2
        });
        let mut best: Option<(usize, usize, &str)> = None;
        for (cmd, kws) in &self.entries {
            if cmd.starts_with("matrix") != has_matrix && cmd.starts_with("matrix") {
                continue;
            }
            let lens: Vec<usize> = kws.iter().filter(|k| q.contains(k.as_str())).map(|k| k.chars().count()).collect();
            let Some(&top) = lens.iter().max() else { continue };
            let key = (top, lens.len(), cmd.as_str());
            if best.is_none_or(|b| (key.0, key.1) > (b.0, b.1)) {
                best = Some(key);
            }
        }
        // Structure beats words: a matrix, ℂ, a parametric curve.
        let cmd = best.map(|b| b.2)?;
        let complex = q.contains('ℂ') || q.contains(" dans c ") || q.contains("ensemble c") || q.contains("complex") || q.contains("المركبة") || q.contains("z^") || q.contains("z²");
        Some(match cmd {
            _ if (q.contains("y''") || q.contains("y' ") || q.contains("y' =")) && !q.contains("x'") => "ode",
            "solve" if complex => "solvec",
            "powmod" | "study" | "derive" if has_matrix => "matrix pow",
            "study" | "derive" | "solve" if q.contains("x(t)") => "param",
            "solve" if q.contains("x^2 + y^2") || q.contains("y^2") && q.contains("x^2") => "conic",
            "congr" if q.contains("≡ ?") || q.contains("≡?") => "powmod",
            c => c,
        })
    }
}

/// A prompt cut to `room` tokens keeps its start (the verb, "f(x) = …") and its end (the
/// question and SEP); the middle of a long pasted text goes.
fn fit(ids: &[u32], room: usize) -> Vec<u32> {
    if ids.len() <= room {
        return ids.to_vec();
    }
    let head = room / 2;
    ids[..head].iter().chain(&ids[ids.len() - (room - head)..]).copied().collect()
}

impl Model {
    /// Greedy decoding after a forced start of the answer (the command chosen by the router).
    pub fn command_with(&self, st: &mut State, question: &str, prefix: &str) -> String {
        st.reset();
        let mut ids = vec![BOS];
        ids.extend(self.tokenizer.encode(question));
        ids.push(SEP);
        let forced = self.tokenizer.encode(prefix);
        for t in fit(&ids, self.cfg.ctx - (self.cfg.ctx / 3).max(forced.len().min(self.cfg.ctx / 2) + 1)) {
            self.step(st, t);
        }
        for &t in &forced {
            self.step(st, t);
        }
        let mut out = forced;
        while st.len < self.cfg.ctx {
            let next = argmax(&st.logits) as u32;
            if next == EOS {
                break;
            }
            out.push(next);
            self.step(st, next);
        }
        self.tokenizer.decode(&out)
    }

    /// The model's command, corrected by the router when the keywords name another one,
    /// then its numbers checked by the slot rules.
    pub fn answer(&self, st: &mut State, router: &Router, question: &str) -> String {
        // The router first: when it names the command, one decoding forced on it (greedy
        // decoding after the same prefix gives what the model alone would have written when
        // they agree), instead of decoding twice.
        let routed = router.route(question);
        let out = match routed {
            Some(cmd) => self.command_with(st, question, cmd),
            None => self.command(st, question),
        };
        let cmd = routed.map(str::to_string).unwrap_or_else(|| {
            let mut w = out.split_whitespace();
            match (w.next(), w.next()) {
                (Some("matrix"), Some(op)) => format!("matrix {op}"),
                (Some(c), _) => c.to_string(),
                _ => String::new(),
            }
        });
        // The rules must never take the app down: on any failure, keep the model's answer.
        std::panic::catch_unwind(|| slots::fill(&cmd, &out, question)).ok().flatten().unwrap_or(out)
    }
}
