// Everything the page can do, once: menus, keys, the command palette and the window of shortcuts read this list.
import { act, byIcon, catalog, choiceOf, fieldsOf, nodeOf, selected, setField, state, studio } from "./bridge.js";
import { hasMaps, mapOn, toggleMap } from "./map.js";
import { cameraFromView, isFlying, pictureOn, toggleCameraView, toggleFly, togglePicture } from "./camera.js";
import { $ } from "./dom.js";
import { showExport } from "./exporter.js";
import { importFiles, importHeights, newScene, openFile, openRecent, openScene, saveScene, shareScene } from "./files.js";
import { showOffline } from "./offline.js";
import { showPalette } from "./palette.js";
import { physicsOpen, togglePhysics } from "./physics.js";
import { showShortcuts } from "./shortcuts.js";
import { recent, setTheme, theme } from "./store.js";
import { nudge, setRecording } from "./timeline.js";
import { toast } from "./toast.js";
import { renameInTree, setAll } from "./tree.js";
import { startTour } from "./tour.js";
import { isTraced, toggleTraced } from "./traced.js";
import { layout, toggleSide, toggleTime } from "./layout.js";
import { showWelcome } from "./welcome.js";

const any = () => state().selection.length > 0;
const two = () => state().selection.length === 2;
const first = () => selected()[0];
const solid = () => state().space === "3d";
const flat = () => !solid();
const live = () => state().timeline;
const recorded = () => live().frames > 1;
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

const COLLIDES = "physics.collides";
/** The control for what a body touches, or null for things without a body. */
function collision(id) {
  try {
    return JSON.parse(studio.inspect("physics", id)).sections.flatMap((s) => s.fields).find((f) => f.path === COLLIDES) ?? null;
  } catch {
    return null;
  }
}
/** The bodies among the selected objects and below them. */
function bodies() {
  const ids = new Set(state().selection);
  const inside = (n) => { for (let up = n; up; up = nodeOf(up.parent)) if (ids.has(up.id)) return true; return false; };
  return state().tree.filter((n) => ["rigid", "mesh"].includes(n.group) && n.kind !== "group" && inside(n));
}
const passes = () => { const body = bodies()[0]; return !!body && collision(body.id)?.value === "none"; };
function toggleCollision() {
  const value = passes() ? "all" : "none";
  const ids = bodies().filter((n) => collision(n.id)).map((n) => n.id);
  if (!ids.length) return toast("Nothing here has a body that could collide", "info");
  act({ type: "batch", label: value === "none" ? "Collision off" : "Collision on", commands: ids.map((id) => ({ type: "set", id, path: COLLIDES, value })) });
}

const tools = [["select", "Select", "V"], ["move", "Move", "G"], ["rotate", "Rotate", "R"], ["scale", "Scale", "S"], ["grab", "Pull", "H"], ["draw", "Draw", "E"], ["cut", "Cut", "C"], ["decal", "Decal", "D"], ["path", "Path", "P"], ["sculpt", "Sculpt", "B"]];
const onlySolid = ["path", "sculpt"];
const onlyFlat = ["draw"];
export const TOOLS = tools.map(([name, label, keys]) => ({ name, label, keys, space: onlySolid.includes(name) ? "3d" : onlyFlat.includes(name) ? "2d" : null }));

