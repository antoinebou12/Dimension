// The UV map of the selected mesh over its texture: small in the properties, or large beside the viewport.
import { fieldsOf, onState, selected, state, studio } from "./bridge.js";
import { focusView } from "./commands.js";
import { $, clamp, drag, h, iconButton, setText } from "./dom.js";
import { icon } from "./icons.js";
import { makeSection } from "./inspector.js";
import { openDrawer } from "./layout.js";
import { texturePicture } from "./textures.js";
import { redraw } from "./viewport.js";

const SIZE = 640;
const HOME = { zoom: 1, x: 0, y: 0 };
const NOTHING = { key: "", lines: new Float32Array(), part: span([]), picture: null, ink: "" };

/** The map on a canvas that can be moved and zoomed. `onpick` gets the place of a click, counted in textures. */
function plane({ testid, fit, pad = 0, onpick }) {
  const canvas = h("canvas", { width: SIZE, height: SIZE, role: "img", tabIndex: 0, "aria-label": "Triangles of the mesh on its texture", testid });
  const whole = iconButton("focus", "Show all", () => { view = HOME; paint(); }, { small: true, testid: fit });
  let view = HOME;
  let shown = NOTHING;
  let mark = null;
  let waiting = 0;
  const paint = () => {
    whole.hidden = view.zoom === 1 && !view.x && !view.y;
    waiting ||= requestAnimationFrame(() => { waiting = 0; draw(canvas, shown, frameOf(), mark); });
  };
  /** The largest square on the canvas. Moves are counted in its side, so they stay the same at another size. */
  const square = () => {
    const side = Math.max(1, Math.min(canvas.width, canvas.height) - 2 * pad * devicePixelRatio);
    return { side, left: (canvas.width - side) / 2, top: (canvas.height - side) / 2 };
  };
  /** Where the first texture of the map starts on the canvas, and the size of one. */
  const frameOf = () => {
    const { side, left, top } = square();
    const { part } = shown;
    const unit = (side / part.tiles) * view.zoom;
    const middle = (count) => (Math.max(0, part.tiles - count) / 2) * unit;
    return { ...part, unit, x: left + view.x * side + middle(part.across), y: top + view.y * side + middle(part.down) };
  };
  const pixel = (event) => {
    const box = canvas.getBoundingClientRect();
    return [((event.clientX - box.left) * canvas.width) / box.width, ((event.clientY - box.top) * canvas.height) / box.height];
  };
  /** Keeps the point below the pointer where it is. */
  const zoomAt = ([px, py], by) => {
    const { side, left, top } = square();
    const [x, y] = [(px - left) / side, (py - top) / side];
    const zoom = clamp(view.zoom * by, 0.5, 60);
    const k = zoom / view.zoom;
    view = { zoom, x: x - (x - view.x) * k, y: y - (y - view.y) * k };
    paint();
  };
  const middle = () => [canvas.width / 2, canvas.height / 2];
  canvas.addEventListener("wheel", (event) => {
    event.preventDefault();
    zoomAt(pixel(event), Math.exp(-clamp(event.deltaY, -120, 120) * 0.003));
  }, { passive: false });
  canvas.addEventListener("pointerdown", (event) => {
    if (event.button > 1) return;
    const from = view;
    const perPixel = canvas.width / canvas.getBoundingClientRect().width / square().side;
    let moved = false;
    drag(event, {
      cursor: "grabbing",
      move: (x, y) => {
        moved ||= Math.hypot(x, y) > 3;
        if (!moved) return;
        view = { ...from, x: from.x + x * perPixel, y: from.y + y * perPixel };
        paint();
      },
      end: (_x, _y, last) => {
        if (moved || last.type !== "pointerup" || event.button !== 0 || !onpick) return;
        const { left, top, unit, x, y } = frameOf();
        const [px, py] = pixel(last);
        onpick(left + (px - x) / unit, top + (py - y) / unit);
      },
    });
  });
  // Two clicks at the same place pick two triangles, so only the map without a choice has this.
  if (!onpick) canvas.addEventListener("dblclick", () => whole.click());
  canvas.addEventListener("keydown", (event) => {
    const step = { ArrowLeft: [0.06, 0], ArrowRight: [-0.06, 0], ArrowUp: [0, 0.06], ArrowDown: [0, -0.06] }[event.key];
    if (step) { view = { ...view, x: view.x + step[0], y: view.y + step[1] }; paint(); } else if (["+", "="].includes(event.key)) zoomAt(middle(), 1.25);
    else if (event.key === "-") zoomAt(middle(), 0.8);
    else return;
    event.preventDefault();
    event.stopPropagation();
  });
  return {
    canvas, whole, paint,
    /** Shows the map of an object. True if its triangles are others than before. */
    show(node) {
      const next = node ? mapOf(node, shown.key) : NOTHING;
      if (!next || next === shown) return false;
      const same = next.id === shown.id && next.lines.length === shown.lines.length && next.lines.every((v, i) => v === shown.lines[i]);
      shown = next;
      if (!same) mark = null;
      paint();
      return !same;
    },
    mark(corners) { mark = corners; paint(); },
    get edges() { return shown.lines.length / 4; },
  };
}

