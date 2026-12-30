// The UV map of the selected mesh over its texture.
import { fieldsOf, selected, studio } from "./bridge.js";
import { h, setText } from "./dom.js";
import { makeSection } from "./inspector.js";
import { texturePicture } from "./textures.js";

const SIZE = 480;

export function uvMap() {
  const section = makeSection("uv/+", { id: "map", label: "Map", icon: "uv" });
  const canvas = h("canvas", { class: "uv", width: SIZE, height: SIZE, role: "img", "aria-label": "Triangles of the mesh on its texture", testid: "uv-map" });
  const note = h("p", { class: "note" });
  section.inner.append(canvas, note);
  let drawn = "";
  return { ...section, update: () => {
    const node = selected()[0];
    if (!node) return;
    let lines;
    try {
      lines = studio.uvLines(node.id);
    } catch {
      lines = new Float32Array();
    }
    const recipe = fieldsOf("material").find((f) => f.type === "texture")?.value ?? null;
    const style = getComputedStyle(document.documentElement);
    const ink = style.getPropertyValue("--space").trim();
    const key = `${node.id}|${lines.length}|${lines.reduce((s, v) => (s * 31 + v * 1000) % 1e9, 7)}|${JSON.stringify(recipe)}|${ink}`;
    if (key === drawn) return;
    drawn = key;
    draw(canvas, lines, recipe, ink);
    setText(note, lines.length ? `${lines.length / 4} edges. The frame is one texture.` : "This object has no texture coordinates yet. Choose a way to unwrap it.");
  } };
}

function draw(canvas, lines, recipe, ink) {
  const g = canvas.getContext("2d");
  g.clearRect(0, 0, SIZE, SIZE);
  const { left, top, tiles } = span(lines);
  const unit = SIZE / tiles;
  const picture = recipe && texturePicture(recipe, 128);
  if (picture instanceof HTMLCanvasElement) {
    g.globalAlpha = 0.55;
    for (let i = 0; i < tiles * tiles; i++) g.drawImage(picture, (i % tiles) * unit, Math.floor(i / tiles) * unit, unit, unit);
    g.globalAlpha = 1;
  } else {
    // A checkerboard, as the UV shading shows it on the mesh.
    g.fillStyle = "rgb(128 140 155 / .16)";
    for (let i = 0; i < 64; i++) if ((i + (i >> 3)) % 2) g.fillRect(((i % 8) * SIZE) / 8, ((i >> 3) * SIZE) / 8, SIZE / 8, SIZE / 8);
  }
  g.beginPath();
  for (let i = 0; i + 3 < lines.length; i += 4) {
    g.moveTo((lines[i] - left) * unit, (lines[i + 1] - top) * unit);
    g.lineTo((lines[i + 2] - left) * unit, (lines[i + 3] - top) * unit);
  }
  g.strokeStyle = ink;
  g.lineWidth = lines.length > 8000 ? 0.7 : 1.6;
  g.stroke();
  if (tiles === 1) return;
  g.setLineDash([6, 5]);
  g.strokeStyle = "rgb(128 140 155 / .9)";
  g.strokeRect(-left * unit, -top * unit, unit, unit);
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
