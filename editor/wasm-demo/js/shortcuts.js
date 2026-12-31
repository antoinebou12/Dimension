// Keys, and the window that lists them.
import { COMMANDS, TOOLS, invoke, isBusyTyping } from "./commands.js";
import { h } from "./dom.js";
import { icon } from "./icons.js";
import { anyOpen, dialog } from "./popover.js";

const byKeys = () => {
  const map = new Map();
  for (const [name, c] of Object.entries(COMMANDS)) if (c.keys) map.set(c.keys.toLowerCase(), name);
  map.set("delete", "delete").set("backspace", "delete").set("ctrl+shift+z", "redo").set("home", "home");
  return map;
};
let map = null;

const chord = (event) => {
  const key = event.key === " " ? "space" : event.key.toLowerCase();
  // Shift is already part of a sign like "?".
  const shift = event.shiftKey && (/^[a-z]$/.test(key) || key.length > 1);
  return `${event.ctrlKey || event.metaKey ? "ctrl+" : ""}${shift ? "shift+" : ""}${key}`;
};

export function listenForKeys() {
  map = byKeys();
  addEventListener("keydown", (event) => {
    if (event.defaultPrevented || event.isComposing || event.altKey) return;
    const keys = chord(event);
    const always = ["ctrl+k", "ctrl+s"].includes(keys);
    if (document.querySelector("dialog[open]") && !always) return;
    if ((isBusyTyping() || anyOpen()) && !always) return;
    const focused = document.activeElement;
    const onButton = focused?.matches("button, a, [role=slider]") && focused.matches(":focus-visible");
    if ((keys === "space" || keys === "enter") && onButton) return;
    const name = map.get(keys);
    if (!name || (event.repeat && !["undo", "redo", "step"].includes(name))) return;
    event.preventDefault();
    invoke(name);
  });
}

export function showShortcuts() {
  const row = (label, name, keys) => h("li", {}, icon(name), h("span", { text: label }), h("kbd", { text: keys }));
  const of = (...names) => names.map((n) => row(COMMANDS[n].label, COMMANDS[n].icon, COMMANDS[n].keys));
  const part = (title, rows) => h("section", {}, h("h3", { text: title }), h("ul", {}, rows));
  dialog({ title: "Shortcuts", icon: "keyboard", className: "shortcuts", testid: "shortcuts" }, h("div", { class: "body" },
    part("Tools", TOOLS.map((t) => row(t.label, t.name, t.keys))),
    part("Simulation", of("play", "step", "reset")),
    part("Edit", of("undo", "redo", "duplicate", "rename", "delete", "select-all", "select-none")),
    part("View", [row("Turn", "rotate", "Right drag"), row("Pan", "move", "Middle drag"), row("Zoom", "search", "Wheel"), row("Box select", "group", "Shift+Drag"), ...of("home", "focus", "front", "right", "top", "perspective", "orthographic", "traced")]),
    part("Window", [...of("palette", "side", "timeline"), row(COMMANDS["swap-space"].label, "cube", "W")]),
    part("Files", of("open", "save", "import", "export", "offline"))));
}
