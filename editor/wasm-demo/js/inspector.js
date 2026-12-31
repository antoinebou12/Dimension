// The properties: a column of tabs, and sections that fold. All fields come from Rust.
import { inspect, onFrame, onState, selected, state } from "./bridge.js";
import { h, iconButton, setAttr, setText } from "./dom.js";
import { fieldList } from "./fields.js";
import { icon } from "./icons.js";
import { remember, remembered } from "./store.js";
import { textureTiles } from "./textures.js";
import { onUv, toggleUv, uvMap, uvOpen } from "./uv.js";

const closed = new Set(remembered("closed", []));
let tabs, title, body, badge, uvButton;
const ABOUT = new Set(["world", "sky", "render", "offline", "debug"]);
let current = "world";
let lastOwn = "object";
let sections = new Map();
let last = 0;

export function buildInspector() {
  tabs = h("div", { class: "tabs", role: "tablist", "aria-label": "Properties", "aria-orientation": "vertical", testid: "tabs" });
  tabs.addEventListener("keydown", (event) => {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    const all = [...tabs.querySelectorAll("button")];
    const next = all[(all.indexOf(document.activeElement) + by + all.length) % all.length];
    next.click();
    next.focus();
  });
  badge = h("span", { class: "head-icon" });
  title = h("h2");
  uvButton = iconButton("uv", "UV map beside the viewport", () => toggleUv(), { small: true, keys: "U", hidden: true, "aria-pressed": "false", testid: "open-uv" });
  onUv(() => renderPanel());
  body = h("div", { class: "sections", role: "tabpanel", tabIndex: -1, testid: "inspector" });
  onState((s, changed) => {
    // Whoever selects something wants to see it. The last tab about an object comes back.
    if (changed("selection") && s.selection.length && ABOUT.has(current)) current = s.tabs.some((t) => t.id === lastOwn) ? lastOwn : "object";
    if (changed("tabs", "selection")) renderTabs(s);
    // The simulation itself does not change the revision, but every setting does, wherever it is changed.
    if (!s.playing || changed("revision", "tabs", "selection", "space")) renderPanel();
  });
  // While the simulation runs, values change at every step. Eight times a second is enough to read them.
  onFrame(() => { if (state().playing && !ABOUT.has(current) && performance.now() - last > 120) renderPanel(true); });
  return h("section", { class: "slab panel inspector", "aria-label": "Properties" }, tabs, h("div", { class: "pane" }, h("header", {}, badge, title, h("span", { class: "grow" }), uvButton), body));
}

export function openTab(id) {
  if (!state().tabs.some((t) => t.id === id)) return false;
  current = id;
  if (!ABOUT.has(id)) lastOwn = id;
  renderTabs(state());
  renderPanel();
  return true;
}

function renderTabs(s) {
  if (!s.tabs.some((t) => t.id === current)) current = s.tabs[0]?.id;
  const parts = [s.tabs.filter((t) => !ABOUT.has(t.id)), s.tabs.filter((t) => ABOUT.has(t.id))].filter((p) => p.length);
  tabs.replaceChildren(...parts.flatMap((part, i) => [i > 0 && h("hr"), ...part.map((t) => h("button", {
    type: "button", role: "tab", "aria-label": t.label, tip: t.label, "aria-selected": String(t.id === current), tabIndex: t.id === current ? 0 : -1, testid: `tab-${t.id}`,
    data: ABOUT.has(t.id) ? {} : { group: selected()[0]?.group ?? "empty" }, onclick: () => openTab(t.id),
  }, icon(t.icon, ABOUT.has(t.id) ? "" : "tint")))]).filter(Boolean));
}

const EXTRAS = { uv: [uvMap("uv")], material: [textureTiles, uvMap("material")] };
const takesTextures = (panel) => panel.sections.some((s) => s.fields.some((f) => f.type === "texture"));

function renderPanel(fresh) {
  last = performance.now();
  const panel = inspect(current, fresh);
  const hasMap = !!panel && (current === "uv" || (current === "material" && takesTextures(panel)));
  uvButton.hidden = !hasMap;
  setAttr(uvButton, "aria-pressed", uvOpen());
  if (!panel) {
    setText(title, "");
    body.replaceChildren(h("p", { class: "empty", text: "Select an object to see its properties" }));
    sections = new Map();
    return;
  }
  const many = state().selection.length;
  const own = !ABOUT.has(current);
  setText(title, own && many > 1 ? `${panel.title} and ${many - 1} more` : panel.title);
  if (badge.firstChild?.dataset.icon !== panel.icon) badge.replaceChildren(icon(panel.icon, "tint"));
  badge.dataset.group = own ? selected()[0]?.group ?? "empty" : "";
  const next = new Map();
  for (const part of panel.sections) {
    const key = `${current}/${part.id}`;
    const section = sections.get(key) ?? makeSection(key, part);
    section.fields(part.fields);
    next.set(key, section);
  }
  // The large map is instead of the small one, which is the last.
  if (hasMap) EXTRAS[current].slice(0, uvOpen() ? -1 : undefined).forEach((make, i) => {
    const key = `${current}/+${i}`;
    next.set(key, sections.get(key) ?? make());
    next.get(key).update();
  });
  if (next.size !== body.childElementCount || [...next].some(([key], i) => body.children[i]?.dataset.key !== key)) {
    const scroll = body.scrollTop;
    for (const [key, s] of next) s.el.dataset.key = key;
    body.replaceChildren(...[...next.values()].map((s) => s.el));
    body.scrollTop = scroll;
  }
  sections = next;
}

/** A part of a panel that folds. It stays folded for the next object. */
export function makeSection(key, part) {
  const inner = h("div", { class: "fields" });
  const head = h("button", { type: "button", class: "section-head", "aria-expanded": String(!closed.has(key)), onclick: () => {
    if (!closed.delete(key)) closed.add(key);
    remember("closed", [...closed]);
    setAttr(head, "aria-expanded", !closed.has(key));
  } }, icon("chevron-down", "s fold"), icon(part.icon, "s"), h("span", { text: part.label }));
  return { el: h("section", { class: "section", testid: `section-${part.id}` }, head, inner), inner, fields: fieldList(inner) };
}
