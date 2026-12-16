// Records the screen scenes of the demo video from the live site, in Chromium (playwright-core),
// through Chromium's screencast: every frame the browser paints, with its timestamp. Each scene
// is its own recording: OUT/<scene>/NNNNN.jpg and OUT/<scene>/frames.txt (ffmpeg concat list).
//
//   node record.mjs OUT_DIR [URL]
import { chromium } from "playwright-core";
import { writeFileSync, mkdirSync } from "node:fs";

const out = process.argv[2];
const url = process.argv[3] || "https://23092-ctrl.github.io/khatwa/";
const browser = await chromium.launch({ executablePath: "/usr/bin/chromium" });
const marks = {};
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function scene(name, fn) {
  const ctx = await browser.newContext({
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: 1,
    colorScheme: "light",
    locale: "en-US",
  });
  const page = await ctx.newPage();
  await page.goto(url);
  await page.addStyleTag({ content: "html { zoom: 1.75 } .how, .foot a { display: none }" });
  await page.waitForFunction(() => !document.querySelector("#check").disabled, null, { timeout: 60000 });
  await wait(300);
  const dir = `${out}/${name}`;
  mkdirSync(dir, { recursive: true });
  const frames = [];
  const cdp = await ctx.newCDPSession(page);
  cdp.on("Page.screencastFrame", async (f) => {
    const file = `${String(frames.length).padStart(5, "0")}.jpg`;
    writeFileSync(`${dir}/${file}`, Buffer.from(f.data, "base64"));
    frames.push([file, Date.now() / 1000]); // arrival time: same clock as the scene's start and end
    await cdp.send("Page.screencastFrameAck", { sessionId: f.sessionId }).catch(() => {});
  });
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 92, maxWidth: 1920, maxHeight: 1080 });
  const start = Date.now() / 1000;
  await fn(page, ctx);
  const end = Date.now() / 1000;
  await cdp.send("Page.stopScreencast").catch(() => {});
  // A concat list: each frame shown from its arrival until the next one; the first from the
  // scene's start, the last until its end.
  const lines = [];
  for (let i = 0; i < frames.length; i++) {
    const from = i === 0 ? start : frames[i][1];
    const to = i + 1 < frames.length ? frames[i + 1][1] : end;
    lines.push(`file '${frames[i][0]}'`, `duration ${Math.max(0.034, to - from).toFixed(3)}`);
  }
  // ffmpeg's concat demuxer drops the last entry's duration: repeat the last frame, briefly.
  if (frames.length) lines.push(`file '${frames[frames.length - 1][0]}'`, "duration 0.034");
  writeFileSync(`${dir}/frames.txt`, lines.join("\n") + "\n");
  marks[name] = { frames: frames.length, seconds: +(end - start).toFixed(2) };
  await ctx.close();
}

async function typeLines(page, lines, delay = 70) {
  const entries = () => page.$$(".entry");
  for (let i = 0; i < lines.length; i++) {
    const e = (await entries())[i];
    await e.type(lines[i], { delay });
    if (i < lines.length - 1) await page.keyboard.press("Enter");
  }
}

/** Types lines starting at row `start` (Enter adds the next row). */
async function typeFrom(page, start, lines, delay = 70) {
  for (let i = 0; i < lines.length; i++) {
    const e = (await page.$$(".entry"))[start + i];
    await e.click();
    await e.type(lines[i], { delay });
    if (i < lines.length - 1) await page.keyboard.press("Enter");
  }
}

const french = (page) => page.click('button[data-lang="fr"]');
const center = (page, sel) => page.evaluate((s) => document.querySelector(s)?.scrollIntoView({ block: "center", behavior: "smooth" }), sel);

// 03: in French, a student types a solution and checks it.
await scene("s03", async (page) => {
  await french(page);
  await page.click("#clear");
  await typeLines(page, ["3(x-2)=10", "3x-2=10", "3x=12", "x=4"]);
  await wait(600);
  await page.click("#check");
  await wait(4000);
  await center(page, ".summary");
  await wait(6500);
});

