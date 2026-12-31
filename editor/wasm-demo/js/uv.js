// The UV map of the selected mesh over its texture: a plane that can be moved and zoomed.
import { fieldsOf, selected, state, studio } from "./bridge.js";
import { clamp, drag, h, iconButton, setText } from "./dom.js";
import { makeSection } from "./inspector.js";
import { texturePicture } from "./textures.js";

const SIZE = 640;

/** One for each tab that shows it, `tab` keeps apart whether they are folded. */
export const uvMap = (tab) => () => {
  const section = makeSection(`${tab}/map`, { id: "map", label: "UV map", icon: "uv" });
  const canvas = h("canvas", { width: SIZE, height: SIZE, role: "img", tabIndex: 0, "aria-label": "Triangles of the mesh on its texture", testid: "uv-map" });
  const whole = iconButton("focus", "Show all", () => { view = { zoom: 1, x: 0, y: 0 }; paint(); }, { small: true, testid: "uv-fit" });
  const note = h("p", { class: "note" });
  section.inner.append(h("div", { class: "uv" }, canvas, h("div", {}, whole)), note);
  let view = { zoom: 1, x: 0, y: 0 };
  let shown = { lines: new Float32Array(), picture: null, ink: "" };
  let drawn = "", waiting = 0;
  const paint = () => {
    whole.hidden = view.zoom === 1 && !view.x && !view.y;
    waiting ||= requestAnimationFrame(() => { waiting = 0; draw(canvas, shown, view); });
  };
  /** Keeps the point below the pointer where it is. */
  const zoomAt = (x, y, by) => {
    const zoom = clamp(view.zoom * by, 0.5, 60);
    const k = zoom / view.zoom;
    view = { zoom, x: x - (x - view.x) * k, y: y - (y - view.y) * k };
    paint();
  };
  const scale = () => SIZE / canvas.getBoundingClientRect().width;
  canvas.addEventListener("wheel", (event) => {
    event.preventDefault();
    zoomAt(event.offsetX * scale(), event.offsetY * scale(), Math.exp(-clamp(event.deltaY, -120, 120) * 0.003));
  }, { passive: false });
  canvas.addEventListener("pointerdown", (event) => {
    if (event.button > 1) return;
    const from = view, k = scale();
    drag(event, { cursor: "grabbing", move: (x, y) => { view = { ...from, x: from.x + x * k, y: from.y + y * k }; paint(); } });
  });
  canvas.addEventListener("dblclick", () => whole.click());
  canvas.addEventListener("keydown", (event) => {
    const step = { ArrowLeft: [40, 0], ArrowRight: [-40, 0], ArrowUp: [0, 40], ArrowDown: [0, -40] }[event.key];
    if (step) { view.x += step[0]; view.y += step[1]; paint(); } else if (["+", "="].includes(event.key)) zoomAt(SIZE / 2, SIZE / 2, 1.25);
    else if (event.key === "-") zoomAt(SIZE / 2, SIZE / 2, 0.8);
    else return;
    event.preventDefault();
    event.stopPropagation();
  });
  return { ...section, update: () => {
    const node = selected()[0];
    if (!node) return;
    const material = fieldsOf("material");
    const recipe = material.find((f) => f.type === "texture")?.value ?? null;
    const color = material.find((f) => f.path === "material.color")?.value ?? null;
    const ink = getComputedStyle(document.documentElement).getPropertyValue("--space").trim();
    const key = `${state().space}|${node.id}|${state().edits}|${ink}|${color}|${JSON.stringify(recipe)}`;
    if (key === drawn) return;
    drawn = key;
    let lines = new Float32Array();
    try {
      lines = studio.uvLines(node.id);
    } catch { /* it has no mesh */ }
    shown = { lines, picture: recipe && tinted(texturePicture(recipe, 256), color), ink };
    paint();
    setText(note, lines.length ? `${lines.length / 4} edges. Drag to move, wheel to zoom.` : "This object has no texture coordinates yet. The tab UV unwraps it.");
  } };
};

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

function draw(canvas, { lines, picture, ink }, view) {
  const g = canvas.getContext("2d");
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, SIZE, SIZE);
  const { left, top, tiles } = span(lines);
  const unit = (SIZE / tiles) * view.zoom;
  // The texture repeats over the whole plane, so all of it that is in sight is filled.
  const cell = (at) => Math.floor(-at / unit);
  const inSight = Math.ceil(SIZE / unit) + 1;
  for (let j = cell(view.y); j < cell(view.y) + inSight; j++) for (let i = cell(view.x); i < cell(view.x) + inSight; i++) {
    const [x, y] = [view.x + i * unit, view.y + j * unit];
    // What is not one of the textures that the map uses is fainter.
    const inside = i >= 0 && j >= 0 && i < tiles && j < tiles;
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
  g.beginPath();
  for (let i = 0; i + 3 < lines.length; i += 4) {
    const [ax, ay, bx, by] = [view.x + (lines[i] - left) * unit, view.y + (lines[i + 1] - top) * unit, view.x + (lines[i + 2] - left) * unit, view.y + (lines[i + 3] - top) * unit];
    if ((ax < 0 && bx < 0) || (ay < 0 && by < 0) || (ax > SIZE && bx > SIZE) || (ay > SIZE && by > SIZE)) continue;
    g.moveTo(ax, ay);
    g.lineTo(bx, by);
  }
  g.strokeStyle = ink;
  g.lineWidth = lines.length > 8000 && view.zoom < 3 ? 0.8 : 1.8;
  g.stroke();
  g.setLineDash([8, 6]);
  g.strokeStyle = "rgb(128 140 155 / .9)";
  g.strokeRect(view.x - left * unit, view.y - top * unit, unit, unit);
  g.setLineDash([]);
}

/** A map may reach past one texture, which then repeats: whole textures around all of it. */
function span(lines) {
  let [left, top, right, bottom] = [0, 0, 1, 1];
  for (let i = 0; i + 1 < lines.length; i += 2) {
    left = Math.min(left, lines[i]);
    right = Math.max(right, lines[i]);
    top = Math.min(top, lines[i + 1]);
    bottom = Math.max(bottom, lines[i + 1]);
  }
  const whole = (low, high) => [Math.floor(low + 1e-3), Math.ceil(high - 1e-3)];
  const [[l, r], [t, b]] = [whole(left, right), whole(top, bottom)];
  return { left: l, top: t, tiles: Math.min(16, Math.max(r - l, b - t)) };
}
