import { load, analyze, practice, names } from "./engine.js";
import { T } from "./i18n.js";
import * as progress from "./progress.js";
import { toTex } from "./tex.js";

/** The line typeset by KaTeX when it can be read, else the plain prettified text. */
function renderMath(el, text) {
  const tex = window.katex ? toTex(text) : null;
  if (tex) {
    try {
      window.katex.render(tex, el, { throwOnError: true, displayMode: false });
      return;
    } catch {}
  }
  el.textContent = pretty(text);
}

const $ = (s) => document.querySelector(s);
const linesEl = $("#lines");
const resultEl = $("#result");
const checkBtn = $("#check");

const state = {
  lang: pickLang(),
  lines: [""],
  examples: [],
  last: null, // last analysis
  wrongKey: null, // index + text of the last first-wrong line, to count tries
  tries: 0,
  hintLevel: 1,
  confirming: false,
  revealed: false,
  exercise: null, // { task, line, label } when practising
  curriculum: null,
};

function pickLang() {
  try {
    const saved = localStorage.getItem("khatwa.lang");
    if (saved && T[saved]) return saved;
  } catch {}
  const nav = (navigator.language || "en").slice(0, 2);
  return T[nav] ? nav : "en";
}

const t = () => T[state.lang];

/** What the student typed, written the way a textbook prints it. */
function pretty(s) {
  return s
    .replace(/\^2(?![0-9])/g, "²").replace(/\^3(?![0-9])/g, "³")
    .replace(/sqrt/g, "√").replace(/\*/g, "·").replace(/-/g, "−")
    .replace(/'\(/g, "′(").replace(/=/g, " = ").replace(/\s+/g, " ").trim();
}

function escapeHtml(s) {
  return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
}

const FORMULA = /[A-Za-z0-9√()+\-−×=²³⁴⁵⁶′·\/^.ʸ][A-Za-z0-9√()+\-−×=²³⁴⁵⁶′·\/^.ʸ ]*[A-Za-z0-9)²³⁴⁵⁶ʸ]|[0-9xy]/g;

/** Formulas inside a sentence keep left-to-right order, also in Arabic. */
function withFormulas(text) {
  return escapeHtml(text).replace(FORMULA, (m) => `<bdi dir="ltr">${m}</bdi>`);
}

/** The same for plain text (an <option> cannot hold markup): Unicode isolates. */
function isolate(text) {
  return text.replace(FORMULA, (m) => `\u202A${m}\u202C`);
}

function applyLang() {
  document.documentElement.lang = state.lang;
  document.documentElement.dir = state.lang === "ar" ? "rtl" : "ltr";
  for (const el of document.querySelectorAll("[data-t]")) {
    const v = t()[el.dataset.t];
    if (typeof v === "string") el.textContent = v;
  }
  for (const b of document.querySelectorAll(".langs button")) {
    b.setAttribute("aria-pressed", String(b.dataset.lang === state.lang));
  }
  for (const input of linesEl.querySelectorAll(".entry")) input.placeholder = t().placeholder;
  fillExamples();
  updateOfflineBadge();
  showExercise();
  renderProgress();
  if (state.last) showResult(state.last);
}

function fillExamples() {
  const sel = $("#examples");
  const current = sel.value;
  sel.innerHTML = `<option value="">—</option>` + state.examples
    .map((e) => `<option value="${e.id}">${escapeHtml(isolate(e.title[state.lang] || e.title.en))}</option>`)
    .join("");
  sel.value = current;
}

function renderLines(focus) {
  linesEl.innerHTML = "";
  state.lines.forEach((text, i) => {
    const row = $("#line-row").content.firstElementChild.cloneNode(true);
    row.querySelector(".num").textContent = String(i + 1);
    const input = row.querySelector(".entry");
    input.value = text;
    input.placeholder = t().placeholder;
    input.setAttribute("aria-label", `Line ${i + 1}`);
    renderMath(row.querySelector(".pretty"), text);
    input.addEventListener("input", () => {
      state.lines[i] = input.value;
      renderMath(row.querySelector(".pretty"), input.value);
      row.className = "row";
    });
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        if (e.ctrlKey || e.metaKey) return runCheck();
        state.lines.splice(i + 1, 0, "");
        renderLines(i + 1);
      } else if (e.key === "Backspace" && input.value === "" && state.lines.length > 1) {
        e.preventDefault();
        state.lines.splice(i, 1);
        renderLines(Math.max(0, i - 1));
      } else if (e.key === "ArrowUp" && i > 0) {
        linesEl.querySelectorAll(".entry")[i - 1].focus();
      } else if (e.key === "ArrowDown" && i < state.lines.length - 1) {
        linesEl.querySelectorAll(".entry")[i + 1].focus();
      }
    });
    linesEl.appendChild(row);
  });
  if (focus !== undefined) linesEl.querySelectorAll(".entry")[focus]?.focus();
}