/** By part. `enabled` and `checked` are asked at each opening. `solid` marks what only one of the spaces has, and tells whether it is open. */
const PARTS = {
  Tools: Object.fromEntries(tools.map(([name, label, keys]) => [`tool-${name}`, { label, icon: name, keys, checked: () => state().tool === name, run: tool(name), ...(onlySolid.includes(name) && { solid }), ...(onlyFlat.includes(name) && { solid: flat }) }])),
  Simulation: {
    play: { label: "Play / pause", name: () => (state().playing ? "Pause" : "Play"), icon: "play", keys: "Space", run: togglePlay },
    step: { label: "Step", icon: "step", keys: ".", run: send("step") },
    reset: { label: "Reset", icon: "reset", keys: ",", run: send("reset") },
    physics: { label: "Physics panel", icon: "physics", keys: "M", checked: () => physicsOpen(), run: () => togglePhysics() },
  },
  Recording: {
    record: { label: "Record", icon: "record", keys: "Shift+R", checked: () => live().enabled, run: () => setRecording(!live().enabled) },
    earlier: { label: "One frame back", icon: "chevron-left", keys: "←", enabled: recorded, run: () => nudge(-1) },
    later: { label: "One frame on", icon: "chevron-right", keys: "→", enabled: recorded, run: () => nudge(1) },
    "much-earlier": { label: "10 frames back", icon: "chevron-left", keys: "Shift+←", enabled: recorded, run: () => nudge(-10) },
    "much-later": { label: "10 frames on", icon: "chevron-right", keys: "Shift+→", enabled: recorded, run: () => nudge(10) },
    replay: { label: "Replay", icon: "replay", enabled: recorded, run: send("replay") },
    resume: { label: "Continue from here", icon: "marker", enabled: () => live().mode === "replay", run: send("resume") },
    loop: { label: "Loop", icon: "loop", checked: () => live().loop, run: () => act({ type: "timeline", loop: !live().loop }) },
    clear: { label: "Clear recording", icon: "trash", enabled: () => live().frames > 0, run: send("timeline", { clear: true }) },
  },
  Selection: {
    "select-all": { label: "Select all", icon: "group", keys: "Ctrl+A", run: send("select_all") },
    "select-none": { label: "Select nothing", icon: "select", keys: "Esc", enabled: any, run: send("select", { ids: [] }) },
    group: { label: "Group", icon: "folder", keys: "Ctrl+G", enabled: any, run: send("group") },
    ungroup: { label: "Ungroup", icon: "tree", keys: "Ctrl+Shift+G", enabled: () => selected().some((n) => n.kind === "group"), run: send("ungroup") },
    free: { label: "Take out of its group", icon: "export", enabled: () => selected().some((n) => n.parent !== null), run: () => act({ type: "reparent", ids: selected().filter((n) => n.parent !== null).map((n) => n.id), parent: null }) },
    show: { label: "Show / hide", name: () => (first()?.visible === false ? "Show" : "Hide"), icon: "eye", keys: "Shift+H", enabled: any, run: () => setAll("show", state().selection, !first().visible) },
    lock: { label: "Lock / unlock", name: () => (first()?.locked ? "Unlock" : "Lock"), icon: "lock", keys: "L", enabled: any, run: () => setAll("lock", state().selection, !first().locked) },
    collide: { label: "Collision on / off", name: () => (passes() ? "Collision on" : "Collision off"), icon: "contact", solid, enabled: () => bodies().length > 0, run: toggleCollision },
  },
  Edit: {
    undo: { label: "Undo", icon: "undo", keys: "Ctrl+Z", enabled: () => state().can_undo, run: send("undo"), name: () => (state().undo_label ? `Undo ${state().undo_label.toLowerCase()}` : "Undo") },
    redo: { label: "Redo", icon: "redo", keys: "Ctrl+Y", enabled: () => state().can_redo, run: send("redo") },
    duplicate: { label: "Duplicate", icon: "copy", keys: "Shift+D", enabled: any, run: send("duplicate") },
    delete: { label: "Delete", icon: "trash", keys: "X", danger: true, enabled: any, run: send("delete") },
    rename: { label: "Rename", icon: "pencil", keys: "F2", enabled: any, run: () => renameInTree(first().id) },
    union: { label: "Union", icon: "union", solid, enabled: two, run: () => combine("union") },
    difference: { label: "Subtract", icon: "difference", solid, enabled: two, run: () => combine("difference") },
    intersection: { label: "Intersect", icon: "intersection", solid, enabled: two, run: () => combine("intersection") },
    follow: { label: "Follow path", icon: "path", solid, enabled: () => paths().length === 1 && state().selection.length > 1, run: followPath },
    heights: { label: "Terrain from picture…", icon: "terrain", solid, run: () => importHeights() },
    fracture: { label: "Fracture", icon: "fracture", enabled: any, run: send("fracture", { pieces: 8 }) },
    smooth: { label: "Smooth", icon: "smooth", solid, enabled: any, run: send("smooth") },
    subdivide: { label: "Subdivide", icon: "subdivide", solid, enabled: any, run: send("subdivide") },
    decimate: { label: "Simplify", icon: "decimate", solid, enabled: any, run: send("decimate") },
    remesh: { label: "Remesh", icon: "remesh", solid, enabled: any, run: send("remesh") },
    tetrahedralize: { label: "Tetrahedra", icon: "tetra", solid, enabled: any, run: send("tetrahedralize") },
  },
  View: {
    home: { label: "Frame all", icon: "home", keys: "0", run: view("home") },
    focus: { label: "Frame selected", icon: "focus", keys: "F", run: view("focus") },
    front: { label: "Front", icon: "front", keys: "1", solid, run: view("front") },
    right: { label: "Right", icon: "right", keys: "2", solid, run: view("right") },
    top: { label: "Top", icon: "top", keys: "3", solid, run: view("top") },
    perspective: { label: "Perspective", icon: "perspective", keys: "4", solid, run: view("perspective") },
    orthographic: { label: "Orthographic", icon: "orthographic", keys: "5", solid, run: view("orthographic") },
    traced: { label: "Path traced view", icon: "light-path", keys: "7", solid, checked: isTraced, run: () => toggleTraced() },
  },
  Camera: {
    camera: { label: "Camera view", icon: "camera", keys: "6", solid, checked: () => state().camera_view, run: toggleCameraView },
    "camera-picture": { label: "Camera picture", icon: "image", keys: "Shift+P", solid, checked: () => pictureOn(), run: () => togglePicture() },
    "map-picture": { label: "Robot map", icon: "slam", keys: "Shift+M", solid, checked: () => mapOn(), run: () => toggleMap() },
    "camera-from-view": { label: "Camera from this view", icon: "marker", keys: "Shift+C", solid, run: cameraFromView },
    fly: { label: "Fly", icon: "fly", keys: "Shift+F", solid, checked: () => isFlying(), run: () => toggleFly() },
  },
  Window: {
    "swap-space": { label: "Switch 3D / 2D", icon: "cube", keys: "W", run: () => act({ type: "space", space: solid() ? "2d" : "3d" }) },
    "space-3d": { label: "3D space", icon: "cube", checked: solid, run: () => act({ type: "space", space: "3d" }) },
    "space-2d": { label: "2D space", icon: "polygon", checked: () => !solid(), run: () => act({ type: "space", space: "2d" }) },
    side: { label: "Side panel", icon: "sidebar", keys: "N", checked: () => layout.side, run: toggleSide },
    timeline: { label: "Timeline", icon: "timeline", keys: "T", checked: () => layout.time, run: toggleTime },
    theme: { label: "Light theme", icon: "sun", checked: () => theme() === "light", run: () => setTheme(theme() === "light" ? "dark" : "light") },
    fullscreen: { label: "Full screen", icon: "focus", checked: () => !!document.fullscreenElement, run: () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()).catch((e) => toast(e.message, "bad")) },
    palette: { label: "Search commands", icon: "search", keys: "Ctrl+K", run: showPalette },
    shortcuts: { label: "Shortcuts", icon: "keyboard", keys: "?", run: showShortcuts },
    tutorial: { label: "Tutorial", icon: "tutorial", run: () => startTour() },
    welcome: { label: "Start window", icon: "home", run: showWelcome },
    demos: { label: "All demos", icon: "layers", run: () => { location.href = "../index.html"; } },
  },
  Files: {
    new: { label: "New scene", icon: "file", keys: "Shift+N", run: () => newScene() },
    "new-3d": { label: "New 3D scene", icon: "cube", run: () => newScene("3d") },
    "new-2d": { label: "New 2D scene", icon: "polygon", run: () => newScene("2d") },
    open: { label: "Open file…", icon: "open", keys: "Ctrl+O", run: () => openFile() },
    save: { label: "Save scene", icon: "save", keys: "Ctrl+S", run: saveScene },
    import: { label: "Import model…", icon: "import", keys: "Ctrl+I", run: () => importFiles() },
    export: { label: "Export…", icon: "export", keys: "Ctrl+E", run: showExport },
    share: { label: "Copy link", icon: "share", run: shareScene },
    offline: { label: "Render offline…", icon: "offline", keys: "F12", solid, run: showOffline },
  },
};
export const COMMANDS = {};
for (const [part, list] of Object.entries(PARTS)) for (const [name, c] of Object.entries(list)) COMMANDS[name] = { ...c, part };

