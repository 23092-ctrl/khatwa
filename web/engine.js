// Loads KHATWA's WebAssembly engine and model, and runs analyses. If the engine aborts (it
// does on numbers too large to compute exactly), a fresh instance is started and the caller
// gets { crashed: true } instead of an exception.

let wasmModule = null;
let modelBytes = null;
let api = null;

async function instantiate() {
  const instance = await WebAssembly.instantiate(wasmModule, {});
  const e = instance.exports;
  const put = (bytes) => {
    const p = e.kh_alloc(bytes.length);
    new Uint8Array(e.memory.buffer, p, bytes.length).set(bytes);
    return p;
  };
  const loaded = e.kh_load_model(put(modelBytes), modelBytes.length) === 1;
  api = {
    loaded,
    analyze(text, lang) {
      const b = new TextEncoder().encode(text);
      const r = e.kh_analyze(put(b), b.length, lang);
      const ptr = Number(r >> 32n);
      const len = Number(r & 0xffffffffn);
      const json = new TextDecoder().decode(new Uint8Array(e.memory.buffer, ptr, len).slice());
      e.kh_free(ptr, len);
      return JSON.parse(json);
    },
    names(lang) {
      const r = e.kh_names(lang);
      const ptr = Number(r >> 32n);
      const len = Number(r & 0xffffffffn);
      const json = new TextDecoder().decode(new Uint8Array(e.memory.buffer, ptr, len).slice());
      e.kh_free(ptr, len);
      return JSON.parse(json);
    },
    practice(code, seed) {
      const b = new TextEncoder().encode(code);
      const r = e.kh_practice(put(b), b.length, seed >>> 0);
      const ptr = Number(r >> 32n);
      const len = Number(r & 0xffffffffn);
      const json = new TextDecoder().decode(new Uint8Array(e.memory.buffer, ptr, len).slice());
      e.kh_free(ptr, len);
      return JSON.parse(json);
    },
  };
}

export async function load() {
  const [w, m] = await Promise.all([
    fetch("khatwa.wasm").then((r) => r.arrayBuffer()),
    fetch("model/khatwa.mbai").then((r) => r.arrayBuffer()),
  ]);
  wasmModule = await WebAssembly.compile(w);
  modelBytes = new Uint8Array(m);
  await instantiate();
  return api.loaded;
}

const LANG = { en: 0, fr: 1, ar: 2 };

export async function analyze(lines, lang) {
  try {
    return api.analyze(lines.join("\n"), LANG[lang] ?? 0);
  } catch (err) {
    await instantiate();
    return { crashed: true };
  }
}

/** A fresh exercise for a misconception: { task, line, label } or null. */
export function practice(code) {
  try {
    return api.practice(code, Math.floor(Math.random() * 2 ** 32));
  } catch {
    return null;
  }
}

/** Misconception names in a language: { code: name }. */
export function names(lang) {
  try {
    return api.names(LANG[lang] ?? 0);
  } catch {
    return {};
  }
}