function markRows(r) {
  const rows = linesEl.querySelectorAll(".row");
  r.lines.forEach((l, i) => {
    const row = rows[i];
    if (!row) return;
    const later = r.later_errors?.includes(i);
    const cls = later ? "invalid later" : l.carried ? "carried" : l.kind === "blank" ? "" : l.verdict;
    row.className = `row ${cls}`;
    const label = t().statuses[later ? "later" : cls] || "";
    row.querySelector(".mark").setAttribute("aria-label", label);
    row.querySelector(".mark").title = label;
  });
}

function showResult(r) {
  const s = t();
  resultEl.hidden = false;
  if (r.crashed) {
    resultEl.innerHTML = `<div class="summary bad"><p>${escapeHtml(s.crashed)}</p></div>`;
    return;
  }
  markRows(r);
  const filled = state.lines.filter((x) => x.trim()).length;
  const parts = [];
  if (filled < 2) {
    resultEl.innerHTML = `<div class="summary"><p>${escapeHtml(s.oneLine)}</p></div>`;
    return;
  }
  const bad = r.first_wrong !== null;
  if (bad) {
    parts.push(s.firstWrong(r.first_wrong + 1));
    const carried = r.lines.map((l, i) => (l.carried ? i + 1 : 0)).filter(Boolean);
    if (carried.length) parts.push(s.carried(carried[0], carried[carried.length - 1]));
    if (r.later_errors?.length) parts.push(s.later(r.later_errors.map((i) => i + 1)));
    if (r.final_ok === true) parts.push(s.lucky);
  } else if (r.final_ok === false) {
    parts.push(s.finalWrong);
  } else {
    parts.push(state.exercise && !r.lines.some((l) => l.verdict === "cant_check") ? s.exerciseDone : s.allGood);
    if (r.final_ok === true) parts.push(s.finalOk);
  }
  const minus = (v) => v.map((x) => x.replace(/-/g, "−"));
  // How many solutions are missing, never which: that would give the answer away. And nothing
  // about them while an earlier mistake is still there to fix.
  if (r.final?.missing.length && !bad) parts.push(s.missing(r.final.missing.length));
  if (r.final?.extra.length && !bad) parts.push(s.extra(minus(r.final.extra)));
  if (r.lines.some((l) => l.verdict === "cant_check")) parts.push(s.cantCheck);
  const warn = r.lines.find((l) => l.verdict === "warning");
  if (warn) parts.push(warn.warn === "lost" ? s.warnLost : s.warnGained);
  let html = `<div class="summary ${bad || r.final_ok === false ? "bad" : ""}">${parts.map((p) => `<p>${escapeHtml(p)}</p>`).join("")}</div>`;
  if (bad) html += hintCard(r);
  resultEl.innerHTML = html;
  wireHintCard(r);
}

function hintCard(r) {
  const s = t();
  const m = r.mistake;
  const title = m.abstain ? s.unsure : m.name;
  let conf = "";
  if (m.verified) {
    conf = `<p class="conf"><span class="tag ok">${escapeHtml(s.verified)}</span> ${escapeHtml(s.verifiedNote(r.first_wrong))}</p>`;
  } else if (!m.abstain) {
    conf = `<p class="conf"><span class="tag">${escapeHtml(s.likely)}</span> ${escapeHtml(s.confidence(Math.round(m.confidence * 100)))}</p>`;
  }
  const hints = r.hints.slice(0, state.hintLevel).map((h) => `<li>${withFormulas(h)}</li>`).join("");
  const more = state.hintLevel < 3 ? `<button class="ghost" id="more">${escapeHtml(s.moreHint)}</button>` : "";
  let reveal = "";
  if (state.revealed && r.correction) {
    reveal = `<p>${escapeHtml(s.correction)}<br><span class="fix" dir="ltr" data-math="${escapeHtml(r.correction)}">${escapeHtml(pretty(r.correction))}</span></p>`;
  } else if (r.correction) {
    const left = Math.max(0, 3 - state.tries);
    reveal = state.confirming
      ? `<span class="note">${escapeHtml(s.sure)}</span> <button class="ghost" id="yes">${escapeHtml(s.yesShow)}</button>`
      : `<button class="ghost" id="show">${escapeHtml(s.showMe)}</button>` +
        (left > 0 ? ` <span class="note">${escapeHtml(s.triesLeft(left))}</span>` : "");
  }
  let practiseRow = "";
  if (!m.abstain && m.label !== "other") {
    const topic = state.curriculum?.labels[m.label];
    const ch = topic && state.curriculum.topics[topic];
    const chapters = ch ? `<span class="note">${escapeHtml(s.chapters)}: C — ${escapeHtml(ch.C.join(", "))} · D — ${escapeHtml(ch.D.join(", "))}</span>` : "";
    practiseRow = `<div class="buttons practise-row"><button class="primary small" id="practise" data-label="${m.label}">${escapeHtml(s.practise)}</button>${chapters}</div>`;
  }
  return `<article class="hint">
    <h3>${escapeHtml(title)}</h3>${conf}
    <ol>${hints}</ol>
    <p class="note">${escapeHtml(s.fixIt(r.first_wrong + 1))}</p>
    <div class="buttons">${more}${reveal}</div>
    ${practiseRow}
  </article>`;
}

