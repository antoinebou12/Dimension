// Keys, and the window that lists them. It is made from COMMANDS, so it is never out of date.
import { act, state } from "./bridge.js";
import { flyKey, isFlying, toggleFly } from "./camera.js";
import { COMMANDS, TOOLS, invoke, isBusyTyping } from "./commands.js";
import { copyText, h, iconButton } from "./dom.js";
import { icon } from "./icons.js";
import { blocked, dialog } from "./popover.js";
import { toast } from "./toast.js";
import { endSketch } from "./viewport.js";
import { toggleUv, uvOpen } from "./uv.js";
import { HINTS } from "./viewbar.js";

/** Other keys for the same command. */
const ALSO = { delete: ["Delete", "Backspace"], redo: ["Ctrl+Shift+Z"], home: ["Home"], "select-none": ["Shift+A"] };
const REPEAT = new Set(["undo", "redo", "step", "earlier", "later", "much-earlier", "much-later"]);
const NAMES = { " ": "space", escape: "esc", arrowleft: "←", arrowright: "→" };
let map = null;

const chord = (event) => {
  const key = NAMES[event.key.toLowerCase()] ?? event.key.toLowerCase();
  // Shift is already part of a sign like "?".
  const shift = event.shiftKey && (/^[a-z←→]$/.test(key) || key.length > 1);
  return `${event.ctrlKey || event.metaKey ? "ctrl+" : ""}${shift ? "shift+" : ""}${key}`;
};

/** Escape ends one thing at a time: flying, then a tool that waits for a click, then the large UV map, then the selection. */
function escape() {
  if (isFlying()) return toggleFly(false);
  // The points of an open outline go first, the tool stays.
  if (state().sketching) return act({ type: "tool", name: "draw" });
  if (["cut", "decal", "path", "sculpt", "field", "grab", "draw"].includes(state().tool)) return act({ type: "tool", name: "select" });
  if (uvOpen()) return toggleUv(false);
  invoke("select-none");
}

export function listenForKeys() {
  map = new Map();
  for (const [name, c] of Object.entries(COMMANDS)) for (const keys of [c.keys, ...(ALSO[name] ?? [])]) if (keys) map.set(keys.toLowerCase(), name);
  addEventListener("keydown", (event) => {
    if (event.defaultPrevented || event.isComposing) return;
    const keys = chord(event);
    const always = ["ctrl+k", "ctrl+s"].includes(keys);
    if (document.querySelector("dialog[open]") && !always) return;
    if ((isBusyTyping() || blocked()) && !always) return;
    if (flyKey(event)) return event.preventDefault();
    if (event.altKey) return;
    const focused = document.activeElement;
    const onButton = focused?.matches("button, a, [role=slider]") && focused.matches(":focus-visible");
    if ((keys === "space" || keys === "enter") && onButton) return;
    // Rows of buttons and sliders use the arrow keys themselves.
    if (/[←→]$/.test(keys) && focused?.matches("input, [role=radio], [role=menuitem], [role=tab], [role=separator]")) return;
    if (keys === "esc") return escape();
    if (keys === "enter" && state().sketching) return endSketch();
    const name = map.get(keys);
    if (!name || (event.repeat && !REPEAT.has(name))) return;
    event.preventDefault();
    invoke(name);
  });
  addEventListener("hashchange", () => location.hash === "#shortcuts" && showShortcuts());
}

