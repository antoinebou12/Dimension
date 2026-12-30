// The scene tree: roots in groups, children below their parents. Rows keep their elements.
import { act, onState, state } from "./bridge.js";
import { objectMenu } from "./commands.js";
import { h, iconButton, setAttr, setIcon, setText } from "./dom.js";
import { icon } from "./icons.js";
import { showMenu } from "./menu.js";

const GROUPS = [["light", "Lights", "light"], ["environment", "Environment", "ground"], ["rigid", "Bodies", "cube"], ["mesh", "Models", "mesh"], ["soft", "Soft", "soft"], ["fluid", "Fluids", "water"], ["joint", "Joints", "joint"], ["decal", "Decals", "decal"], ["empty", "Folders", "folder"]];
const folded = new Set();
const rows = new Map();
const heads = new Map();
let query = "";
let focused = null;
let anchor = null;
let order = [];
let list, total;

export function buildTree() {
  const search = h("input", { class: "input", type: "search", placeholder: "Search the scene", "aria-label": "Search the scene" });
  search.addEventListener("input", () => { query = search.value.trim().toLowerCase(); render(state()); });
  total = h("span", { class: "num badge", testid: "tree-count" });
  list = h("div", { class: "tree", role: "tree", "aria-label": "Scene", "aria-multiselectable": "true", testid: "tree", tabIndex: -1 });
  list.addEventListener("keydown", onKey);
  list.addEventListener("dragover", (event) => { if (dragging && !event.target.closest(".row")) event.preventDefault(); });
  list.addEventListener("drop", (event) => { if (dragging && !event.target.closest(".row")) act({ type: "reparent", id: dragging, parent: null }); });
  list.addEventListener("click", (event) => event.target === list && act({ type: "select", ids: [] }));
  const all = iconButton("chevron-down", "Fold or unfold all", () => {
    const keys = [...GROUPS.map(([g]) => g), ...state().tree.filter((n) => state().tree.some((c) => c.parent === n.id)).map((n) => n.id)];
    if (folded.size) folded.clear();
    else keys.forEach((k) => folded.add(k));
    render(state());
  }, { small: true });
  onState((s, changed) => {
    if (changed("space")) { folded.clear(); focused = anchor = null; }
    if (changed("tree", "space")) render(s);
    if (changed("selection", "tree")) mark(s);
  });
  return h("section", { class: "slab panel", "aria-label": "Scene tree", testid: "tree-panel" },
    h("header", {}, icon("tree", "tint"), h("h2", { text: "Scene" }), total, h("label", { class: "search grow" }, icon("search", "s"), search), all), list);
}

function render(s) {
  setText(total, s.tree.length);
  const children = Map.groupBy(s.tree, (n) => n.parent);
  const known = new Set(s.tree.map((n) => n.id));
  const hit = (n) => !query || n.name.toLowerCase().includes(query) || n.kind.includes(query);
  const inside = (n) => hit(n) || (children.get(n.id) ?? []).some(inside);
  const elements = [];
  order = [];
  const walk = (n, level) => {
    if (query && !inside(n)) return;
    const kids = children.get(n.id) ?? [];
    const open = !folded.has(n.id) || !!query;
    elements.push(rowOf(n, level, kids.length ? open : null));
    order.push(n.id);
    if (open) for (const kid of kids) walk(kid, level + 1);
  };
  for (const [group, label, name] of GROUPS) {
    const roots = s.tree.filter((n) => n.group === group && (n.parent === null || !known.has(n.parent)));
    if (!roots.some((n) => !query || inside(n))) continue;
    const open = !folded.has(group) || !!query;
    elements.push(headOf(group, label, name, roots.length, open));
    if (open) for (const n of roots) walk(n, 1);
  }
  if (!elements.length) elements.push(h("p", { class: "empty", text: query ? "Nothing has this name" : "The scene is empty. Press + to add something." }));
  for (const [id, row] of rows) if (!known.has(id)) { row.el.remove(); rows.delete(id); }
  let at = list.firstChild;
  for (const el of elements) {
    if (el === at) at = at.nextSibling;
    else list.insertBefore(el, at);
  }
  while (at) { const next = at.nextSibling; at.remove(); at = next; }
  if (!order.includes(focused)) focused = order[0] ?? null;
  for (const [id, row] of rows) row.el.tabIndex = id === focused ? 0 : -1;
}

