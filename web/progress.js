// The student's learning history, kept on this device only (IndexedDB). If storage is not
// available (private window, blocked), it is kept in memory for the session.
const DB = "khatwa";
const STORE = "checks";
let memory = [];

function open() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE, { autoIncrement: true });
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export async function record(entry) {
  memory.push(entry);
  try {
    const db = await open();
    await new Promise((res, rej) => {
      const tx = db.transaction(STORE, "readwrite");
      tx.objectStore(STORE).add(entry);
      tx.oncomplete = res;
      tx.onerror = () => rej(tx.error);
    });
  } catch {}
}

export async function all() {
  try {
    const db = await open();
    return await new Promise((res, rej) => {
      const req = db.transaction(STORE).objectStore(STORE).getAll();
      req.onsuccess = () => res(req.result);
      req.onerror = () => rej(req.error);
    });
  } catch {
    return memory;
  }
}

export async function clear() {
  memory = [];
  try {
    const db = await open();
    db.transaction(STORE, "readwrite").objectStore(STORE).clear();
  } catch {}
}

/** Totals, recurring mistakes, and per-topic mastery (3 clean solutions among the last 5). */
export function summarize(entries) {
  const byLabel = {};
  const byTopic = {};
  for (const e of entries) {
    if (e.label && e.label !== "other") byLabel[e.label] = (byLabel[e.label] || 0) + 1;
    (byTopic[e.topic] ||= []).push(e.clean);
  }
  const topics = Object.fromEntries(
    Object.entries(byTopic).map(([k, v]) => {
      const last = v.slice(-5);
      return [k, { tries: v.length, clean: v.filter(Boolean).length, mastered: last.filter(Boolean).length >= 3 }];
    }),
  );
  const rate = (xs) => (xs.length ? xs.filter((e) => e.clean).length / xs.length : null);
  return {
    total: entries.length,
    clean: entries.filter((e) => e.clean).length,
    recurring: Object.entries(byLabel).sort((a, b) => b[1] - a[1]),
    topics,
    recent: rate(entries.slice(-5)),
    before: rate(entries.slice(-10, -5)),
  };
}
