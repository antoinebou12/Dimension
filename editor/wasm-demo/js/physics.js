// The physics panel: quality, gravity, solver, contacts and the marks of the debug view. It stays
// open while the simulation runs, and every change acts at the next step.
import { act, fieldsOf, onFrame, onState, setField, state, stats } from "./bridge.js";
import { $, count, h, iconButton, isPhone, setAttr, setText } from "./dom.js";
import { fieldList, segmented } from "./fields.js";
import { icon } from "./icons.js";
import { openDrawer } from "./layout.js";
import { openTab } from "./inspector.js";
import { remember, remembered } from "./store.js";

/** Which property stands where. What a space does not have is left out, and the rest is under "More". */
const PARTS = [
  ["solver", "Solver", "physics", ["world.solver", "world.soft_solver"]],
  ["gravity", "Gravity", "gravity", ["world.gravity"]],
  ["steps", "Steps", "step", ["world.rate", "world.substeps", "world.iterations"]],
  ["contact", "Contact", "contact", ["world.contact_hertz", "world.contact_damping", "world.penalty", "world.friction", "world.sleep"]],
];
const MARKS = ["contacts", "forces", "impulses", "velocities", "joints", "islands", "sleeping"].map((name) => `debug.${name}`);
const watchers = new Set();
let panel = null;
let update = null;

export const physicsOpen = () => !!panel && !panel.hidden;
export const onPhysics = (f) => watchers.add(f);
export function togglePhysics(open = !physicsOpen()) {
  if (open && !panel) build();
  if (!panel || panel.hidden === !open) return;
  panel.hidden = !open;
  if (!isPhone()) remember("physics", open);
  for (const f of watchers) f(open);
  if (open) update();
}

const near = (a, b) => (Array.isArray(a) ? Array.isArray(b) && a.every((v, i) => near(v, b[i])) : typeof a === "number" ? Math.abs(a - b) < 1e-3 : a === b);
/** A row of buttons for the presets that Rust describes. The one that matches the present values is marked. */
function presets(label, testid) {
  let now = [];
  const row = segmented({ value: "", label, items: [], onchange: () => {} });
  row.el.dataset.testid = testid;
  let shown = "";
  let set = row.set;
  return { el: row.el, update: (buttons, values) => {
    now = buttons;
    const names = buttons.map((b) => b.label).join();
    if (names !== shown) {
      shown = names;
      const next = segmented({ value: "", label, items: buttons.map((b) => ({ value: b.label, label: b.label, hint: b.hint })), onchange: (v) => act(now.find((b) => b.label === v).command) });
      row.el.replaceChildren(...next.el.children);
      set = next.set;
    }
    const fits = (b) => b.command.commands.every((c) => near(c.value, values.get(c.path)));
    set(buttons.find(fits)?.label ?? "");
  } };
}

function build() {
  const quality = presets("Quality", "quality");
  const planets = presets("Gravity of", "planets");
  const parts = PARTS.map(([id, label, name, paths]) => {
    const inner = h("div", { class: "fields" });
    return { id, paths, fields: fieldList(inner), el: h("section", { testid: `physics-${id}` }, h("h3", {}, icon(name, "s"), label), id === "gravity" && planets.el, inner) };
  });
  const rest = h("div", { class: "fields" });
  const more = fieldList(rest);
  const others = h("details", { testid: "physics-more" }, h("summary", {}, icon("chevron-down", "s fold"), "More"), rest);
  const marks = h("div", { class: "marks", role: "group", "aria-label": "Show in the viewport", testid: "physics-marks" });
  const buttons = new Map();
  const solver = h("small");
  const number = (label, id) => ({ id, value: h("b", { class: "num" }), label });
  const numbers = [number("One step", "step"), number("Awake", "awake"), number("Contacts", "contacts"), number("Islands", "islands")];

  panel = h("section", { class: "physics", hidden: true, "aria-label": "Physics", testid: "physics" },
    h("header", {}, icon("physics", "tint"), h("h2", { text: "Physics" }), solver, h("span", { class: "grow" }),
      iconButton("settings", "All settings of the world", () => { openDrawer(true); openTab("world"); }, { small: true }),
      iconButton("close", "Close", () => togglePhysics(false), { small: true, keys: "M", testid: "physics-close" })),
    h("div", { class: "scroll" }, quality.el, parts.map((p) => p.el), others,
      h("section", {}, h("h3", {}, icon("debug", "s"), "Show"), marks)),
    h("dl", {}, numbers.map((n) => h("div", {}, h("dt", { text: n.label }), h("dd", {}, n.value)))));
  panel.addEventListener("pointerdown", (event) => event.stopPropagation());
  $("view").append(panel);

  update = () => {
    const fields = fieldsOf("world");
    const byPath = new Map(fields.map((f) => [f.path, f]));
    const values = new Map(fields.map((f) => [f.path, f.value]));
    const batches = fields.filter((f) => f.type === "button" && f.command?.type === "batch");
    const pulls = batches.filter((b) => b.command.commands.every((c) => c.path === "world.gravity"));
    quality.update(batches.filter((b) => !pulls.includes(b)), values);
    planets.update(pulls, values);
    const placed = new Set();
    for (const part of parts) {
      const own = part.paths.map((path) => byPath.get(path)).filter(Boolean);
      for (const f of own) placed.add(f.path);
      part.el.hidden = !own.length;
      part.fields(own);
    }
    more(fields.filter((f) => f.path?.startsWith("world.") && !placed.has(f.path)));
    showMarks();
  };
  function showMarks() {
    const fields = fieldsOf("debug");
    const own = MARKS.map((path) => fields.find((f) => f.path === path)).filter(Boolean);
    for (const f of own) {
      if (!buttons.has(f.path)) buttons.set(f.path, h("button", { type: "button", class: `mark mark-${f.icon}`, tip: f.hint, testid: `mark-${f.path.slice(6)}`, onclick: () => {
        const now = fieldsOf("debug").find((g) => g.path === f.path);
        setField(now, !now.value);
      } }, icon(f.icon, "s"), h("span", { text: f.label })));
      setAttr(buttons.get(f.path), "aria-pressed", !!f.value);
    }
    const wanted = own.map((f) => buttons.get(f.path));
    if (wanted.length !== marks.childElementCount || wanted.some((el, i) => marks.children[i] !== el)) marks.replaceChildren(...wanted);
  }

  onState((_s, changed) => { if (physicsOpen() && changed("revision")) update(); });
  let since = 0;
  onFrame((ms, s) => {
    since += ms;
    if (since < 150 || !physicsOpen()) return;
    since = 0;
    setText(solver, s.solver ?? "");
    const texts = { step: `${s.step_ms.toFixed(1)} ms`, awake: `${count(s.awake)} of ${count(s.bodies)}`, contacts: count(s.contacts), islands: count(s.islands) };
    for (const n of numbers) setText(n.value, texts[n.id]);
  });
  setText(solver, stats().solver ?? "");
}

export function buildPhysics() {
  if (remembered("physics", false) && !isPhone() && state()) togglePhysics(true);
}