/** Whether a command makes sense in this space and with this selection. */
const can = (c) => !(c.solid && !c.solid()) && !(c.enabled && !c.enabled());
/** Runs a command by its name, if it can run now. */
export function invoke(name) {
  if (!can(COMMANDS[name])) return false;
  COMMANDS[name].run();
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
/** The scenes of the space you are in come first. */
const sceneMenu = () => (solid() ? ["3d", "2d"] : ["2d", "3d"]).flatMap((space) => [{ heading: `${space.toUpperCase()} scenes` }, ...sceneItems(space)]);

const mesh = () => items("smooth", "subdivide", "decimate", "remesh", "tetrahedralize");
const shapes = () => items("union", "difference", "intersection");
export const MENUS = [
  { label: "File", items: () => items("new", solid() ? "new-2d" : "new-3d", "-", { label: "Open scene", icon: "folder", items: sceneMenu }, { label: "Recent", icon: "clock", items: recentItems }, "open", "welcome", "-", "save", "import", "export", "offline", "share") },
  { label: "Edit", items: () => items("undo", "redo", "-", "duplicate", "rename", "delete", "-", "select-all", "select-none", "-", "palette") },
  { label: "Add", items: addItems },
  { label: "Object", items: () => items("focus", "-", "group", "ungroup", "free", "-", "show", "lock", "collide", "-", ...(solid() ? [{ label: "Boolean", icon: "union", items: shapes }, { label: "Mesh", icon: "mesh", items: mesh }] : []), "follow", "fracture", "tool-cut", "heights") },
  { label: "Simulation", items: () => items("play", "step", "reset", "-", "record", "replay", "loop", "resume", "clear") },
  { label: "Physics", panel: "physics", run: () => togglePhysics(), isOpen: () => physicsOpen() },
  { label: "Render", items: () => items({ label: "Shading", icon: "material", items: () => optionItems(choiceOf("render", catalog().shadings)) }, solid() && { label: "Sky", icon: "sky", items: () => optionItems(choiceOf("sky", catalog().skies)) }, "-", "traced", "offline") },
  { label: "View", items: () => items("space-3d", "space-2d", "-", "home", "focus", "front", "right", "top", "perspective", "orthographic", ...(solid() ? ["-", "camera", "camera-picture", "camera-from-view", "fly", ...(hasMaps() ? ["map-picture"] : [])] : []), "-", ...toggleItems(byIcon("render", "grid", "wireframe", "shadow")), { label: "Debug", icon: "debug", items: () => toggleItems(fieldsOf("debug").filter((f) => f.type === "toggle")) }, "-", "side", "timeline", "theme", "fullscreen") },
  { label: "Help", items: () => items("tutorial", "shortcuts", "palette", "-", "demos") },
];
const ICONS = { File: "file", Edit: "pencil", Add: "plus", Object: "cube", Simulation: "play", Physics: "physics", Render: "render", View: "eye", Help: "help" };
/** The same menus in one, for narrow windows. */
export const allMenus = () => MENUS.map((m) => ({ label: m.label, icon: ICONS[m.label], items: m.items, run: m.run, checked: m.isOpen?.() }));
export const objectMenu = () => (any() ? items("focus", "duplicate", "rename", "-", "group", ...(COMMANDS.ungroup.enabled() ? ["ungroup"] : []), ...(COMMANDS.free.enabled() ? ["free"] : []), "-", "show", "lock", "collide", "-", ...(paths().length ? ["follow"] : []), "tool-cut", "fracture", ...(solid() && two() ? ["union", "difference", "intersection"] : []), "-", "delete") : items({ label: "Add", icon: "plus", items: addItems }, "-", "select-all", "home", "play"));

export function logoMenu() {
  return [...items("demos", "welcome", "-", "tutorial", "shortcuts", "theme")];
}
export const isBusyTyping = () => /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName ?? "") || document.activeElement?.isContentEditable;
export const focusView = () => $("view").querySelector("canvas")?.focus();