/** What the mouse and the fingers do, `[action, icon, what to do]`. */
const MOUSE = {
  "Mouse in the viewport": [
    ["Select", "select", "Click"], ["Add to the selection", "plus", "Shift+Click"], ["In or out of the selection", "swap", "Ctrl+Click"], ["Select in a box", "group", "Shift+Drag"], ["End an outline", "check", "Enter"],
    ["Select nothing", "select", "Click on nothing"], ["Menu of an object", "menu", "Right click"], ["Move the view", "move", "Middle drag"], ["Zoom", "search", "Wheel"],
    ["Turn the view", "rotate", "Right drag", true], ["Fly", "fly", "Hold right + W A S D Q E", true], ["Fly faster", "speed", "Shift", true], ["Speed of flying", "speed", "Wheel while flying", true],
  ],
  "Sculpt": [
    ["Reverse Raise or Dig", "canyon", "Ctrl+Drag"], ["Smooth", "smooth", "Shift+Drag"], ["Cancel the stroke", "undo", "Esc"],
  ],
  "Scene tree": [
    ["Select a range", "group", "Shift+Click"], ["In or out of the selection", "swap", "Ctrl+Click"], ["Put into another object", "folder", "Drag onto it"], ["Take out", "export", "Drag beside the rows"],
    ["Rename", "pencil", "Double click"], ["Look at it", "focus", "Enter"], ["Next, previous", "chevron-down", "↑ ↓"], ["Fold, unfold", "chevron-right", "← →"],
  ],
  "Timeline": [["Go to a time", "timeline", "Drag on the track"], ["First, last frame", "start", "Home End"], ["60 frames", "step", "Page ↑ ↓"]],
  "Numbers": [["Change", "swap", "Drag sideways"], ["In large steps", "plus", "Shift+Drag"], ["In small steps", "minus", "Alt+Drag"], ["One step", "chevron-down", "↑ ↓"], ["Set back", "reset", "Double click the name"]],
};

export function showShortcuts() {
  if (document.querySelector("dialog.shortcuts")) return;
  const row = (label, name, keys, extra = "") => {
    const parts = keys ? keys.split("+").map((k) => h("kbd", { text: k })) : [h("small", { text: "Menu" })];
    return h("li", { data: { find: `${label} ${keys ?? ""} ${extra}`.toLowerCase() }, class: keys ? "" : "no-key" }, icon(name), h("span", { text: label }), h("span", { class: "keys" }, parts));
  };
  const parts = Object.entries(Object.groupBy(Object.entries(COMMANDS), ([, c]) => c.part)).map(([part, list]) => [part, list.map(([name, c]) => row(c.label, c.icon, c.keys, `${part} ${(ALSO[name] ?? []).join(" ")}`))]);
  for (const [part, list] of Object.entries(MOUSE)) parts.push([part, list.map(([label, name, keys, only3d]) => row(only3d ? `${label} (3D)` : label, name, keys, part))]);
  parts.push(["With each tool", TOOLS.flatMap((t) => (HINTS[t.name] ?? []).map(([name, text]) => h("li", { class: "wide", data: { find: `${t.label} ${text}`.toLowerCase() } }, icon(name), h("span", {}, h("b", { text: t.label }), ` ${text}`))))]);
  const search = h("input", { class: "input", type: "search", placeholder: "Search an action or a key", "aria-label": "Search an action or a key", autofocus: true, testid: "shortcut-search" });
  const sections = parts.map(([title, rows]) => h("section", {}, h("h3", { text: title }), h("ul", {}, rows)));
  const nothing = h("p", { class: "empty", hidden: true, text: "Nothing does that" });
  const body = h("div", { class: "body" }, sections, nothing);
  const filter = () => {
    const words = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    body.classList.toggle("searching", words.length > 0);
    for (const s of sections) {
      let left = 0;
      // What has no key is only shown to those who look for it.
      for (const li of s.querySelectorAll("li")) { li.hidden = words.length ? !words.every((w) => li.dataset.find.includes(w)) : li.classList.contains("no-key"); left += !li.hidden; }
      s.hidden = !left;
    }
    nothing.hidden = sections.some((s) => !s.hidden);
  };
  search.addEventListener("input", filter);
  filter();
  const plain = location.pathname + location.search;
  const window = dialog({ title: "Shortcuts", icon: "keyboard", className: "shortcuts", testid: "shortcuts", onclose: () => location.hash === "#shortcuts" && history.replaceState(null, "", plain) },
    h("label", { class: "search" }, icon("search", "s"), search), body);
  window.querySelector("header h2").after(iconButton("link", "Copy the link to this window", () => {
    copyText(`${location.origin}${location.pathname}#shortcuts`).then(() => toast("Link copied", "good", { icon: "link" }), (e) => toast(e.message, "bad"));
  }));
  if (!location.hash) history.replaceState(null, "", `${plain}#shortcuts`);
  search.focus();
}