function fold(key) {
  if (!folded.delete(key)) folded.add(key);
  render(state());
  mark(state());
}

function headOf(group, label, name, n, open) {
  if (!heads.has(group)) heads.set(group, h("button", { type: "button", class: "group-head", tabIndex: -1, data: { group }, onclick: () => fold(group) }, icon("chevron-down", "s fold"), icon(name, "s tint"), h("span", { text: label }), h("b", { class: "num" })));
  const el = heads.get(group);
  setAttr(el, "aria-expanded", open);
  setAttr(el, "aria-label", `${open ? "Fold" : "Unfold"} ${label}`);
  setText(el.lastChild, n);
  return el;
}

let dragging = null;
function makeRow(id) {
  const foldButton = h("button", { type: "button", class: "fold-button", tabIndex: -1, "aria-hidden": "true", onclick: (e) => { e.stopPropagation(); fold(id); } }, icon("chevron-down", "s fold"));
  const name = h("span", { class: "name" });
  const color = h("i", { class: "dot" });
  const eye = iconButton("eye", "Hide", (e) => { e.stopPropagation(); act({ type: "show", id, value: !row.node.visible }); }, { small: true, tabIndex: -1, class: "act eye" });
  const lock = iconButton("unlock", "Lock", (e) => { e.stopPropagation(); act({ type: "lock", id, value: !row.node.locked }); }, { small: true, tabIndex: -1, class: "act lock" });
  const el = h("div", { class: "row", role: "treeitem", draggable: true, data: { id } }, foldButton, icon("cube", "tint"), name, color, lock, eye);
  const row = { el, node: null, name };
  el.addEventListener("click", (event) => select(id, event));
  el.addEventListener("dblclick", (event) => !event.target.closest("button") && renameInTree(id));
  el.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    if (!state().selection.includes(id)) act({ type: "select", ids: [id] });
    showMenu(objectMenu(), { x: event.clientX, y: event.clientY }, { label: row.node.name });
  });
  el.addEventListener("dragstart", (event) => { dragging = id; event.dataTransfer.effectAllowed = "move"; event.dataTransfer.setData("text/plain", row.node.name); el.classList.add("dragged"); });
  el.addEventListener("dragend", () => { dragging = null; el.classList.remove("dragged"); });
  el.addEventListener("dragover", (event) => { if (dragging && dragging !== id) { event.preventDefault(); el.classList.add("target"); } });
  el.addEventListener("dragleave", () => el.classList.remove("target"));
  el.addEventListener("drop", (event) => {
    event.preventDefault();
    el.classList.remove("target");
    if (dragging && dragging !== id) act({ type: "reparent", id: dragging, parent: id });
  });
  return row;
}

function rowOf(n, level, open) {
  if (!rows.has(n.id)) rows.set(n.id, makeRow(n.id));
  const row = rows.get(n.id);
  const { el } = row;
  if (row.node !== n) {
    const [, tint, name, color, lock, eye] = el.children;
    if (tint.dataset.icon !== n.icon) tint.replaceWith(icon(n.icon, "tint"));
    if (name === row.name) setText(name, n.name);
    color.style.background = n.color;
    setIcon(eye, n.visible ? "eye" : "eye-off");
    setAttr(eye, "aria-label", n.visible ? "Hide" : "Show");
    eye.dataset.tip = n.visible ? "Hide" : "Show";
    setIcon(lock, n.locked ? "lock" : "unlock");
    setAttr(lock, "aria-label", n.locked ? "Unlock" : "Lock");
    lock.dataset.tip = n.locked ? "Unlock" : "Lock";
    el.classList.toggle("hidden-node", !n.visible);
    el.classList.toggle("locked", n.locked);
    el.dataset.group = n.group;
    setAttr(el, "aria-label", n.name);
    row.node = n;
  }
  setAttr(el, "aria-level", level);
  el.style.setProperty("--level", level);
  if (open === null) el.removeAttribute("aria-expanded");
  else setAttr(el, "aria-expanded", open);
  return el;
}

