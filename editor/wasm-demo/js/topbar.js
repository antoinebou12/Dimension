// The bar at the top: menus, the name of the scene, the two spaces, playing, and the graphics interface.
import { act, onState, state } from "./bridge.js";
import { backLink } from "./back.js";
import { COMMANDS, MENUS, allMenus, invoke, logoMenu } from "./commands.js";
import { $, h, iconButton, setAttr, setIcon } from "./dom.js";
import { segmented } from "./fields.js";
import { icon } from "./icons.js";
import { menuBar, showMenu } from "./menu.js";
import { onPhysics, physicsOpen } from "./physics.js";
import { attach, backend, busy, onBackend } from "./viewport.js";

const command = (name, props = {}) => iconButton(COMMANDS[name].icon, COMMANDS[name].label, () => invoke(name), { keys: COMMANDS[name].keys, testid: `top-${name}`, ...props });

export function buildTopbar() {
  const logo = h("button", { type: "button", class: "logo", "aria-label": "Dimension", tip: "Dimension", "aria-haspopup": "menu", "aria-expanded": "false", testid: "logo", onclick: () => showMenu(logoMenu, logo, { label: "Dimension" }) }, h("img", { src: "../mathlib/icon.svg", alt: "" }));
  const burger = iconButton("menu", "Menu", () => showMenu(allMenus, burger, { label: "Menu" }), { class: "burger", "aria-haspopup": "menu", "aria-expanded": "false", testid: "burger" });
  const name = h("input", { type: "text", "aria-label": "Name of the scene", spellcheck: false, maxlength: "80", testid: "scene-name" });
  const holder = h("div", { class: "scene-name" }, name, h("i", { tip: "Changed since the last save" }));
  const rename = () => {
    const value = name.value.trim();
    if (value && value !== state().name) act({ type: "set", path: "name", value });
    name.value = state().name;
  };
  name.addEventListener("change", rename);
  name.addEventListener("keydown", (event) => {
    if (event.key === "Escape") name.value = state().name;
    if (event.key === "Enter" || event.key === "Escape") name.blur();
  });

  const space = (id, label, picture) => h("button", { type: "button", role: "radio", data: { to: id }, "aria-label": `${label} space`, tip: `${label} space`, keys: "W", testid: `space-${id}`, onclick: () => state().space !== id && act({ type: "space", space: id }) }, icon(picture), label);
  const rooms = [space("3d", "3D", "cube"), space("2d", "2D", "polygon")];
  const play = command("play", { class: "play", testid: "play" });
  const physics = command("physics", { class: "keep physics-button", "aria-pressed": "false" });
  const bar = menuBar(MENUS);
  const showPhysics = () => { for (const el of [physics, bar.querySelector("[data-testid=bar-physics]")]) setAttr(el, "aria-pressed", physicsOpen()); };
  onPhysics(showPhysics);
  const transport = h("div", { class: "transport", role: "group", "aria-label": "Simulation", testid: "transport" }, command("reset", { class: "keep" }), play, command("step"), physics);
  const undo = command("undo", { class: "keep" });
  const redo = command("redo", { class: "wide" });

  const engine = segmented({ value: "", label: "Graphics interface", className: "backends", items: [{ value: "webgpu", label: "WebGPU", hint: "Newer and faster" }, { value: "webgl2", label: "WebGL2", hint: "Works almost everywhere" }], onchange: (v) => !busy && v !== backend && attach(v) });
  engine.el.dataset.testid = "backends";
  for (const b of engine.el.children) b.dataset.testid = `backend-${b.dataset.value}`;
  onBackend((now) => engine.set(now));

  $("top").append(
    h("div", {}, backLink(), logo, burger, bar, holder),
    h("div", {}, h("div", { class: "spaces", role: "radiogroup", "aria-label": "Space", testid: "spaces" }, rooms), transport),
    h("div", {}, undo, redo, h("span", { class: "sep wide" }), engine.el, h("span", { class: "sep wide" }), command("share", { class: "wide" }), command("side", { class: "keep side-button", icon: "sidebar" }),
      h("button", { type: "button", class: "btn wide", testid: "export", tip: "Export", keys: "Ctrl+E", onclick: () => invoke("export") }, icon("export", "s"), h("span", { text: "Export" }))));

  onState((s, changed) => {
    if (changed("space")) for (const r of rooms) { const on = r.dataset.to === s.space; setAttr(r, "aria-checked", on); r.tabIndex = on ? 0 : -1; }
    if (changed("name") && document.activeElement !== name) name.value = s.name;
    holder.classList.toggle("changed", s.dirty);
    if (changed("name")) document.title = `${s.name} | Dimension Studio`;
    if (changed("playing")) {
      setIcon(play, s.playing ? "pause" : "play");
      setAttr(play, "aria-label", s.playing ? "Pause" : "Play");
      play.dataset.tip = s.playing ? "Pause" : "Play";
      play.classList.toggle("on", s.playing);
    }
    undo.disabled = !s.can_undo;
    redo.disabled = !s.can_redo;
    undo.dataset.tip = COMMANDS.undo.name();
  });
  $("top").querySelector(".spaces").addEventListener("keydown", (event) => {
    if (!event.key.startsWith("Arrow")) return;
    event.preventDefault();
    invoke("swap-space");
    rooms.find((r) => r.dataset.to === state().space).focus();
  });
}
