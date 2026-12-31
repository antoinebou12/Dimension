// The scene tree: roots in groups, children below their parents. Only the rows in sight are in the
// page, so thousands of objects cost as much as twenty.
import { act, nodeOf, onState, state } from "./bridge.js";
import { objectMenu } from "./commands.js";
import { h, iconButton, isPhone, setAttr, setIcon, setText } from "./dom.js";
import { icon } from "./icons.js";
import { showMenu } from "./menu.js";

const GROUPS = [["light", "Lights", "light"], ["environment", "Environment", "ground"], ["rigid", "Bodies", "cube"], ["mesh", "Models", "mesh"], ["soft", "Soft", "soft"], ["fluid", "Fluids", "water"], ["joint", "Joints", "joint"], ["sensor", "Sensors", "lidar"], ["decal", "Decals", "decal"], ["empty", "Folders", "folder"]];
/** Rows above and below what is in sight. */
const SPARE = 12;
const folded = new Set();
/** The elements that are in the page now, by their key. */
const shown = new Map();
let query = "";
let focused = null;
let anchor = null;
/** All entries that are not folded away, `{key, top, height, node | group}`, and the ids of the objects among them. */
let entries = [];
let order = [];
let places = new Map();
let chosen = new Set();
let dragging = null;
let list, room, total, empty;

export function buildTree() {
  const search = h("input", { class: "input", type: "search", placeholder: "Search the scene", "aria-label": "Search the scene" });
  search.addEventListener("input", () => { query = search.value.trim().toLowerCase(); render(state()); list.scrollTop = 0; });
  total = h("span", { class: "num badge", testid: "tree-count" });
  room = h("div", { class: "tree-room", role: "presentation" });
  empty = h("p", { class: "empty", hidden: true });
  list = h("div", { class: "tree", role: "tree", "aria-label": "Scene", "aria-multiselectable": "true", testid: "tree", tabIndex: -1 }, room, empty);
  list.addEventListener("scroll", paint, { passive: true });
  new ResizeObserver(() => entries.length && render(state())).observe(list);
  list.addEventListener("keydown", onKey);
  list.addEventListener("dragover", (event) => { if (dragging && !event.target.closest(".row")) event.preventDefault(); });
  list.addEventListener("drop", (event) => { if (dragging && !event.target.closest(".row")) drop(null); });
  list.addEventListener("click", (event) => { if (event.target === list || event.target === room) act({ type: "select", ids: [] }); });
  const all = iconButton("chevron-down", "Fold or unfold all", () => {
    const parents = new Set(state().tree.map((n) => n.parent));
    if (folded.size) folded.clear();
    else [...GROUPS.map(([g]) => g), ...state().tree.filter((n) => parents.has(n.id)).map((n) => n.id)].forEach((k) => folded.add(k));
    render(state());
  }, { small: true });
  onState((s, changed) => {
    if (changed("space")) { folded.clear(); focused = anchor = null; }
    if (changed("selection")) chosen = new Set(s.selection);
    if (changed("tree", "space")) render(s);
    if (changed("selection", "tree")) mark(s);
  });
  return h("section", { class: "slab panel", "aria-label": "Scene tree", testid: "tree-panel" },
    h("header", {}, icon("tree", "tint"), h("h2", { text: "Scene" }), total, h("label", { class: "search grow" }, icon("search", "s"), search), all), list);
}

/** Finds out which rows there are and where. */
function render(s) {
  const rowHeight = isPhone() ? 36 : 28;
  const headHeight = 28;
  setText(total, s.tree.length);
  const children = Map.groupBy(s.tree, (n) => n.parent);
  const known = new Set(s.tree.map((n) => n.id));
  const hits = query && new Set(s.tree.filter((n) => n.name.toLowerCase().includes(query) || n.kind.includes(query)).flatMap((n) => {
    const line = [n.id];
    for (let up = n.parent; up !== null && known.has(up) && !line.includes(up); up = nodeOf(up)?.parent ?? null) line.push(up);
    return line;
  }));
  entries = [];
  order = [];
  places = new Map();
  let top = 0;
  const put = (entry) => {
    places.set(entry.key, entries.length);
    entries.push({ ...entry, top });
    top += entry.height;
  };
  const walk = (n, level) => {
    if (hits && !hits.has(n.id)) return;
    const kids = children.get(n.id) ?? [];
    const open = !folded.has(n.id) || !!query;
    put({ key: n.id, height: rowHeight, node: n, level, open: kids.length ? open : null });
    order.push(n.id);
    if (open) for (const kid of kids) walk(kid, level + 1);
  };
  const roots = Map.groupBy(s.tree.filter((n) => n.parent === null || !known.has(n.parent)), (n) => n.group);
  for (const [group, title, name] of GROUPS) {
    const own = (roots.get(group) ?? []).filter((n) => !hits || hits.has(n.id));
    if (!own.length) continue;
    const open = !folded.has(group) || !!query;
    put({ key: group, height: headHeight, group, title, name, count: own.length, open });
    if (open) for (const n of own) walk(n, 1);
  }
  empty.hidden = entries.length > 0;
  setText(empty, query ? "Nothing has this name" : "The scene is empty. Press + to add something.");
  room.style.height = `${top}px`;
  if (!places.has(focused)) focused = order[0] ?? null;
  paint();
}

