// Small controls that float over the viewport: shading, sky, overlays, debug view, and the view itself.
import { act, byIcon, catalog, choiceOf, fieldsOf, onFrame, onState, setField, state, studio } from "./bridge.js";
import { flySpeed, isFlying, onCamera, pictureOn } from "./camera.js";
import { hasMaps, mapOn, onMap } from "./map.js";
import { COMMANDS, TOOLS, invoke } from "./commands.js";
import { $, count, h, iconButton, paint, setAttr, setText } from "./dom.js";
import { icon } from "./icons.js";
import { togglePopover } from "./popover.js";
import { sphere } from "./spheres.js";
import { onTraced } from "./traced.js";

const OVERLAYS = ["grid", "wireframe", "shadow"];
const switches = (tab, names) => (names ? byIcon(tab, ...names) : fieldsOf(tab)).filter((f) => f.type === "toggle");

const skies = new Map();
/** Skies that wait for their picture. Each one takes a moment, so there is one per frame. */
const waiting = [];
function paintNext() {
  waiting.shift()?.();
  if (waiting.length) requestAnimationFrame(paintNext);
}
export function skyPicture(id, w = 96, height = 48) {
  const canvas = h("canvas", { class: "sky", "aria-hidden": "true" });
  const show = () => {
    try {
      if (!skies.has(id)) skies.set(id, studio.skyPixels(id, w, height));
      paint(canvas, skies.get(id), w, height);
    } catch {
      canvas.replaceWith(icon("sky"));
    }
  };
  if (skies.has(id)) {
    show();
  } else {
    [canvas.width, canvas.height] = [w, height];
    waiting.push(show);
    if (waiting.length === 1) requestAnimationFrame(paintNext);
  }
  return canvas;
}

export function buildViewbar() {
  const button = (name, label, open, ...content) => {
    const el = h("button", { type: "button", class: "vb", "aria-label": label, tip: label, "aria-expanded": "false", testid: name, onclick: () => open(el) }, ...content);
    return el;
  };
  const shade = button("shading", "Shading", pickShading);
  const sky = button("sky", "Sky", pickSky);
  const overlays = button("overlays", "Overlays", (el) => toggles(el, "Overlays", "render", OVERLAYS), icon("layers"));
  const debug = button("debug", "Debug view", (el) => toggles(el, "Debug view", "debug"), icon("debug"), h("b", { class: "num", hidden: true }));
  const traced = iconButton("light-path", COMMANDS.traced.label, () => invoke("traced"), { class: "vb only-3d", keys: COMMANDS.traced.keys, testid: "trace-view" });
  setAttr(traced, "aria-pressed", false);
  onTraced((on) => { setAttr(traced, "aria-pressed", on); traced.classList.toggle("on", on); });
  const views = ["home", "focus", "front", "right", "top"].map((name) => iconButton(name, COMMANDS[name].label, () => invoke(name), { class: `vb ${["front", "right", "top"].includes(name) ? "only-3d" : ""}`, keys: COMMANDS[name].keys, testid: `view-${name}` }));
  let parallel = false;
  const lens = iconButton("perspective", "Perspective / orthographic", () => {
    parallel = !parallel;
    act({ type: "view", name: parallel ? "orthographic" : "perspective" });
    lens.replaceChildren(icon(parallel ? "orthographic" : "perspective"));
  }, { class: "vb only-3d", testid: "lens" });
  const switches3d = [["camera", "Camera view"], ["camera-picture", "Camera picture"], ["fly", "Fly"], ["map-picture", "Robot map"]].map(([name, label]) => h("button", { type: "button", class: "vb only-3d", "aria-label": label, tip: label, keys: COMMANDS[name].keys, "aria-pressed": "false", testid: `view-${name}`, onclick: () => invoke(name) }, icon(COMMANDS[name].icon), name === "camera" && h("span", { text: "Camera" })));
  const hint = h("p", { class: "hint", testid: "hint" });
  $("view").append(h("div", { class: "viewbar left", role: "toolbar", "aria-label": "Look of the viewport" }, shade, traced, sky, overlays, debug),
    h("div", { class: "viewbar right", role: "toolbar", "aria-label": "View" }, ...switches3d, h("i", { class: "bar-line only-3d" }), ...views, lens), hint);
  const showSwitches = () => {
    switches3d[3].hidden = !hasMaps();
    [state().camera_view, pictureOn(), isFlying(), mapOn()].forEach((on, i) => { setAttr(switches3d[i], "aria-pressed", on); switches3d[i].classList.toggle("on", on); });
    setHint(hint, state());
  };
  onCamera(showSwitches);
  onMap(showSwitches);

  onState((s, changed) => {
    if (changed("tool", "space", "camera_view", "flying") || s.tool === "draw") showSwitches();
    const field = choiceOf("render", catalog().shadings);
    const option = field?.options.find((o) => o.value === field.value);
    shade.hidden = !option;
    if (option && shade.dataset.value !== option.value) {
      shade.dataset.value = option.value;
      shade.replaceChildren(sphere(option.value, option.icon), h("span", { text: option.label }), icon("chevron-down", "s"));
    }
    const world = choiceOf("sky", catalog().skies);
    sky.hidden = !world;
    if (world && sky.dataset.value !== world.value) {
      sky.dataset.value = world.value;
      sky.replaceChildren(skyPicture(world.value));
    }
    const on = switches("debug").filter((f) => f.value).length;
    debug.classList.toggle("on", on > 0);
    debug.lastChild.hidden = !on;
    setText(debug.lastChild, on || "");
  });
}

