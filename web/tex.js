// What a student types (`3(x-2)=10`, `sqrt(x^2+9)`, `f'(x)=1/(x-5)`) → LaTeX for KaTeX.
// Display only: the engine reads the original text. Anything it cannot read is shown as typed.
const FUNS = ["sqrt", "ln", "log", "exp", "sin", "cos", "tan", "abs"];

function tokens(s) {
  const out = [];
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    if (/\s/.test(c)) { i++; continue; }
    if (/[0-9.,]/.test(c) && !(c === "," && !/[0-9]/.test(s[i + 1] || ""))) {
      let j = i;
      while (j < s.length && /[0-9.,]/.test(s[j]) && !(s[j] === "," && !/[0-9]/.test(s[j + 1] || ""))) j++;
      out.push({ t: "num", v: s.slice(i, j).replace(",", "{,}") });
      i = j;
      continue;
    }
    const f = FUNS.find((f) => s.startsWith(f, i));
    if (f) { out.push({ t: "fun", v: f }); i += f.length; continue; }
    if (s.startsWith("pi", i)) { out.push({ t: "atom", v: "\\pi" }); i += 2; continue; }
    if (/[a-zA-Z]/.test(c)) {
      // f'(x): a function name with a prime
      if (s[i + 1] === "'" || s[i + 1] === "’") { out.push({ t: "atom", v: `${c}'` }); i += 2; continue; }
      out.push({ t: "atom", v: c });
      i++;
      continue;
    }
    const map = { "−": "-", "–": "-", "×": "*", "·": "*", "÷": "/", "²": "^2", "³": "^3", "√": "sqrt" };
    if (map[c] !== undefined) {
      if (map[c] === "sqrt") out.push({ t: "fun", v: "sqrt" });
      else for (const ch of map[c].split("")) out.push(/[0-9]/.test(ch) ? { t: "num", v: ch } : { t: "op", v: ch });
      i++;
      continue;
    }
    out.push({ t: "op", v: c });
    i++;
  }
  return out;
}

function parser(ts) {
  let i = 0;
  const peek = () => ts[i];
  const isOp = (v) => peek() && peek().t === "op" && peek().v === v;
  const eat = (v) => (isOp(v) ? (i++, true) : false);
  const fail = () => { throw new Error("tex"); };

  function sum() {
    let s = "";
    if (eat("-")) s += "-";
    else eat("+");
    s += product();
    while (isOp("+") || isOp("-")) {
      const o = ts[i++].v;
      s += ` ${o === "-" ? "-" : "+"} ` + product();
    }
    return s;
  }
  const startsFactor = () => peek() && (peek().t !== "op" || peek().v === "(");
  function product() {
    let num = power();
    for (;;) {
      if (eat("*")) num += " \\times " + power();
      else if (eat("/")) num = `\\frac{${strip(num)}}{${strip(power())}}`;
      else if (startsFactor()) num += " " + power();
      else return num;
    }
  }
  function power() {
    if (eat("-")) return "-" + power();
    const b = base();
    if (eat("^")) {
      const neg = eat("-") ? "-" : "";
      return `{${b}}^{${neg}${strip(base())}}`;
    }
    return b;
  }
  function base() {
    const tk = peek() || fail();
    if (tk.t === "num" || tk.t === "atom") { i++; return tk.v; }
    if (tk.t === "fun") {
      i++;
      const arg = isOp("(") ? strip(base()) : power();
      if (tk.v === "sqrt") return `\\sqrt{${arg}}`;
      if (tk.v === "abs") return `\\left|${arg}\\right|`;
      if (tk.v === "exp") return `e^{${arg}}`;
      return `\\${tk.v}\\left(${arg}\\right)`;
    }
    if (eat("(")) {
      const inner = sum();
      eat(")") || fail();
      return `\\left(${inner}\\right)`;
    }
    return fail();
  }
  return { sum, done: () => i >= ts.length, eat, isOp };
}

/** Brackets kept for reading only, not needed inside \frac{…}{…} or an exponent. */
function strip(s) {
  const m = s.match(/^\\left\((.*)\\right\)$/);
  if (!m) return s;
  let depth = 0;
  for (const part of m[1].split(/(\\left\(|\\right\))/)) {
    if (part === "\\left(") depth++;
    else if (part === "\\right)") depth--;
    if (depth < 0) return s;
  }
  return m[1];
}

/** LaTeX for one line, or null if it cannot be read (then it is shown as typed). */
export function toTex(line) {
  const s = line.trim();
  if (!s) return null;
  // Several answers: `x = 2 or x = -2` (also `ou`, `أو`).
  const alts = s.split(/\s*(?:\bor\b|\bou\b|أو)\s*/);
  if (alts.length > 1) {
    const each = alts.map(toTex);
    return each.every(Boolean) ? each.join(" \\quad\\text{or}\\quad ") : null;
  }
  try {
    const sides = s.split("=");
    const parts = sides.map((side) => {
      if (!side.trim()) return "";
      const p = parser(tokens(side));
      const t = p.sum();
      if (!p.done()) throw new Error("tex");
      return t;
    });
    return parts.join(" = ").trim();
  } catch {
    return null;
  }
}
