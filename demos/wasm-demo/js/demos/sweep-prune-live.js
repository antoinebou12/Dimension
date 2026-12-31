// Many boxes that move, and how much work each picture is.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";

const SHAPES = { spread: ["Spread out", 2.7, 1.25], tower: ["A tower", 0.32, 1.35] };

export function mount(root, { SweepField }) {
  const kind = choice(root, "Boxes", Object.entries(SHAPES).map(([id, [name]]) => [id, name]), "spread", () => load());
  const canvas = stage(root, "Many boxes that fly around. Boxes that overlap another one are orange.");
  const say = caption(root);
  const numbers = readouts(root, { all: "Pairs of all boxes", checks: "Compared", found: "Overlap", swaps: "Swaps to sort" });
  const bar = controls(root);
  const count = bar.slider("Boxes", { min: 20, max: 600, step: 20, value: 200, format: (v) => String(v) }, () => load());
  const speed = bar.slider("Speed", { min: 0, max: 3, step: 0.1, value: 0.4, format: (v) => `${v} m/s` });
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [2.8, 1.45] });
  let field = null;
  let dirty = true;

  function load() {
    field?.free();
    const [, wide, high] = SHAPES[kind.value];
    field = new SweepField(count.value, 1.6 / Math.sqrt(count.value), wide, high);
    say(kind.value === "tower"
      ? "All boxes are above each other. Their shadows on the ground overlap, so the line drops almost nothing. Here it should sweep from the bottom to the top."
      : "Most boxes are far away from each other from left to right, and the line never compares them. The faster they move, the more often two of them change places.");
    dirty = true;
  }

  function draw() {
    const boxes = field.boxes();
    const busy = new Set();
    field.order().forEach((i, stop) => {
      const found = field.found(stop);
      if (found.length) busy.add(i);
      found.forEach((j) => busy.add(j));
    });
    view.clear();
    for (let i = 0; i < boxes.length / 4; i++) {
      const [x, y, X, Y] = boxes.subarray(4 * i, 4 * i + 4);
      const color = busy.has(i) ? colors.s2 : colors.s1;
      view.polygon([[x, y, 0], [X, y, 0], [X, Y, 0], [x, Y, 0]], { fill: fade(color, 0.25), stroke: color, width: 1.2, lift: busy.has(i) ? 1 : 0 });
    }
    view.flush();
    const [checks, found, swaps] = field.counts();
    const n = boxes.length / 4;
    numbers.set({ all: String((n * (n - 1)) / 2), checks: String(checks), found: String(found), swaps: String(swaps) });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (speed.value) {
        field.step(speed.value * Math.min(dt, 0.05));
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