/** Lines and texture of an object, or null if they are still those with the key `known`. */
function mapOf(node, known) {
  const material = fieldsOf("material");
  const recipe = material.find((f) => f.type === "texture")?.value ?? null;
  const color = material.find((f) => f.path === "material.color")?.value ?? null;
  const ink = getComputedStyle(document.documentElement).getPropertyValue("--space").trim();
  const key = `${state().space}|${node.id}|${state().edits}|${ink}|${color}|${JSON.stringify(recipe)}`;
  if (key === known) return null;
  let lines = new Float32Array();
  try {
    lines = studio.uvLines(node.id);
  } catch { /* it has no mesh */ }
  return { key, id: node.id, lines, part: span(lines), picture: recipe && tinted(texturePicture(recipe, 256), color), ink };
}
const MISSING = "This object has no texture coordinates yet. The tab UV unwraps it.";

/** One for each tab that shows it, `tab` keeps apart whether they are folded. */
export function uvMap(tab) {
  return () => smallMap(tab);
}
function smallMap(tab) {
  const section = makeSection(`${tab}/map`, { id: "map", label: "UV map", icon: "uv" });
  const map = plane({ testid: "uv-map", fit: "uv-fit" });
  const note = h("p", { class: "note" });
  section.inner.append(h("div", { class: "uv" }, map.canvas, h("div", {}, map.whole)), note);
  return { ...section, update: () => {
    if (!selected()[0]) return;
    map.show(selected()[0]);
    setText(note, map.edges ? `${map.edges} edges. Drag to move, wheel to zoom.` : MISSING);
  } };
}

let large = null;
const watchers = new Set();
export const onUv = (f) => watchers.add(f);
export const uvOpen = () => !!large && !large.el.hidden;

/** The large map shares the place of the viewport with it. */
export function toggleUv(open = !uvOpen()) {
  if (open && !large) large = buildLarge();
  if (!large || large.el.hidden === !open) return;
  const focused = large.el.contains(document.activeElement);
  large.el.hidden = !open;
  $("app").classList.toggle("with-uv", open);
  if (open) {
    openDrawer(false);
    large.update();
  } else {
    large.forget();
    if (focused) focusView();
  }
  for (const f of watchers) f(open);
}
/** Marks the triangle of an object under a point of the viewport. */
export function markInView(id, x, y) {
  large.update();
  large.pick(id, x, y, false);
}

function buildLarge() {
  const note = h("p", { class: "note", testid: "uv-note" });
  const name = h("small");
  const map = plane({ testid: "uv-large", fit: "uv-large-fit", pad: 20, onpick: (u, v) => selected()[0] && pick(selected()[0].id, u, v, true) });
  const el = h("section", { class: "uv-side slab", hidden: true, "aria-label": "UV map", testid: "uv-view" },
    h("header", {}, icon("uv", "tint"), h("h2", { text: "UV map" }), name, h("span", { class: "grow" }), map.whole,
      iconButton("close", "Close", () => toggleUv(false), { small: true, keys: "Esc", testid: "uv-close" })),
    h("div", { class: "plane" }, map.canvas), note);
  const say = (number, count) => {
    const text = !selected()[0] ? "Select an object to see its map" : !map.edges ? MISSING
      : number === undefined ? "Click a triangle here or on the object. Where several lie over each other, click again." : count > 1 ? `Triangle ${number + 1}. ${count} sides share this place, click the map for the next one.` : `Triangle ${number + 1}`;
    setText(note, text);
  };
  const forget = () => {
    map.mark(null);
    studio.forgetFace();
    redraw();
    say();
  };
  const pick = (id, x, y, flat) => {
    const [number, count, ...corners] = studio.markFace(id, x, y, flat);
    map.mark(corners.length ? corners : null);
    redraw();
    say(number, count);
  };
  const update = () => {
    const node = selected()[0];
    setText(name, node?.name ?? "");
    if (map.show(node)) forget();
    else if (!note.textContent) say();
  };
  new ResizeObserver(() => {
    const scale = Math.min(devicePixelRatio, 2);
    map.canvas.width = Math.max(1, Math.round(map.canvas.clientWidth * scale));
    map.canvas.height = Math.max(1, Math.round(map.canvas.clientHeight * scale));
    map.paint();
  }).observe(map.canvas);
  onState((s, changed) => {
    if (!uvOpen()) return;
    if (s.space === "2d") toggleUv(false);
    else if (changed("revision", "selection")) update();
  });
  $("view").after(el);
  return { el, update, pick, forget };
}

