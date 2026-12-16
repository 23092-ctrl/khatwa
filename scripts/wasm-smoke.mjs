// Loads web/khatwa.wasm and the model like the page does, analyzes the demo solution, then
// checks that an engine abort (a number too large) is survived by starting a fresh instance.
import { readFileSync } from "node:fs";

const wasmBytes = readFileSync(new URL("../web/khatwa.wasm", import.meta.url));
const modelBytes = readFileSync(new URL("../web/model/khatwa.mbai", import.meta.url));

async function start() {
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  const e = instance.exports;
  const put = (bytes) => {
    const p = e.kh_alloc(bytes.length);
    new Uint8Array(e.memory.buffer, p, bytes.length).set(bytes);
    return p;
  };
  if (e.kh_load_model(put(modelBytes), modelBytes.length) !== 1) throw new Error("model did not load");
  return (text, lang = 0) => {
    const b = new TextEncoder().encode(text);
    const r = e.kh_analyze(put(b), b.length, lang);
    const ptr = Number(r >> 32n), len = Number(r & 0xffffffffn);
    return JSON.parse(new TextDecoder().decode(new Uint8Array(e.memory.buffer, ptr, len)));
  };
}

let analyze = await start();
const r = analyze("3(x-2)=10\n3x-2=10\n3x=12\nx=4");
console.assert(r.first_wrong === 1, "first_wrong", r.first_wrong);
console.assert(r.mistake.label === "distrib_first", "label", r.mistake);
console.log("demo:", r.mistake.label, r.mistake.confidence, "|", r.hints[0]);

let trapped = false;
try {
  analyze("(10^30)^(10^30)=x\nx=1");
} catch (err) {
  trapped = true;
}
console.log("huge number:", trapped ? "trapped, restarting" : "handled without a trap");
analyze = await start();
console.assert(analyze("2x=4\nx=2").first_wrong === null, "after restart");
console.log("after restart: ok");
