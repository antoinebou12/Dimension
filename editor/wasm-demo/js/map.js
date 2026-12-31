// The map that a robot with SLAM draws, from above: what it knows, where it thinks it is, and where it really is.
import { act, maps, onState, selected, state, stats, studio } from "./bridge.js";
import { $, h, iconButton, isPhone, paint, setText } from "./dom.js";
import { icon } from "./icons.js";
import { remember, remembered } from "./store.js";

/** The true way, the way of the wheels, a link of the graph, and a link that closes a loop. */
const LINES = [["#1f9d57", 2], ["#e5484d", 1.5], ["#4f83ff", 1], ["#f0a020", 1.5]];
const PLACES = ["#1f9d57", "#e5484d", "#2f6bff"];

let on = remembered("map-picture", true);
let inset, canvas, name, numbers;
let shown = null;
let drawn = "", drawnAt = 0;
const cells = document.createElement("canvas");
const watchers = new Set();
/** Calls `f` when the map comes or goes. */
export const onMap = (f) => watchers.add(f);
export const mapOn = () => on;
export const hasMaps = () => state().space === "3d" && state().tree.some((n) => n.kind === "slam");
export function toggleMap(next = !on) {
  on = next;
  remember("map-picture", on);
  show();
}
function show() {
  inset.hidden = !on || !hasMaps();
  drawn = "";
  for (const f of watchers) f();
}

/** The map of what is selected comes first. */
function pick(all) {
  const ids = selected().map((n) => n.id);
  return all.find((m) => ids.some((id) => id === m.id || id === m.robot || id === m.sensor)) ?? all.find((m) => m.id === shown) ?? all[0];
}
const length = (m) => (m < 1 ? `${Math.round(m * 100)} cm` : `${m.toFixed(1)} m`);

/** Paints the map a few times a second. */
export function paintMap() {
  if (inset.hidden) return;
  const now = performance.now();
  const key = `${stats().time}|${state().revision}|${canvas.clientWidth}`;
  if (key === drawn || now - drawnAt < 120) return;
  [drawn, drawnAt] = [key, now];
  const all = maps();
  const map = pick(all);
  inset.classList.toggle("waits", !map);
  shown = map?.id ?? null;
  setText(name, all.length > 1 ? map.name : "");
  if (!map) return;
  for (const [el, text] of numbers.map((el, i) => [el, [length(map.error), length(map.wheel_error), map.loops][i]])) setText(el, text);

  const [width, height] = map.size;
  const rgba = studio.mapPicture(map.id);
  paint(cells, rgba, width, height);
  let [left, top, right, bottom] = [width, height, 0, 0];
  for (let i = 0; i < width * height; i++) {
    if (!rgba[4 * i + 3]) continue;
    const x = i % width, y = (i / width) | 0;
    [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x + 1), Math.max(bottom, y + 1)];
  }
  const pen = canvas.getContext("2d");
  pen.clearRect(0, 0, canvas.width, canvas.height);
  if (right <= left) return;
  const scale = Math.min(canvas.width / (right - left + 4), canvas.height / (bottom - top + 4));
  const x0 = canvas.width / 2 - scale * (left + right) / 2, y0 = canvas.height / 2 - scale * (top + bottom) / 2;
  pen.imageSmoothingEnabled = false;
  pen.drawImage(cells, x0, y0, width * scale, height * scale);

  const far = map.corner[1] - height * map.cell;
  const px = (x) => x0 + ((x - map.corner[0]) / map.cell) * scale, py = (z) => y0 + ((z - far) / map.cell) * scale;
  const lines = studio.mapLines(map.id);
  LINES.forEach(([color, thick], kind) => {
    pen.beginPath();
    for (let i = 0; i < lines.length; i += 5) {
      if (lines[i + 4] !== kind) continue;
      pen.moveTo(px(lines[i]), py(lines[i + 1]));
      pen.lineTo(px(lines[i + 2]), py(lines[i + 3]));
    }
    [pen.strokeStyle, pen.lineWidth, pen.globalAlpha] = [color, thick * 1.5, kind === 1 ? 0.6 : 0.9];
    pen.stroke();
  });
  map.places.forEach(([x, z, angle], i) => {
    const r = i === 2 ? 11 : 8;
    pen.save();
    pen.translate(px(x), py(z));
    pen.rotate(-angle);
    pen.globalAlpha = 1;
    pen.beginPath();
    pen.moveTo(1.3 * r, 0);
    pen.lineTo(-r, 0.8 * r);
    pen.lineTo(-0.5 * r, 0);
    pen.lineTo(-r, -0.8 * r);
    pen.closePath();
    [pen.fillStyle, pen.strokeStyle, pen.lineWidth] = [PLACES[i], "#fff", 2.5];
    pen.stroke();
    pen.fill();
    pen.restore();
  });
}

export function buildMap() {
  canvas = h("canvas", { width: 520, height: 372, role: "img", "aria-label": "The map that the robot draws" });
  name = h("span", { class: "grow" });
  const number = (i, label, className) => {
    const text = h("span", { class: "num" });
    return [text, h("span", { class: `map-number ${className}`, tip: label, "aria-label": label }, icon(i, "s"), text)];
  };
  const parts = [number("slam", "How far off the robot thinks it is", "guess"), number("circle", "How far off its wheels alone are", "wheels"), number("loop", "Loops that it closed", "loops")];
  numbers = parts.map((part) => part[0]);
  const settings = () => shown && act({ type: "select", ids: [shown] });
  inset = h("section", { class: "map-picture", hidden: true, "aria-label": "Robot map", testid: "map-picture" }, canvas,
    h("p", { text: "This robot has no sensor that measures" }),
    h("footer", {}, ...parts.map((part) => part[1]), name,
      iconButton("settings", "SLAM settings", settings, { small: true, testid: "map-settings" }),
      iconButton("close", "Close", () => toggleMap(false), { small: true })));
  $("view").append(inset);
  if (isPhone() && remembered("map-picture", null) === null) on = false;
  onState((_s, changed) => { if (changed("space", "selection", "tree")) show(); });
}