function mark(s) {
  const chosen = new Set(s.selection);
  for (const [id, { el }] of rows) setAttr(el, "aria-selected", chosen.has(id));
  if (s.selection.length === 1 && !list.contains(document.activeElement)) {
    setFocus(s.selection[0], false);
    rows.get(s.selection[0])?.el.scrollIntoView({ block: "nearest" });
  }
}

function select(id, event) {
  setFocus(id, false);
  if (event.shiftKey && anchor !== null && order.includes(anchor)) {
    const [a, b] = [order.indexOf(anchor), order.indexOf(id)].sort((x, y) => x - y);
    act({ type: "select", ids: order.slice(a, b + 1), mode: event.ctrlKey || event.metaKey ? "add" : "replace" });
    return;
  }
  anchor = id;
  act({ type: "select", ids: [id], mode: event.ctrlKey || event.metaKey ? "toggle" : "replace" });
}

function setFocus(id, focus = true) {
  if (!rows.has(id)) return;
  if (focused !== null && rows.has(focused)) rows.get(focused).el.tabIndex = -1;
  focused = id;
  const { el } = rows.get(id);
  el.tabIndex = 0;
  if (focus) { el.focus({ preventScroll: true }); el.scrollIntoView({ block: "nearest" }); }
}

function onKey(event) {
  const row = event.target.closest(".row");
  if (!row || event.target.tagName === "INPUT") return;
  const id = Number(row.dataset.id);
  const at = order.indexOf(id);
  const node = rows.get(id).node;
  const open = row.getAttribute("aria-expanded");
  const step = (to) => {
    if (to < 0 || to >= order.length) return;
    setFocus(order[to]);
    if (event.shiftKey) act({ type: "select", ids: [order[to]], mode: "add" });
    else if (!event.ctrlKey && !event.metaKey) { anchor = order[to]; act({ type: "select", ids: [order[to]] }); }
  };
  const handled = {
    ArrowDown: () => step(at + 1),
    ArrowUp: () => step(at - 1),
    Home: () => step(0),
    End: () => step(order.length - 1),
    ArrowRight: () => (open === "false" ? fold(id) : open === "true" && step(at + 1)),
    ArrowLeft: () => (open === "true" ? fold(id) : node.parent !== null && setFocus(node.parent)),
    Enter: () => { act({ type: "select", ids: [id] }); act({ type: "view", name: "focus" }); },
    " ": () => act({ type: "select", ids: [id], mode: "toggle" }),
    F2: () => renameInTree(id),
  }[event.key];
  if (!handled) return;
  event.preventDefault();
  event.stopPropagation();
  handled();
}

/** Turns the name of a row into a text field. */
export function renameInTree(id) {
  const row = rows.get(id);
  if (!row || row.el.querySelector("input")) return;
  const input = h("input", { class: "input", type: "text", value: row.node.name, "aria-label": "New name", testid: "rename" });
  let done = false;
  const finish = (keep) => {
    if (done) return;
    done = true;
    const name = input.value.trim();
    input.replaceWith(row.name);
    setText(row.name, row.node.name);
    row.el.draggable = true;
    if (keep && name && name !== row.node.name) act({ type: "rename", id, name });
    setFocus(id);
  };
  input.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.key === "Enter") finish(true);
    if (event.key === "Escape") finish(false);
  });
  input.addEventListener("blur", () => finish(true));
  for (const type of ["click", "dblclick"]) input.addEventListener(type, (event) => event.stopPropagation());
  row.el.draggable = false;
  row.name.replaceWith(input);
  input.focus();
  input.select();
}
