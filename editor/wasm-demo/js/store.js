// What the page remembers between visits. Storage can be off or full; then it just forgets.
const KEY = "dimension-studio";

function read(key, fallback) {
  try {
    return JSON.parse(localStorage.getItem(key)) ?? fallback;
  } catch {
    return fallback;
  }
}
function write(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

const settings = read(KEY, {});
export const remembered = (name, fallback) => settings[name] ?? fallback;
export function remember(name, value) {
  settings[name] = value;
  write(KEY, settings);
}

const RECENT = `${KEY}-recent`;
export const recent = () => read(RECENT, []);
/** Keeps the last scenes, newest first. Drops the oldest until they fit. Returns false if none fits. */
export function keepRecent(entry) {
  let list = [entry, ...recent().filter((r) => r.id !== entry.id)].slice(0, 8);
  while (list.length && !write(RECENT, list)) list = list.slice(0, -1);
  return list.length > 0;
}

/** Larger scenes than the small storage takes. */
async function shelf(mode, work) {
  const base = await new Promise((done, fail) => {
    const opening = indexedDB.open(KEY, 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore("scenes");
    opening.onsuccess = () => done(opening.result);
    opening.onerror = () => fail(opening.error);
  });
  try {
    return await new Promise((done, fail) => {
      const request = work(base.transaction("scenes", mode).objectStore("scenes"));
      request.onsuccess = () => done(request.result);
      request.onerror = () => fail(request.error);
    });
  } finally {
    base.close();
  }
}

/** The scene of each space, `{id, space, name, json, when, own}`, for a reload of this tab and for the next visit. */
export const kept = {
  /** False if no storage of the browser takes it. */
  async write(entry) {
    const key = `${KEY}-scene-${entry.space}`;
    try { sessionStorage.setItem(key, JSON.stringify(entry)); } catch { sessionStorage.removeItem(key); }
    let list = recent();
    // The present scene matters more than the old ones.
    while (!write(key, entry)) {
      if (!list.length) {
        write(key, { ...entry, json: null });
        return shelf("readwrite", (s) => s.put(entry, entry.space)).then(() => true, () => false);
      }
      list = list.slice(0, -1);
      write(RECENT, list);
    }
    return true;
  },
  /** `here` prefers the scene of this tab to that of the last visit. */
  async read(space, here) {
    const key = `${KEY}-scene-${space}`;
    let entry = null;
    try { entry = here ? JSON.parse(sessionStorage.getItem(key)) : null; } catch { /* storage is off */ }
    entry ??= read(key, null);
    if (entry && !entry.json) entry = await shelf("readonly", (s) => s.get(space)).catch(() => null);
    return entry ?? null;
  },
};

export const theme = () => document.documentElement.dataset.theme;
export function setTheme(name) {
  document.documentElement.dataset.theme = name;
  try {
    localStorage.setItem("mathlib-demo-theme", name);
  } catch { /* stays for this visit */ }
}
