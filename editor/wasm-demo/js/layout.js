// Panels that can be moved, folded and hidden.
import { $, clamp, drag, h, isPhone, iconButton } from "./dom.js";
import { remember, remembered } from "./store.js";

export const layout = { side: remembered("side", true), time: remembered("time", true), width: remembered("width", 324), tree: remembered("tree", 40) };
const app = $("app");

function apply() {
  app.classList.toggle("no-side", !layout.side);
  app.style.setProperty("--side", `${layout.width}px`);
  app.style.setProperty("--tree", `${layout.tree}%`);
  $("time").hidden = !layout.time;
}
function change(name, value) {
  layout[name] = value;
  remember(name, value);
  apply();
}

export function toggleSide() {
  if (isPhone()) app.classList.toggle("drawer");
  else change("side", !layout.side);
}
export const toggleTime = () => change("time", !layout.time);
export const showPanels = () => { change("side", true); change("time", true); };
export function openDrawer(open) {
  if (isPhone()) app.classList.toggle("drawer", open);
}

function splitter(className, label, move, by) {
  const el = h("div", { class: className, role: "separator", tabIndex: 0, "aria-label": label, "aria-orientation": className === "split-x" ? "vertical" : "horizontal" });
  el.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    el.classList.add("dragging");
    const start = { ...layout };
    drag(event, { cursor: className === "split-x" ? "col-resize" : "row-resize", move: (x, y) => move(start, x, y), end: () => el.classList.remove("dragging") });
  });
  el.addEventListener("keydown", (event) => {
    const d = { ArrowLeft: [-16, 0], ArrowRight: [16, 0], ArrowUp: [0, -16], ArrowDown: [0, 16] }[event.key];
    if (!d) return;
    event.preventDefault();
    by({ ...layout }, ...d);
  });
  return el;
}

export function buildSide(treePanel, inspectorPanel) {
  const width = (start, x) => change("width", Math.round(clamp(start.width - x, 260, 560)));
  const height = (start, _x, y) => change("tree", Math.round(clamp(start.tree + (y / $("side").offsetHeight) * 100, 15, 80) * 10) / 10);
  $("side").append(treePanel, inspectorPanel, splitter("split-x", "Width of the panels", width, width), splitter("split-y", "Height of the scene tree", height, height));
  treePanel.querySelector("header").append(iconButton("close", "Close", () => openDrawer(false), { class: "drawer-close" }));
  $("scrim").addEventListener("click", () => openDrawer(false));
  addEventListener("keydown", (event) => event.key === "Escape" && app.classList.contains("drawer") && openDrawer(false));
  apply();
}
