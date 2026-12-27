// A mountain in 3D, and rain that carves valleys into it.

import { View, LIGHT, colors, fade, mix, rgb } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { landColor } from "../land.js";

const SIZE = 80;
const WIDTH = 2;
const HEIGHT = 0.95;
const DROPS = 120;
/** After so much rain, the mountain is only a hill. */
const MOST = 30_000;
/** A river starts where this many times more water passed than in the middle of all places. */
const RIVER = 2;
const percent = (x) => `${(100 * x).toFixed(1)} %`;

export function mount(root, { ErosionLab }) {
  const canvas = stage(root, "A mountain in 3D. Drag to turn it.", "tall grab");
  const bar = controls(root);
  const pause = bar.button("Pause", () => {
    raining = !raining;
    if (raining && lab.drops >= MOST) start();
    label();
  });
  bar.button("Start again", () => start());
  bar.button("Another mountain", () => {
    seed += 1;
    start();
  });
  const kind = bar.select("Made of", [["layers", "Layers"], ["ridges", "Ridges"], ["warped", "Warped layers"]], "layers", () => start());
  const carry = bar.slider("What a drop can carry", { min: 1, max: 12, step: 0.5, value: 4, format: (v) => `× ${v}` }, () => adjust());
  const dry = bar.slider("Water that dries up", { min: 0, max: 20, value: 1, format: (v) => `${v} % per step` }, () => adjust());
  const rivers = bar.toggle("Show the water", true, () => (view.dirty = true));
  const first = bar.toggle("Show how it was before", false, () => (view.dirty = true));
  const numbers = readouts(root, { drops: "Drops", moved: "Earth picked up", off: "Washed off the map", kept: "Still there" });
  const view = new View(canvas, { target: [WIDTH / 2, 0.1, WIDTH / 2], fit: [1.55, 1.16], yaw: 0.6, pitch: 0.62 });
  let lab = null;
  let seed = 3;
  let raining = true;

  const label = () => (pause.textContent = raining ? "Pause" : lab.drops ? "More rain" : "Rain");

  function adjust() {
    lab.set(carry.value, dry.value / 100, 0.05);
  }

  function start() {
    lab?.free();
    lab = new ErosionLab(kind.value, SIZE, seed);
    adjust();
    raining = true;
    label();
    view.dirty = true;
  }

  function draw() {
    // Seen from below, the order of the squares would be wrong.
    view.pitch = Math.max(0.05, view.pitch);
    const heights = first.checked ? lab.firstHeights() : lab.heights();
    const water = rivers.checked && !first.checked && lab.drops > 2000 ? lab.water() : null;
    const mean = water ? water.reduce((a, b) => a + b, 0) / water.length : 1;
    const side = WIDTH / (SIZE - 1);
    const c = view.context;
    view.clear();
    const flat = new Float64Array(2 * SIZE * SIZE);
    for (let i = 0; i < SIZE * SIZE; i++) {
      const [x, y] = view.project([(i % SIZE) * side, heights[i] * HEIGHT, Math.floor(i / SIZE) * side]);
      flat[2 * i] = x;
      flat[2 * i + 1] = y;
    }
    // From the back to the front, so that nothing has to be sorted.
    const eye = [Math.sin(view.yaw), Math.cos(view.yaw)];
    const order = (forward) => Array.from({ length: SIZE - 1 }, (_, i) => (forward ? i : SIZE - 2 - i));
    const [columns, rows] = eye.map((e) => order(e > 0));
    const blue = rgb(colors.s1);
    const square = (i, j) => {
      const k = j * SIZE + i;
      const corners = [k, k + 1, k + SIZE + 1, k + SIZE];
      const [a, b, d, e] = corners.map((q) => heights[q]);
      const slopeX = (HEIGHT * (b + d - a - e)) / (2 * side);
      const slopeZ = (HEIGHT * (d + e - a - b)) / (2 * side);
      const length = Math.hypot(slopeX, 1, slopeZ);
      const lit = 0.38 + 0.78 * Math.max(0, (LIGHT[1] - LIGHT[0] * slopeX - LIGHT[2] * slopeZ) / length);
      let color = landColor(0.46 + 0.5 * ((a + b + d + e) / 4));
      // No grass on steep ground.
      const steep = Math.max(0, Math.min(1, (1 / length - 0.62) / 0.16));
      color = color.map((v, n) => v * steep + [128, 117, 108][n] * (1 - steep));
      const wet = water ? Math.min(1, Math.max(0, (water[k] + water[k + SIZE + 1]) / (2 * mean) - RIVER)) : 0;
      const [r, g, l] = color.map((v, n) => Math.min(255, Math.round((v + (blue[n] - v) * 0.85 * wet) * lit)));
      c.beginPath();
      corners.forEach((q, n) => (n ? c.lineTo(flat[2 * q], flat[2 * q + 1]) : c.moveTo(flat[2 * q], flat[2 * q + 1])));
      c.closePath();
      c.fillStyle = c.strokeStyle = `rgb(${r}, ${g}, ${l})`;
      c.fill();
      c.lineWidth = 0.7;
      c.stroke();
    };
    const wall = (points) => {
      const [from, to] = [points[0], points.at(-1)];
      const foot = [to, from].map(([x, , z]) => view.project([x, -0.06, z]));
      c.beginPath();
      points.forEach((p, i) => {
        const [x, y] = view.project(p);
        if (i) c.lineTo(x, y);
        else c.moveTo(x, y);
      });
      foot.forEach(([x, y]) => c.lineTo(x, y));
      c.closePath();
      c.fillStyle = mix(colors.shape, "#6b5a4a", 0.6);
      c.fill();
      c.strokeStyle = fade(colors.ink, 0.35);
      c.stroke();
    };
    for (const j of rows) for (const i of columns) square(i, j);
    const line = Array.from({ length: SIZE }, (_, i) => i);
    const z = eye[1] > 0 ? SIZE - 1 : 0;
    const x = eye[0] > 0 ? SIZE - 1 : 0;
    wall(line.map((i) => [i * side, heights[z * SIZE + i] * HEIGHT, z * side]));
    wall(line.map((j) => [x * side, heights[j * SIZE + x] * HEIGHT, j * side]));
    numbers.set({ drops: lab.drops.toLocaleString("en-US"), moved: percent(lab.moved), off: percent(lab.washedOff), kept: percent(lab.kept) });
  }

  start();
  legend(root, [["s1", "Much water passed here"]]);
  root.append(h("p", { class: "units" }, "All shares compare with the earth of the whole mountain at the start. A grain that is picked up five times counts five times."));
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (raining) {
        lab.rain(DROPS);
        view.dirty = true;
        if (lab.drops >= MOST) {
          raining = false;
          pause.textContent = "Again";
        }
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
