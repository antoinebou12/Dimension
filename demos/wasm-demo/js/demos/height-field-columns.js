// One row of water columns from the side: what the method stores, and how a wave comes out of it.

import { View, colors, fade, mix } from "../view.js";
import { controls, digits, legend, readouts, stage } from "../ui.js";

const [COLUMNS, SPACING] = [48, 0.06];
const LENGTH = COLUMNS * SPACING;
/** The wave would be too quick to follow. */
const SLOW = 0.35;

export function mount(root, { BasinLab }) {
  const canvas = stage(root, "Columns of water from the side, with an arrow for the speed of each surface. Click to lift the water.");
  legend(root, [["s1", "Column of water"], ["s2", "Speed of its surface"], ["ink", "A point that moves with √(gravity × depth)"]]);
  const bar = controls(root);
  const depth = bar.slider("Depth of the water", { min: 0.1, max: 1, step: 0.05, value: 0.5, format: (v) => `${Math.round(100 * v)} cm` }, () => restart());
  const paused = bar.toggle("Pause", false);
  bar.button("One small step", () => {
    paused.checked = true;
    advance(0.9 * lab.stepLimit());
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { speed: "Speed of long waves", limit: "Longest small step", highest: "Highest column", volume: "Average height" });
  const view = new View(canvas, { flat: true, target: [LENGTH / 2, 0.62, 0], fit: [LENGTH / 2 + 0.05, 0.68] });
  let lab = null;
  let time = 0;
  let marked = true;

  function restart() {
    lab?.free();
    lab = new BasinLab(COLUMNS, 1, SPACING, depth.value, 0.1);
    lab.raise(0, 0.5 * SPACING, 0.6, 0.18, SPACING);
    time = 0;
    marked = true;
    numbers.set({ speed: `${digits(lab.waveSpeed())} m/s`, limit: `${digits(1000 * lab.stepLimit())} ms` });
    view.dirty = true;
  }

  function advance(step) {
    lab.step(step);
    time += step;
    view.dirty = true;
  }

  canvas.addEventListener("click", (e) => {
    const [x] = view.unproject(e);
    if (x < 0 || x > LENGTH) return;
    lab.raise(x, 0.5 * SPACING, 0.35, 0.12, SPACING);
    // The point belongs to the first wave only.
    marked = false;
    view.dirty = true;
  });

  function draw() {
    const [heights, speeds] = [lab.heights(), lab.speeds()];
    view.clear();
    const { context: c } = view;
    const [, floor, , k] = view.project([0, 0, 0]);
    heights.forEach((height, i) => {
      const [x, y] = view.project([i * SPACING, height, 0]);
      c.fillStyle = mix(colors.s1, colors.stage, i % 2 ? 0.12 : 0);
      c.fillRect(x + 0.5, y, SPACING * k - 1, floor - y);
    });
    const level = depth.value;
    view.line([0, level, 0], [LENGTH, level, 0], colors.muted, 1, { dash: [5, 5] });
    speeds.forEach((speed, i) => view.arrow([(i + 0.5) * SPACING, heights[i], 0], [0, 0.3 * speed, 0], colors.s2, 2));
    view.line([0, 0, 0], [LENGTH, 0, 0], colors.shape, 3);
    if (marked) {
      // It bounces off the walls like the wave.
      const way = (time * lab.waveSpeed()) % (2 * LENGTH);
      const x = way < LENGTH ? way : 2 * LENGTH - way;
      view.line([x, 0, 0], [x, level + 0.26, 0], fade(colors.ink, 0.5), 1.5);
      view.dot([x, level + 0.26, 0], 6, colors.ink);
    }
    view.flush();
    const average = heights.reduce((a, b) => a + b, 0) / COLUMNS;
    numbers.set({ highest: `${(100 * Math.max(...heights)).toFixed(1)} cm`, volume: `${(100 * average).toFixed(2)} cm` });
  }

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (!paused.checked) advance(SLOW * dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
