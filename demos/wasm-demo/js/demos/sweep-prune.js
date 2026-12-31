// A line that sweeps over a few boxes. Below, their shadows on the ground tell which ones are open.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, legend, player, readouts, stage } from "../ui.js";
import { clamp } from "../math.js";

const SHAPES = { spread: ["Spread out", 9, 0.52, 2.35, 0.62], tower: ["A tower", 9, 0.52, 0.42, 0.9] };
const [UP, GROUND] = [0.52, -0.5];

export function mount(root, { SweepField }) {
  const kind = choice(root, "Boxes", Object.entries(SHAPES).map(([id, [name]]) => [id, name]), "spread", () => load());
  const canvas = stage(root, "Boxes with their shadows on a line below, and a line that moves from left to right. Drag the boxes.");
  legend(root, [["s2", "New box"], ["s1", "Open, gets compared"], ["s3", "Overlaps"]]);
  const steps = player(root, { label: "Stop", interval: 1.1, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { checks: "Compared so far", all: "Pairs of all boxes", found: "Overlaps so far" });
  const bar = controls(root);
  const names = bar.toggle("Numbers", true, () => (dirty = true));
  const view = new View(canvas, { flat: true, target: [0, -0.02, 0], fit: [2.75, 1.45] });
  let field = null;
  let dirty = true;

  function load() {
    field?.free();
    const [, count, size, wide, high] = SHAPES[kind.value];
    field = new SweepField(count, size, wide, high);
    steps.setMax(count - 1);
    steps.restart();
    dirty = true;
  }

  function draw() {
    const boxes = field.boxes();
    const order = [...field.order()];
    const now = Math.min(steps.step, order.length - 1);
    const current = order[now];
    const [open, found] = [new Set(field.open(now)), new Set(field.found(now))];
    const row = new Map();
    const free = [];
    // Shadows that overlap go below each other.
    order.forEach((i) => {
      let k = free.findIndex((end) => end < boxes[4 * i]);
      if (k < 0) k = free.length;
      free[k] = boxes[4 * i + 2] + 0.03;
      row.set(i, k);
    });
    const gap = Math.min(0.13, 0.86 / free.length);
    const line = boxes[4 * current];
    view.clear();
    view.line([-2.7, GROUND, 0], [2.7, GROUND, 0], colors.muted, 1.5);
    order.forEach((i, k) => {
      const [x, y, X, Y] = boxes.subarray(4 * i, 4 * i + 4);
      const color = i === current ? colors.s2 : found.has(i) ? colors.s3 : open.has(i) ? colors.s1 : colors.muted;
      const quiet = color === colors.muted;
      const corners = [[x, y + UP, 0], [X, y + UP, 0], [X, Y + UP, 0], [x, Y + UP, 0]];
      view.polygon(corners, { fill: fade(color, quiet ? 0.12 : 0.32), stroke: fade(color, quiet ? 0.7 : 1), width: quiet ? 1.3 : 2.2, lift: quiet ? 0 : 2 });
      const depth = GROUND - 0.09 - gap * row.get(i);
      view.line([x, depth, 0], [X, depth, 0], fade(color, quiet ? 0.45 : 1), Math.min(9, 0.6 * gap * view.scale), { lift: quiet ? 0 : 2 });
      if (names.checked) view.text([(x + X) / 2, (y + Y) / 2 + UP, 0], String(k + 1), { dx: 0, dy: 5, align: "center", color: quiet ? colors.muted : colors.ink });
    });
    view.line([line, 1.42, 0], [line, -1.45, 0], colors.s2, 2, { lift: 5 });
    view.flush();
    let [checks, pairs] = [0, 0];
    for (let i = 0; i <= now; i++) [checks, pairs] = [checks + field.open(i).length, pairs + field.found(i).length];
    numbers.set({ checks: String(checks), all: String((order.length * (order.length - 1)) / 2), found: String(pairs) });
    const many = (count) => (count === 1 ? "one box is" : `${count} boxes are`);
    say(!now ? "The line starts at the leftmost box. Nothing else is open yet, so there is nothing to compare."
      : !open.size ? `Box ${now + 1} starts here, and no other box is open. It cannot overlap any of those on the left.`
        : `Box ${now + 1} starts here, and ${many(open.size)} still open. ${found.size ? `The height tells that it overlaps ${found.size === 1 ? "one" : found.size} of them.` : "But the heights are different, so nothing overlaps."}`);
  }

  let held = null;
  canvas.addEventListener("pointerdown", (e) => {
    const [x, y] = view.unproject(e, [0, 0, 0]);
    const boxes = field.boxes();
    for (let i = 0; i < boxes.length / 4; i++) {
      const [a, b, A, B] = boxes.subarray(4 * i, 4 * i + 4);
      if (x > a && x < A && y - UP > b && y - UP < B) held = [i, (a + A) / 2 - x, (b + B) / 2 - y];
    }
    if (held) canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!held) return;
    const [x, y] = view.unproject(e, [0, 0, 0]);
    field.place(held[0], clamp(x + held[1], -2.4, 2.4), clamp(y + held[2], -0.75, 0.65));
    dirty = true;
  });
  const stop = () => (held = null);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
  canvas.style.cursor = "grab";

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
