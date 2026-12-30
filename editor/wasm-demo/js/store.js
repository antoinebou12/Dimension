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
  let list = [entry, ...recent().filter((r) => r.space !== entry.space || r.name !== entry.name)].slice(0, 5);
  while (list.length && !write(RECENT, list)) list = list.slice(0, -1);
  return list.length > 0;
}

/** The scene of this tab, for a reload. Other tabs and new visits do not see it. */
export const draft = {
  keep: (json) => { try { sessionStorage.setItem(KEY, json); } catch { sessionStorage.removeItem(KEY); } },
  read: () => { try { return sessionStorage.getItem(KEY); } catch { return null; } },
};

export const theme = () => document.documentElement.dataset.theme;
export function setTheme(name) {
  document.documentElement.dataset.theme = name;
  try {
    localStorage.setItem("mathlib-demo-theme", name);
  } catch { /* stays for this visit */ }
}