// 04: the verified diagnosis and the three hint levels.
await scene("s04", async (page) => {
  await french(page);
  await page.click("#check");
  await center(page, ".hint");
  await wait(4500);
  await page.click("#more");
  await wait(4000);
  await page.click("#more");
  await wait(4500);
});

// 05: practise the mistake. The exercise comes from the engine; the script solves it like a
// student would, for the first template it recognises (a(x + b) = c).
await scene("s05", async (page) => {
  await french(page);
  await page.click("#check");
  await center(page, ".hint");
  await wait(2000);
  let m = null;
  for (let k = 0; k < 40 && !m; k++) {
    await page.click("#practise").catch(() => {});
    const line = await page.$eval(".entry", (e) => e.value);
    m = line.match(/^(-?\d*)\(x([+-]\d+)\)=(-?\d+)$/);
    if (!m) {
      await page.selectOption("#examples", "distrib");
      await page.click("#check");
    }
  }
  const a = m[1] === "" ? 1 : m[1] === "-" ? -1 : Number(m[1]);
  const b = Number(m[2]);
  const c = Number(m[3]);
  const gcd = (p, q) => (q ? gcd(q, p % q) : Math.abs(p));
  const num = c - a * b;
  const g = gcd(num, a) || 1;
  let [p, q] = [num / g, a / g];
  if (q < 0) [p, q] = [-p, -q];
  const sum = (k, t) => (k === 0 ? "" : k > 0 ? `+${k}${t}` : `${k}${t}`);
  const co = a === 1 ? "" : a === -1 ? "-" : String(a);
  const first = `${co}x${sum(a * b, "")}=${c}`;
  await center(page, "#exercise");
  await wait(1500);
  await typeFrom(page, 1, [first, `${co}x=${num}`, q === 1 ? `x=${p}` : `x=${p}/${q}`]);
  await wait(500);
  await page.click("#check");
  await wait(1200);
  await center(page, ".summary");
  await wait(4500);
});

// 06: the progress panel (history kept on the device).
await scene("s06", async (page) => {
  await french(page);
  await page.click("#check");
  await wait(800);
  await page.selectOption("#examples", "chain");
  await page.click("#check");
  await wait(800);
  await page.click("#progress-box summary");
  await center(page, "#progress-box");
  await wait(6500);
});

// 07: Arabic.
await scene("s07", async (page) => {
  await page.click("#check");
  await wait(600);
  await page.click('button[data-lang="ar"]');
  await wait(1800);
  await center(page, ".hint");
  await wait(3600);
});

// 08: offline. The banner is a caption for viewers; the network really is cut.
await scene("s08", async (page, ctx) => {
  await french(page);
  await page.waitForFunction(() => document.querySelector("#offline").classList.contains("on"), null, { timeout: 30000 });
  await page.evaluate(() => document.querySelector("#offline").scrollIntoView({ block: "end" }));
  await wait(1500);
  await ctx.setOffline(true);
  const banner = (text) => page.evaluate((t) => {
    const b = document.createElement("div");
    b.textContent = t;
    b.style.cssText = "position:fixed;top:12px;left:50%;transform:translateX(-50%);background:#c8372d;color:#fff;padding:6px 16px;border-radius:999px;font:600 15px system-ui;z-index:9";
    document.body.appendChild(b);
  }, text);
  await banner("Network: OFF");
  await wait(1200);
  await page.reload();
  await page.waitForFunction(() => !document.querySelector("#check").disabled, null, { timeout: 30000 });
  await page.addStyleTag({ content: "html { zoom: 1.75 } .how, .foot a { display: none }" });
  await banner("Network: OFF (reloaded)");
  await page.selectOption("#examples", "fraction");
  await wait(500);
  await page.click("#check");
  await center(page, ".hint");
  await wait(5500);
});

writeFileSync(`${out}/scenes.json`, JSON.stringify(marks, null, 1));
await browser.close();
console.log(marks);
