// Noise along a line. The reader changes the random heights or slopes that it is made of.

import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, stage } from "../ui.js";

const COUNT = 9;
/** How far the handle of a slope is from its point. */
const ARM = 0.28;
const START = { heights: [0.35, 0.8, 0.2, 0.6, 0.95, 0.4, 0.1, 0.7, 0.45], slopes: [1, -0.6, 1.5, 0.4, -1.4, 0.9, 1.2, -1, 0.7] };

export function mount(root, { noiseLine }) {
  const mode = choice(root, "What is random", [["heights", "Random heights"], ["slopes", "Random slopes"]], "slopes", () => (dirty = true));
  const canvas = stage(root, "A smooth line through nine points. Drag the points, or pick one with the left and right arrow keys and change it with up and down.", "low");
  canvas.tabIndex = 0;
  const say = caption(root);
  const bar = controls(root);
  bar.button("Random numbers", () => {
    // A fixed row of numbers, so that everybody sees the same.
    round += 1;
    const part = (i) => (Math.sin(12.9898 * (i + 1) + 78.233 * round) * 43758.5453) % 1;
    values.heights = values.heights.map((_, i) => Math.abs(part(i)));
    values.slopes = values.slopes.map((_, i) => 1.8 * part(i + 50));
    dirty = true;
  });
  bar.button("Start again", () => {
    values = structuredClone(START);
    dirty = true;
  });
  const view = new View(canvas, { flat: true, target: [(COUNT - 1) / 2, 0, 0], fit: [COUNT / 2 + 0.05, 0.8] });
  let values = structuredClone(START);
  let round = 0;
  let chosen = 2;
  let dirty = true;

  /** Heights are drawn from −0.5 to 0.5, so that both kinds share a picture. */
  const spread = () => Math.max(1, Math.min(2, (0.34 * view.height) / view.scale));
  const place = (x, y) => [x, y * spread(), 0];
  const handleOf = (i) => {
    if (mode.value === "heights") return place(i, values.heights[i] - 0.5);
    return place(i + ARM, ARM * values.slopes[i]);
  };

  function change(i, value) {
    chosen = i;
    if (mode.value === "heights") values.heights[i] = Math.max(0, Math.min(1, value));
    else values.slopes[i] = Math.max(-1.8, Math.min(1.8, value));
    dirty = true;
  }

  draggable(view, () => values.heights.map((_, i) => ({
    at: handleOf(i),
    reach: 30,
    move: (to) => change(i, mode.value === "heights" ? to[1] / spread() + 0.5 : to[1] / spread() / ARM),
  })));
  canvas.addEventListener("keydown", (e) => {
    const [side, up] = [{ ArrowLeft: -1, ArrowRight: 1 }[e.key], { ArrowUp: 1, ArrowDown: -1 }[e.key]];
    if (!side && !up) return;
    e.preventDefault();
    if (side) chosen = Math.max(0, Math.min(COUNT - 1, chosen + side));
    else change(chosen, values[mode.value][chosen] + up * (mode.value === "heights" ? 0.05 : 0.1));
    dirty = true;
  });

  function draw() {
    const slopes = mode.value === "slopes";
    const count = Math.max(100, Math.round(view.width / 2));
    const line = noiseLine(Float64Array.from(values[mode.value]), count, slopes);
    view.clear();
    view.line(place(-0.3, slopes ? 0 : -0.5), place(COUNT - 0.7, slopes ? 0 : -0.5), colors.line, 1.5, { lift: -9 });
    for (let i = 0; i < COUNT; i++) {
      view.line(place(i, -0.55), place(i, 0.55), colors.line, 1, { lift: -10 });
      const strong = i === chosen && document.activeElement === canvas;
      if (slopes) {
        const slope = values.slopes[i];
        view.line(place(i - 0.45, -0.45 * slope), place(i + 0.45, 0.45 * slope), fade(colors.s2, 0.7), 2, { lift: 1 });
        view.dot(place(i, 0), 3.5, colors.ink, { lift: 2 });
      }
      view.dot(handleOf(i), strong ? 9 : 7, colors.s2, { lift: 3 });
    }
    const points = Array.from(line, (y, i) => place((i / (count - 1)) * (COUNT - 1), slopes ? y : y - 0.5));
    const flat = points.map((p) => view.project(p));
    view.push(0.5, (c) => {
      c.beginPath();
      flat.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
      c.strokeStyle = colors.s1;
      c.lineWidth = 3;
      c.lineJoin = "round";
      c.stroke();
    });
    view.flush();
    say(slopes
      ? "The line goes through zero at every black dot, with the slope of the orange handle. Between two dots, it changes smoothly from one slope to the next. This is Perlin noise."
      : "The line goes through every orange point and is flat there. If two neighbors have almost the same height, nothing happens between them.");
  }

  canvas.addEventListener("focus", () => (dirty = true));
  canvas.addEventListener("blur", () => (dirty = true));
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