function wireHintCard(r) {
  for (const el of resultEl.querySelectorAll("[data-math]")) renderMath(el, el.dataset.math);
  $("#more")?.addEventListener("click", () => {
    state.hintLevel = Math.min(3, state.hintLevel + 1);
    showResult(r);
  });
  $("#show")?.addEventListener("click", () => {
    if (state.tries >= 3) state.revealed = true;
    else state.confirming = true;
    showResult(r);
  });
  $("#practise")?.addEventListener("click", (e) => startExercise(e.target.dataset.label));
  $("#yes")?.addEventListener("click", () => {
    state.revealed = true;
    state.confirming = false;
    showResult(r);
  });
}

async function runCheck() {
  checkBtn.disabled = true;
  const r = await analyze(state.lines, state.lang);
  checkBtn.disabled = false;
  if (!r.crashed && r.first_wrong !== null) {
    const key = `${r.first_wrong}`;
    const text = state.lines[r.first_wrong];
    if (state.wrongKey && state.wrongKey.index === key && state.wrongKey.text !== text) state.tries += 1;
    if (!state.wrongKey || state.wrongKey.index !== key) {
      state.tries = 0;
      state.hintLevel = 1;
      state.revealed = false;
    }
    state.wrongKey = { index: key, text };
  } else {
    state.wrongKey = null;
    state.tries = 0;
    state.hintLevel = 1;
    state.revealed = false;
  }
  state.confirming = false;
  state.last = r;
  showResult(r);
  if (!r.crashed && state.lines.filter((x) => x.trim()).length >= 2) {
    const m = r.mistake;
    await progress.record({
      t: Date.now(),
      topic: topicOf(r),
      clean: r.first_wrong === null && r.final_ok !== false && !r.lines.some((l) => l.verdict === "cant_check"),
      label: m && !m.abstain ? m.label : null,
      verified: !!m?.verified,
      exercise: !!state.exercise,
    });
    renderProgress();
  }
}