/** The texture as the object shows it: its color multiplies the texture. Null if there is no picture. */
function tinted(picture, color) {
  if (!(picture instanceof HTMLCanvasElement)) return null;
  if (color) {
    const g = picture.getContext("2d");
    g.globalCompositeOperation = "multiply";
    g.fillStyle = color;
    g.fillRect(0, 0, picture.width, picture.height);
  }
  return picture;
}

function draw(canvas, { lines, picture, ink }, { left, top, across, down, gap, unit, x: startX, y: startY }, mark) {
  const g = canvas.getContext("2d");
  const { width: W, height: H } = canvas;
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, W, H);
  // The texture repeats over the whole plane, so all of it that is in sight is filled.
  const range = (start, size) => [Math.floor(-start / unit), Math.floor((size - start) / unit)];
  const [[i0, i1], [j0, j1]] = [range(startX, W), range(startY, H)];
  for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) {
    const [x, y] = [startX + i * unit, startY + j * unit];
    // What is not one of the textures that the map uses is fainter.
    const inside = i >= 0 && j >= 0 && i < across && j < down;
    if (picture) {
      g.globalAlpha = inside ? 0.85 : 0.2;
      g.drawImage(picture, x, y, unit, unit);
    } else {
      // A checkerboard, as the UV shading shows it on the mesh.
      g.globalAlpha = inside ? 0.2 : 0.07;
      g.fillStyle = "rgb(128 140 155)";
      for (let k = 0; k < 64; k++) if ((k + (k >> 3)) % 2) g.fillRect(x + ((k % 8) * unit) / 8, y + ((k >> 3) * unit) / 8, unit / 8, unit / 8);
    }
  }
  g.globalAlpha = 1;
  const at = (u, v) => [startX + (u - left) * unit, startY + (v - top) * unit];
  g.beginPath();
  for (let i = 0; i + 3 < lines.length; i += 4) {
    const [ax, ay] = at(lines[i], lines[i + 1]);
    const [bx, by] = at(lines[i + 2], lines[i + 3]);
    if ((ax < 0 && bx < 0) || (ay < 0 && by < 0) || (ax > W && bx > W) || (ay > H && by > H)) continue;
    g.moveTo(ax, ay);
    g.lineTo(bx, by);
  }
  // Lines that are close together are thin and faint, so that the shape stays visible.
  const free = clamp((gap * unit) / (14 * devicePixelRatio), 0.15, 1);
  g.strokeStyle = ink;
  g.globalAlpha = 0.25 + 0.75 * free;
  g.lineWidth = 0.7 + 1.1 * free;
  g.stroke();
  g.globalAlpha = 1;
  if (mark) {
    // The color of the mark in the viewport.
    g.beginPath();
    for (let i = 0; i < 6; i += 2) g.lineTo(...at(mark[i], mark[i + 1]));
    g.closePath();
    g.fillStyle = "rgb(255 212 71 / .55)";
    g.fill();
    g.strokeStyle = "rgb(255 212 71)";
    g.lineWidth = 4;
    g.lineJoin = "round";
    g.stroke();
  }
  g.setLineDash([8, 6]);
  g.lineWidth = 1.8;
  g.strokeStyle = "rgb(128 140 155 / .9)";
  g.strokeRect(...at(0, 0), unit, unit);
  g.setLineDash([]);
}

/** A map may reach past one texture, which then repeats: whole textures around all of it. `gap` is about the space between two lines. */
function span(lines) {
  const [low, high] = [[Infinity, Infinity], [-Infinity, -Infinity]];
  let length = 0;
  for (let i = 0; i + 3 < lines.length; i += 4) {
    for (let k = 0; k < 4; k++) {
      low[k % 2] = Math.min(low[k % 2], lines[i + k]);
      high[k % 2] = Math.max(high[k % 2], lines[i + k]);
    }
    length += Math.hypot(lines[i + 2] - lines[i], lines[i + 3] - lines[i + 1]);
  }
  const whole = (k) => [Math.floor(Math.min(0, low[k] + 1e-3)), Math.ceil(Math.max(1, high[k] - 1e-3))];
  const [[l, r], [t, b]] = [whole(0), whole(1)];
  // A grid of triangles with one unit between its lines has 3.4 units of line in each square.
  const gap = length ? (3.4 * (high[0] - low[0]) * (high[1] - low[1])) / length : 1;
  return { left: l, top: t, across: r - l, down: b - t, tiles: Math.min(16, Math.max(r - l, b - t)), gap };
}