export const HINTS = {
  select: [["select", "Click an object, or beside it to select nothing"], ["move", "Drag it to move it"], ["rotate", "Drag beside it to turn the view", "Drag beside it to move the view"]],
  move: [["move", "Drag an object, or an arrow to keep to its direction"]],
  rotate: [["rotate", "Drag a ring of the selected object"]],
  scale: [["scale", "Drag a handle of the selected object"]],
  grab: [["grab", "Pull a body while the simulation runs"]],
  cut: [["cut", "Drag a line across a body"], ["minus", "End inside it for a partial cut"]],
  decal: [["decal", "Click a surface to stick a picture on it"]],
  field: [["field", "Hold to apply a force, click for an impulse or hover to probe"]],
  sculpt: [["sculpt", "Drag over fixed Hills or terrain to raise it"], ["canyon", "Control digs"], ["smooth", "Shift makes it smooth"]],
  path: [["path", "Click point after point, or drag to draw"], ["loop", "Click the first point to close it"], ["check", "Double click to end it"]],
};
/** The tool that draws says what the chosen kind of outline needs, and how to change an outline that is there. */
const DRAW = {
  freehand: ["pencil", "Drag around an area"],
  polygon: ["polygon", "Click corner after corner, then the first one again"],
  curve: ["curve", "Click point after point, drag to bend the line"],
  rectangle: ["rectangle", "Drag from corner to corner, with Shift a square"],
  ellipse: ["ellipse", "Drag from corner to corner, with Shift a circle"],
};
HINTS.draw = [...Object.values(DRAW), ["vertex", "Drag a point of the selected shape, double click makes it round"], ["minus", "Control and a click takes a point away"]];
function hints(tool) {
  if (tool !== "draw") return HINTS[tool] ?? [];
  const form = fieldsOf("tool").find((f) => f.icon === "polygon")?.value;
  return [DRAW[form] ?? DRAW.freehand, ...HINTS.draw.slice(-2)];
}
function setHint(el, s) {
  if (isFlying()) {
    const keys = (...names) => names.map((k) => h("kbd", { text: k }));
    return el.replaceChildren(h("b", {}, icon("fly", "s"), "Flying"), h("span", {}, ...keys("W", "A", "S", "D"), "move"), h("span", {}, ...keys("Q", "E"), "down, up"), h("span", {}, icon("rotate", "s"), "Drag to look around"), h("span", { class: "num" }, icon("speed", "s"), `Wheel: ${flySpeed() < 10 ? flySpeed().toFixed(1) : Math.round(flySpeed())} m/s`));
  }
  el.replaceChildren(h("b", {}, icon(s.tool, "s"), TOOLS.find((t) => t.name === s.tool)?.label ?? s.tool),
    ...hints(s.tool).map(([name, solid, flat]) => h("span", {}, icon(flat && s.space === "2d" ? "move" : name, "s"), (s.space === "2d" && flat) || solid)));
}

/** A grid of pictures to choose from. It stays open, so that several can be tried. */
function gallery(owner, field, { label, className, columns, picture, testid }) {
  const box = h("div", { class: className, role: "listbox", "aria-label": label }, field.options.map((o) => h("button", {
    type: "button", role: "option", "aria-selected": String(o.value === field.value), testid: `${testid}-${o.value}`,
    onclick: (event) => {
      if (!setField(field, o.value)) return;
      for (const b of box.children) setAttr(b, "aria-selected", b === event.currentTarget);
    },
  }, picture(o), h("span", { text: o.label }))));
  box.addEventListener("keydown", (event) => {
    const by = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns }[event.key];
    if (!by) return;
    event.preventDefault();
    const all = [...box.children];
    all[all.indexOf(document.activeElement) + by]?.focus();
  });
  togglePopover(owner, box, { label });
}
function pickShading(owner) {
  gallery(owner, choiceOf("render", catalog().shadings), { label: "Shading", className: "balls", columns: 4, testid: "shading", picture: (o) => sphere(o.value, o.icon) });
}
function pickSky(owner) {
  gallery(owner, choiceOf("sky", catalog().skies), { label: "Sky", className: "skies", columns: 3, testid: "sky", picture: (o) => skyPicture(o.value) });
}

/** Switches for the overlays. The debug view also says what the marks mean and counts the islands. */
function toggles(owner, title, tab, names) {
  const isDebug = tab === "debug";
  const rows = switches(tab, names).map((f) => {
    const box = h("button", { type: "button", class: "switch", role: "switch", "aria-label": f.label, "aria-checked": String(!!f.value), testid: `show-${f.icon}` });
    const row = h("div", { class: `toggle-row mark-${f.icon}` }, icon(f.icon), h("span", {}, f.label, f.hint && h("small", { text: f.hint })), box);
    row.addEventListener("click", () => {
      const now = fieldsOf(tab).find((g) => g.path === f.path);
      if (setField(now, !now.value)) setAttr(box, "aria-checked", !now.value);
    });
    return row;
  });
  const islands = h("b", { class: "num", testid: "island-count" });
  const contacts = h("b", { class: "num" });
  const total = (name, label, value) => h("div", {}, icon(name, "s"), h("dt", { text: label }), h("dd", {}, value));
  const foot = isDebug && h("dl", { class: "numbers" }, total("island", "Islands", islands), total("contact", "Contacts", contacts));
  const stop = isDebug ? onFrame((_ms, s) => { setText(islands, count(s.islands)); setText(contacts, count(s.contacts)); }) : null;
  togglePopover(owner, h("div", { class: "toggles" }, h("h3", { text: title }), rows, foot), { label: title, className: "pop-toggles", testid: `${tab}-popover`, onclose: () => stop?.() });
}
