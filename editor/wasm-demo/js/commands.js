// Everything the page can do, once: menus, shortcuts and the command palette read this list.
import { act, byIcon, catalog, choiceOf, fieldsOf, selected, setField, state } from "./bridge.js";
import { $ } from "./dom.js";
import { showExport } from "./exporter.js";
import { importFiles, importHeights, newScene, openFile, openRecent, openScene, saveScene, shareScene } from "./files.js";
import { showOffline } from "./offline.js";
import { isTraced, toggleTraced } from "./traced.js";
import { showPalette } from "./palette.js";
import { showShortcuts } from "./shortcuts.js";
import { recent, setTheme, theme } from "./store.js";
import { toast } from "./toast.js";
import { renameInTree } from "./tree.js";
import { startTour } from "./tour.js";
import { layout, toggleSide, toggleTime } from "./layout.js";
import { showWelcome } from "./welcome.js";

const any = () => state().selection.length > 0;
const first = () => selected()[0];
const solid = () => state().space === "3d";
const live = () => state().timeline;
const send = (type, more = {}) => () => act({ type, ...more });
const view = (name) => send("view", { name });
const tool = (name) => send("tool", { name });

export function addKind(kind, at) {
  const answer = act({ type: "add", kind, ...(at ? { at } : {}) });
  return answer?.ids ?? [];
}
export function togglePlay() {
  act({ type: state().playing ? "pause" : "play" });
}
const paths = () => selected().filter((n) => n.kind === "path");
/** What is selected together with a path goes along it, one behind the other. */
function followPath() {
  const [path] = paths();
  const riders = selected().filter((n) => n !== path);
  act({ type: "batch", label: "Follow path", commands: riders.flatMap((n, i) => [
    { type: "set", id: n.id, path: "follow.path", value: path.id },
    { type: "set", id: n.id, path: "follow.start", value: i / riders.length },
  ]) });
}
function combine(op) {
  const [a, b] = state().selection;
  act({ type: "boolean", a, b, op });
}
const tools = [["select", "Select", "V"], ["move", "Move", "G"], ["rotate", "Rotate", "R"], ["scale", "Scale", "S"], ["grab", "Pull", "H"], ["cut", "Cut", "C"], ["decal", "Decal", "D"], ["path", "Path", "P"], ["sculpt", "Sculpt", "B"]];
const onlySolid = ["path", "sculpt"];
export const TOOLS = tools.map(([name, label, keys]) => ({ name, label, keys, solid: onlySolid.includes(name) }));

