// One row of masses that even out their velocities, step by step, with a time step that may be too long.

import { View, colors, draggable } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, player, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";

const COUNT = 12;
const STEPS = 24;
const row = (value) => Array.from({ length: COUNT }, (_, i) => value(i));
const STARTS = {
  one: ["One fast mass", row((i) => (i === 4 ? 1 : 0))],
  long: ["Long wave", row((i) => 0.25 + 0.7 * Math.cos((Math.PI * (i + 0.5)) / COUNT))],
  zigzag: ["Zigzag", row((i) => 0.25 + (i % 2 ? -0.5 : 0.5))],
};
const TOP = 1.2;

export function mount(root, { neighborPasses }) {
  const shape = choice(root, "Velocities at the start", Object.entries(STARTS).map(([id, [name]]) => [id, name]), "one", () => {
    start = STARTS[shape.value][1];
    compute();
    steps.play();
  });
  const canvas = stage(root, "Twelve masses in a row, each with a bar for its velocity up or down. You can drag the bars.", "low grab");
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.35, onChange: () => (dirty = true) });
  const bar = controls(root);
  const part = bar.slider("Length of a step", { min: 0.1, max: 1.5, step: 0.05, value: 0.5, format: (v) => `${Math.round(100 * v)} % of the limit` }, () => {
    compute();
    steps.play();
  });
  const numbers = readouts(root, { mean: "Mean velocity", wobble: "Energy of the differences" });
  const view = new View(canvas, { flat: true });
  let start = STARTS.one[1];
  let rows = [];
  let axes = null;
  let dirty = true;

  const mean = (velocities) => velocities.reduce((sum, v) => sum + v, 0) / COUNT;
  const energy = (velocities) => {
    const middle = mean(velocities);
    return velocities.reduce((sum, v) => sum + (v - middle) ** 2, 0);
  };

  /** One step more than the picture shows, because each picture also shows where the next step leads. */
  function compute() {
    rows = groups(neighborPasses(start, part.value, STEPS + 1), COUNT);
    steps.go(0);
  }

  draggable(view, () => {
    if (!axes) return [];
    return rows[steps.step].map((v, i) => axes.handle([i, Math.max(-TOP, Math.min(TOP, v))], (_, y) => {
      start = rows[steps.step].map((old, k) => (k === i ? Math.max(-1, Math.min(1, y)) : Math.max(-1, Math.min(1, old))));
      compute();
    }));
  });

  function draw() {
    const now = rows[steps.step];
    const next = rows[steps.step + 1];
    view.clear();
    axes = new Plot(view, { x: [-0.7, COUNT - 0.3], y: [-TOP, TOP], box: [44, 26, -16, -12] });
    axes.axes({ y: "Velocity", xs: [], ys: [-1, -0.5, 0, 0.5, 1] });
    axes.clip(() => {
      axes.stroke([[axes.left, axes.py(0)], [axes.right, axes.py(0)]], colors.muted, 1);
      now.forEach((v, i) => axes.bar(i - 0.3, i + 0.3, Math.min(0, v), Math.max(0, v), colors.s1));
      const middle = axes.py(mean(now));
      axes.stroke([[axes.left, middle], [axes.right, middle]], colors.ink, 1.5, [6, 5]);
      next.forEach((v, i) => axes.dot([i, v], 5, colors.s3));
    });
    const [before, after] = [energy(start), energy(now)];
    const left = before > 0 ? after / before : 0;
    numbers.set({ mean: `${mean(now).toFixed(3)} m/s`, wobble: `${digits(100 * left, 3)} %` });
    say(part.value > 1
      ? left > 1
        ? "The step is longer than the limit. Each mass jumps so far past its neighbors that the differences grow. Soon the numbers explode."
        : "The step is longer than the limit. A zigzag grows now, and only slow waves still fade."
      : part.value > 0.5
        ? "Neighbors that move in opposite ways jump past each other, so their signs change. But up to the limit, no pattern can grow."
        : "Each green dot shows where a velocity goes in the next step: toward the mean of its neighbors. The dashed line is the mean of all. It never moves.");
  }

  compute();
  steps.setMax(STEPS);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