/** Puts the rows in sight into the page, and takes the others out. */
function paint() {
  const low = list.scrollTop, high = low + list.clientHeight;
  let from = 0, to = entries.length;
  while (from < to) {
    const middle = (from + to) >> 1;
    if (entries[middle].top + entries[middle].height < low) from = middle + 1;
    else to = middle;
  }
  while (to < entries.length && entries[to].top < high) to += 1;
  const wanted = new Set();
  for (let i = Math.max(0, from - SPARE); i < Math.min(entries.length, to + SPARE); i++) wanted.add(i);
  // The row with the focus stays, or the keyboard would lose its place. So does one that is dragged.
  const keep = [focused, dragging?.from].filter((key) => key !== null && places.has(key));
  for (const key of keep) wanted.add(places.get(key));
  const keys = new Set([...wanted].map((i) => entries[i].key));
  for (const [key, row] of shown) if (!keys.has(key)) { row.el.remove(); shown.delete(key); }
  let at = room.firstElementChild;
  for (const i of [...wanted].sort((a, b) => a - b)) {
    const entry = entries[i];
    const row = shown.get(entry.key) ?? makeEntry(entry);
    shown.set(entry.key, row);
    row.show(entry);
    if (row.el === at) at = at.nextElementSibling;
    else room.insertBefore(row.el, at);
  }
}

function fold(key) {
  if (!folded.delete(key)) folded.add(key);
  render(state());
}

const makeEntry = (entry) => (entry.group ? makeHead(entry.group) : makeRow(entry.key));
/** Moves an element to its place only if it stands somewhere else. */
const stand = (el, top) => { if (el.dataset.top !== String(top)) { el.dataset.top = top; el.style.top = `${top}px`; } };

function makeHead(group) {
  const label = h("span");
  const number = h("b", { class: "num" });
  const el = h("button", { type: "button", class: "group-head", tabIndex: -1, data: { group }, onclick: () => fold(group) }, icon("chevron-down", "s fold"), icon(GROUPS.find(([g]) => g === group)[2], "s tint"), label, number);
  return { el, show: (entry) => {
    stand(el, entry.top);
    setAttr(el, "aria-expanded", entry.open);
    setAttr(el, "aria-label", `${entry.open ? "Fold" : "Unfold"} ${entry.title}`);
    setText(label, entry.title);
    setText(number, entry.count);
  } };
}

/** What a button of a row acts on: the whole selection if the row belongs to it. */
const along = (id) => (chosen.has(id) && chosen.size > 1 ? [...chosen] : [id]);
export function setAll(type, ids, value) {
  if (ids.length === 1) return act({ type, id: ids[0], value });
  const label = type === "show" ? (value ? "Show" : "Hide") : value ? "Lock" : "Unlock";
  return act({ type: "batch", label, commands: ids.map((id) => ({ type, id, value })) });
}