/** `enabled` and `checked` are asked at each opening. `solid` marks what only the 3D space has. */
export const COMMANDS = {
  "new-3d": { label: "New 3D scene", icon: "cube", run: () => newScene("3d") },
  "new-2d": { label: "New 2D scene", icon: "polygon", run: () => newScene("2d") },
  open: { label: "Open file…", icon: "open", keys: "Ctrl+O", run: () => openFile() },
  welcome: { label: "Welcome", icon: "home", run: showWelcome },
  import: { label: "Import model…", icon: "import", keys: "Ctrl+I", run: () => importFiles() },
  save: { label: "Save scene", icon: "save", keys: "Ctrl+S", run: saveScene },
  export: { label: "Export…", icon: "export", keys: "Ctrl+E", run: showExport },
  share: { label: "Copy link", icon: "share", run: shareScene },

  undo: { label: "Undo", icon: "undo", keys: "Ctrl+Z", enabled: () => state().can_undo, run: send("undo"), name: () => (state().undo_label ? `Undo ${state().undo_label.toLowerCase()}` : "Undo") },
  redo: { label: "Redo", icon: "redo", keys: "Ctrl+Y", enabled: () => state().can_redo, run: send("redo") },
  duplicate: { label: "Duplicate", icon: "copy", keys: "Shift+D", enabled: any, run: send("duplicate") },
  delete: { label: "Delete", icon: "trash", keys: "X", danger: true, enabled: any, run: send("delete") },
  rename: { label: "Rename", icon: "pencil", keys: "F2", enabled: any, run: () => renameInTree(first().id) },
  "select-all": { label: "Select all", icon: "group", keys: "Ctrl+A", run: send("select_all") },
  "select-none": { label: "Select nothing", icon: "select", keys: "Shift+A", enabled: any, run: send("select", { ids: [] }) },
  palette: { label: "Search commands", icon: "search", keys: "Ctrl+K", run: showPalette },

  show: { label: "Show / hide", name: () => (first()?.visible === false ? "Show" : "Hide"), icon: "eye", enabled: any, run: () => { const value = !first().visible; for (const n of selected()) act({ type: "show", id: n.id, value }); } },
  lock: { label: "Lock / unlock", name: () => (first()?.locked ? "Unlock" : "Lock"), icon: "lock", enabled: any, run: () => { const value = !first().locked; for (const n of selected()) act({ type: "lock", id: n.id, value }); } },
  free: { label: "Ungroup", icon: "tree", enabled: () => any() && first().parent !== null, run: () => act({ type: "reparent", id: first().id, parent: null }) },
  union: { label: "Union", icon: "union", solid, enabled: () => state().selection.length === 2, run: () => combine("union") },
  difference: { label: "Subtract", icon: "difference", solid, enabled: () => state().selection.length === 2, run: () => combine("difference") },
  intersection: { label: "Intersect", icon: "intersection", solid, enabled: () => state().selection.length === 2, run: () => combine("intersection") },
  heights: { label: "Terrain from picture…", icon: "terrain", solid, run: () => importHeights() },
  follow: { label: "Follow path", icon: "path", solid, enabled: () => paths().length === 1 && state().selection.length > 1, run: followPath },
  fracture: { label: "Fracture", icon: "fracture", solid, enabled: any, run: send("fracture", { pieces: 8 }) },
  smooth: { label: "Smooth", icon: "smooth", solid, enabled: any, run: send("smooth") },
  subdivide: { label: "Subdivide", icon: "subdivide", solid, enabled: any, run: send("subdivide") },
  decimate: { label: "Simplify", icon: "decimate", solid, enabled: any, run: send("decimate") },
  remesh: { label: "Remesh", icon: "remesh", solid, enabled: any, run: send("remesh") },
  tetrahedralize: { label: "Tetrahedra", icon: "tetra", solid, enabled: any, run: send("tetrahedralize") },

  play: { label: "Play", icon: "play", keys: "Space", checked: () => state().playing, run: togglePlay },
  step: { label: "Step", icon: "step", keys: ".", run: send("step") },
  reset: { label: "Reset", icon: "reset", keys: ",", run: send("reset") },
  replay: { label: "Replay", icon: "replay", enabled: () => live().frames > 1, run: send("replay") },
  resume: { label: "Continue from here", icon: "marker", enabled: () => live().mode === "replay", run: send("resume") },
  record: { label: "Record", icon: "record", checked: () => live().enabled, run: () => act({ type: "timeline", enabled: !live().enabled }) },
  loop: { label: "Loop", icon: "loop", checked: () => live().loop, run: () => act({ type: "timeline", loop: !live().loop }) },
  clear: { label: "Clear recording", icon: "trash", enabled: () => live().frames > 0, run: send("timeline", { clear: true }) },

  offline: { label: "Render image…", icon: "offline", keys: "F12", solid, run: showOffline },
  traced: { label: "Path traced view", icon: "light-path", keys: "7", solid, checked: isTraced, run: () => toggleTraced() },

  home: { label: "Frame all", icon: "home", keys: "0", run: view("home") },
  camera: { label: "Camera", icon: "camera", keys: "6", solid, run: view("camera") },
  focus: { label: "Frame selected", icon: "focus", keys: "F", run: view("focus") },
  front: { label: "Front", icon: "front", keys: "1", solid, run: view("front") },
  right: { label: "Right", icon: "right", keys: "2", solid, run: view("right") },
  top: { label: "Top", icon: "top", keys: "3", solid, run: view("top") },
  perspective: { label: "Perspective", icon: "perspective", keys: "4", solid, run: view("perspective") },
  orthographic: { label: "Orthographic", icon: "orthographic", keys: "5", solid, run: view("orthographic") },
  side: { label: "Side panel", icon: "sidebar", keys: "N", checked: () => layout.side, run: toggleSide },
  timeline: { label: "Timeline", icon: "timeline", keys: "T", checked: () => layout.time, run: toggleTime },
  theme: { label: "Light theme", icon: "sun", checked: () => theme() === "light", run: () => setTheme(theme() === "light" ? "dark" : "light") },
  fullscreen: { label: "Full screen", icon: "focus", checked: () => !!document.fullscreenElement, run: () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()).catch((e) => toast(e.message, "bad")) },

  "swap-space": { label: "Switch 3D / 2D", icon: "cube", keys: "W", run: () => act({ type: "space", space: solid() ? "2d" : "3d" }) },
  "space-3d": { label: "3D space", icon: "cube", checked: solid, run: () => act({ type: "space", space: "3d" }) },
  "space-2d": { label: "2D space", icon: "polygon", checked: () => !solid(), run: () => act({ type: "space", space: "2d" }) },

  tutorial: { label: "Tutorial", icon: "tutorial", run: () => startTour() },
  shortcuts: { label: "Shortcuts", icon: "keyboard", keys: "?", run: showShortcuts },
  demos: { label: "All demos", icon: "layers", run: () => { location.href = "../index.html"; } },
};
for (const t of tools) COMMANDS[`tool-${t[0]}`] = { label: t[1], icon: t[0], keys: t[2], checked: () => state().tool === t[0], run: tool(t[0]), ...(onlySolid.includes(t[0]) && { solid }) };