/** The curriculum topic of a checked solution: from its mistake, else from what it contains. */
function topicOf(r) {
  const m = r.mistake;
  if (m && !m.abstain && state.curriculum?.labels[m.label]) return state.curriculum.labels[m.label];
  if (r.lines.some((l) => l.kind === "deriv" || l.kind === "fundef")) return "derivatives";
  if (state.lines.some((x) => /e\^|ln|\^\s*\(/.test(x))) return "exponents";
  return "algebra";
}

function startExercise(label) {
  const e = practice(label);
  if (!e) return;
  setLines([e.line, ""]);
  state.exercise = e;
  showExercise();
  linesEl.querySelectorAll(".entry")[1]?.focus();
}

function showExercise() {
  const box = $("#exercise");
  if (!state.exercise) {
    box.hidden = true;
    return;
  }
  const s = t();
  box.hidden = false;
  box.innerHTML = `<span class="tag ok">${escapeHtml(s.exercise)}</span> ${escapeHtml(s.tasks[state.exercise.task])} <bdi dir="ltr" class="mono">${escapeHtml(pretty(state.exercise.line))}</bdi>`;
}

async function renderProgress() {
  const s = t();
  const body = $("#progress-body");
  const sum = progress.summarize(await progress.all());
  if (!sum.total) {
    body.innerHTML = `<p class="note">${escapeHtml(s.progressEmpty)}</p>`;
    return;
  }
  const pct = (x) => Math.round(x * 100);
  const trend = sum.before !== null ? s.improving(pct(sum.recent), pct(sum.before)) : sum.recent !== null ? s.steady(pct(sum.recent)) : "";
  const recurring = sum.recurring.slice(0, 4).map(([l, n]) =>
    `<li><span>${escapeHtml(labelName(l))} × ${n}</span> <button class="ghost small" data-practise="${l}">${escapeHtml(s.practise)}</button></li>`).join("");
  const topics = Object.entries(sum.topics).map(([k, v]) =>
    `<li><span>${escapeHtml(s.topicNames[k] || k)}</span> <span class="tag ${v.mastered ? "ok" : ""}">${escapeHtml(v.mastered ? s.mastered : s.needsWork)}</span> <span class="note">${v.clean}/${v.tries}</span></li>`).join("");
  body.innerHTML = `<p>${escapeHtml(s.progressChecks(sum.total, sum.clean))} ${escapeHtml(trend)}</p>
    ${recurring ? `<h4>${escapeHtml(s.progressRecurring)}</h4><ul class="plist">${recurring}</ul>` : ""}
    <h4>${escapeHtml(s.progressTopics)}</h4><ul class="plist">${topics}</ul>
    <button class="ghost small" id="clear-history">${escapeHtml(s.clearHistory)}</button>`;
  for (const b of body.querySelectorAll("[data-practise]")) b.addEventListener("click", () => startExercise(b.dataset.practise));
  $("#clear-history").addEventListener("click", async () => {
    await progress.clear();
    renderProgress();
  });
}

/** A misconception's name in the current language, as the engine gives it in hints. */
const labelNames = {};
function labelName(l) {
  if (!labelNames[state.lang] && api_ready) labelNames[state.lang] = names(state.lang);
  return labelNames[state.lang]?.[l] || l;
}

function setLines(lines) {
  state.exercise = null;
  showExercise();
  state.lines = lines.length ? [...lines] : [""];
  state.last = null;
  state.wrongKey = null;
  state.tries = 0;
  state.hintLevel = 1;
  state.revealed = false;
  resultEl.hidden = true;
  renderLines();
}

async function updateOfflineBadge() {
  const badge = $("#offline");
  if (!api_ready) {
    badge.textContent = t().loading;
    return;
  }
  let cached = false;
  try {
    cached = !!(await caches.match("model/khatwa.mbai"));
  } catch {}
  badge.textContent = cached ? t().ready : t().notReady;
  badge.classList.toggle("on", cached);
}

let api_ready = false;

async function main() {
  for (const b of document.querySelectorAll(".langs button")) {
    b.addEventListener("click", () => {
      state.lang = b.dataset.lang;
      try { localStorage.setItem("khatwa.lang", state.lang); } catch {}
      // Hints come from the engine in the chosen language: analyze again, keeping the hint state.
      if (state.last && !state.last.crashed && api_ready) {
        analyze(state.lines, state.lang).then((r) => {
          state.last = r;
          applyLang();
        });
      } else {
        applyLang();
      }
    });
  }
  $("#add").addEventListener("click", () => {
    state.lines.push("");
    renderLines(state.lines.length - 1);
  });
  $("#clear").addEventListener("click", () => {
    $("#examples").value = "";
    setLines([""]);
    linesEl.querySelector(".entry").focus();
  });
  $("#examples").addEventListener("change", (e) => {
    const ex = state.examples.find((x) => x.id === e.target.value);
    if (ex) setLines(ex.lines);
  });
  checkBtn.addEventListener("click", runCheck);

  state.examples = await fetch("examples.json").then((r) => r.json()).catch(() => []);
  state.curriculum = await fetch("curriculum.json").then((r) => r.json()).catch(() => null);
  applyLang();
  if (state.examples[0]) {
    $("#examples").value = state.examples[0].id;
    setLines(state.examples[0].lines);
  } else {
    renderLines();
  }
  await load();
  if (window.katex) renderLines();
  api_ready = true;
  renderProgress();
  checkBtn.disabled = false;
  if ("serviceWorker" in navigator) {
    try {
      await navigator.serviceWorker.register("sw.js");
      await navigator.serviceWorker.ready;
    } catch {}
  }
  updateOfflineBadge();
  setTimeout(updateOfflineBadge, 2500);
}

main();