function makeRow(id) {
  const foldButton = h("button", { type: "button", class: "fold-button", tabIndex: -1, "aria-hidden": "true", onclick: (e) => { e.stopPropagation(); fold(id); } }, icon("chevron-down", "s fold"));
  const name = h("span", { class: "name" });
  const color = h("i", { class: "dot" });
  const eye = iconButton("eye", "Hide", (e) => { e.stopPropagation(); setAll("show", along(id), !row.node.visible); }, { small: true, tabIndex: -1, class: "act eye" });
  const lock = iconButton("unlock", "Lock", (e) => { e.stopPropagation(); setAll("lock", along(id), !row.node.locked); }, { small: true, tabIndex: -1, class: "act lock" });
  const el = h("div", { class: "row", role: "treeitem", draggable: true, data: { id } }, foldButton, icon("cube", "tint"), name, color, lock, eye);
  const row = { el, node: null, name, show: (entry) => showRow(row, entry) };
  el.addEventListener("click", (event) => select(id, event));
  el.addEventListener("dblclick", (event) => !event.target.closest("button") && renameInTree(id));
  el.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    if (!chosen.has(id)) act({ type: "select", ids: [id] });
    showMenu(objectMenu(), { x: event.clientX, y: event.clientY }, { label: row.node.name });
  });
  el.addEventListener("dragstart", (event) => {
    const ids = along(id);
    dragging = { ids, from: id };
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", ids.length > 1 ? `${ids.length} objects` : row.node.name);
    if (ids.length > 1) {
      const badge = document.body.appendChild(h("div", { class: "drag-badge", text: `${ids.length} objects` }));
      event.dataTransfer.setDragImage(badge, -8, -8);
      setTimeout(() => badge.remove());
    }
    list.classList.add("dragging-rows");
  });
  el.addEventListener("dragend", () => { dragging = null; list.classList.remove("dragging-rows"); });
  el.addEventListener("dragover", (event) => { if (dragging && !dragging.ids.includes(id)) { event.preventDefault(); el.classList.add("target"); } });
  el.addEventListener("dragleave", () => el.classList.remove("target"));
  el.addEventListener("drop", (event) => {
    event.preventDefault();
    el.classList.remove("target");
    if (dragging && !dragging.ids.includes(id)) drop(id);
  });
  return row;
}

/** Hangs the dragged rows below another one. What hangs below one of them comes along anyway. */
function drop(parent) {
  const ids = new Set(dragging.ids);
  const inside = (id) => { for (let up = nodeOf(id)?.parent ?? null; up !== null; up = nodeOf(up)?.parent ?? null) if (ids.has(up)) return true; return false; };
  act({ type: "reparent", ids: [...ids].filter((id) => !inside(id)), parent });
}

function showRow(row, { node: n, level, open, top }) {
  const { el } = row;
  stand(el, top);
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
  setAttr(el, "aria-selected", chosen.has(n.id));
  if (el.dataset.level !== String(level)) { el.dataset.level = level; el.style.setProperty("--level", level); }
  if (open === null) el.removeAttribute("aria-expanded");
  else setAttr(el, "aria-expanded", open);
  el.tabIndex = n.id === focused ? 0 : -1;
}

function mark(s) {
  for (const [key, { el }] of shown) if (typeof key === "number") setAttr(el, "aria-selected", chosen.has(key));
  if (s.selection.length === 1 && !list.contains(document.activeElement)) setFocus(s.selection[0], false, true);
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

/** The row for the keyboard. It is scrolled into sight if it gets the focus, or on demand. */
function setFocus(id, focus = true, reveal = focus) {
  if (!places.has(id)) return;
  const old = shown.get(focused)?.el;
  if (old) old.tabIndex = -1;
  focused = id;
  if (reveal) {
    const { top, height } = entries[places.get(id)];
    if (top < list.scrollTop) list.scrollTop = top;
    else if (top + height > list.scrollTop + list.clientHeight) list.scrollTop = top + height - list.clientHeight + 4;
  }
  paint();
  if (focus) shown.get(id).el.focus({ preventScroll: true });
}

function onKey(event) {
  const row = event.target.closest(".row");
  if (!row || event.target.tagName === "INPUT") return;
  const id = Number(row.dataset.id);
  const at = order.indexOf(id);
  const { node, open } = entries[places.get(id)];
  const page = Math.max(1, Math.floor(list.clientHeight / 28) - 1);
  const step = (to) => {
    if (to < 0 || to >= order.length) return;
    setFocus(order[to]);
    if (event.shiftKey) act({ type: "select", ids: [order[to]], mode: "add" });
    else if (!event.ctrlKey && !event.metaKey) { anchor = order[to]; act({ type: "select", ids: [order[to]] }); }
  };
  const handled = {
    ArrowDown: () => step(at + 1),
    ArrowUp: () => step(at - 1),
    PageDown: () => step(Math.min(order.length - 1, at + page)),
    PageUp: () => step(Math.max(0, at - page)),
    Home: () => step(0),
    End: () => step(order.length - 1),
    ArrowRight: () => (open === false ? fold(id) : open === true && step(at + 1)),
    ArrowLeft: () => (open === true ? fold(id) : node.parent !== null && setFocus(node.parent)),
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
  for (let up = nodeOf(id)?.parent ?? null; up !== null; up = nodeOf(up)?.parent ?? null) folded.delete(up);
  folded.delete(nodeOf(id)?.group);
  render(state());
  setFocus(id, false, true);
  const row = shown.get(id);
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