/** Runs a command by its name, if it can run now. */
export function invoke(name) {
  const c = COMMANDS[name];
  if ((c.solid && !c.solid()) || (c.enabled && !c.enabled())) return false;
  c.run();
  return true;
}

export function item(name) {
  const c = COMMANDS[name];
  if (c.solid && !c.solid()) return null;
  return { label: c.name?.() ?? c.label, icon: c.icon, keys: c.keys, danger: c.danger, run: c.run, disabled: c.enabled ? !c.enabled() : false, checked: c.checked?.(), testid: `do-${name}` };
}
const items = (...names) => names.map((n) => (n === "-" ? "-" : typeof n === "string" ? item(n) : n)).filter(Boolean);

export const addItems = () => catalog().groups.map((g) => ({
  label: g.label, icon: g.icon, group: g.id,
  items: g.items.map((i) => ({ label: i.label, icon: i.icon, group: g.id, run: () => addKind(i.id), testid: `add-${i.id}` })),
}));
export const sceneItems = (space) => catalog().presets.filter((p) => p.space === space).map((p) => ({ label: p.label, icon: p.icon, run: () => openScene(p) }));
const optionItems = (field) => field?.options.map((o) => ({ label: o.label, icon: o.icon, checked: o.value === field.value, radio: true, run: () => setField(field, o.value) })) ?? [];
const toggleItems = (fields) => fields.map((f) => ({ label: f.label, icon: f.icon, checked: f.value, run: () => setField(f, !f.value) }));
const recentItems = () => {
  const list = recent();
  return list.length ? list.map((r) => ({ label: r.name, icon: r.space === "2d" ? "polygon" : "cube", run: () => openRecent(r) })) : [{ label: "Nothing yet", icon: "clock", disabled: true }];
};

export const MENUS = [
  { label: "File", items: () => items("new-3d", "new-2d", "-", { label: "Open scene", icon: "folder", items: () => [{ heading: "3D" }, ...sceneItems("3d"), { heading: "2D" }, ...sceneItems("2d")] }, { label: "Recent", icon: "clock", items: recentItems }, "open", "welcome", "-", "save", "import", "export", "share", "-", "offline") },
  { label: "Edit", items: () => items("undo", "redo", "-", "duplicate", "rename", "delete", "-", "select-all", "select-none", "-", "palette") },
  { label: "Add", items: addItems },
  { label: "Object", items: () => items("focus", "show", "lock", "free", "-", ...(solid() ? [{ label: "Boolean", icon: "union", items: () => items("union", "difference", "intersection") }, { label: "Mesh", icon: "mesh", items: () => items("smooth", "subdivide", "decimate", "remesh", "tetrahedralize") }] : []), "follow", "fracture", "tool-cut", "heights") },
  { label: "Simulation", items: () => items("play", "step", "reset", "-", "record", "replay", "loop", "resume", "clear") },
  { label: "Render", items: () => items({ label: "Shading", icon: "material", items: () => optionItems(choiceOf("render", catalog().shadings)) }, solid() && { label: "Sky", icon: "sky", items: () => optionItems(choiceOf("sky", catalog().skies)) }, "-", "traced", "offline") },
  { label: "View", items: () => items("space-3d", "space-2d", "-", "home", "camera", "focus", "front", "right", "top", "perspective", "orthographic", "-", ...toggleItems(byIcon("render", "grid", "wireframe", "shadow")), { label: "Debug", icon: "debug", items: () => toggleItems(fieldsOf("debug").filter((f) => f.type === "toggle")) }, "-", "side", "timeline", "theme", "fullscreen") },
  { label: "Help", items: () => items("tutorial", "shortcuts", "palette", "-", "demos") },
];
/** The same menus in one, for narrow windows. */
export const allMenus = () => MENUS.map((m) => ({ label: m.label, icon: { File: "file", Edit: "pencil", Add: "plus", Object: "cube", Simulation: "physics", Render: "render", View: "eye", Help: "help" }[m.label], items: m.items }));
export const objectMenu = () => (any() ? items("focus", "duplicate", "rename", "show", "lock", "free", "-", ...(paths().length ? ["follow"] : []), "tool-cut", "fracture", ...(solid() && state().selection.length === 2 ? ["union", "difference", "intersection"] : []), "-", "delete") : items({ label: "Add", icon: "plus", items: addItems }, "-", "select-all", "home", "play"));

export function logoMenu() {
  return [...items("demos", "welcome", "-", "tutorial", "shortcuts", "theme")];
}
export const isBusyTyping = () => /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName ?? "") || document.activeElement?.isContentEditable;
export const focusView = () => $("view").querySelector("canvas")?.focus();
