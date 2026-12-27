// A net that moves. The reader pulls on it and decides how many rounds each picture gets.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Stopwatch, controls, digits, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, SPACING] = [20, 14, 0.05];

export function mount(root, { VbdNet }) {
  const canvas = stage(root, "A net that hangs from two corners and swings. Pull on it.", "tall grab");
  const bar = controls(root);
  const rounds = bar.slider("Rounds in each picture", { min: 1, max: 60, value: 15 });
  const stiffness = bar.slider("Stiffness", { min: 1, max: 6, step: 0.5, value: 4, format: (v) => `${Number((10 ** v).toPrecision(2)).toLocaleString("en-US")} N/m` }, (v) => (net.stiffness = 10 ** v));
  bar.button("Start again", () => start());
  const numbers = readouts(root, { stretch: "Longest spring", solves: "Moves in a picture", time: "Computing time" });
  const view = new View(canvas, { flat: true, target: [0, -0.52, 0], fit: [0.95, 0.68] });
  const watch = new Stopwatch();
  let net = null;
  let springs = [];
  let hand = null;

  function start() {
    net?.free();
    net = new VbdNet(COLUMNS, ROWS, SPACING, 10 ** stiffness.value);
    springs = net.springs();
    // It starts folded to one side and swings down.
    const flat = net.points();
    for (let i = 0; i < flat.length / 2; i++) {
      const [column, row] = [i % COLUMNS, Math.floor(i / COLUMNS)];
      if (row) net.place(i, flat[2 * i] + 0.035 * row * Math.sin((Math.PI * column) / (COLUMNS - 1)), -SPACING * row * 0.85);
    }
    hand = null;
    watch.value = 0;
  }

  const point = (flat, i) => [flat[2 * i], flat[2 * i + 1], 0];
  draggable(view, () => {
    const flat = net.points();
    return Array.from({ length: flat.length / 2 }, (_, i) => ({
      at: point(flat, i),
      reach: 30,
      move: ([x, y]) => {
        if (hand?.i !== i) net.hold(i, true);
        hand = { i, target: [Math.max(-1, Math.min(1, x)), Math.max(-1.25, Math.min(0.25, y))] };
      },
    }));
  });
  const letGo = () => {
    if (hand) net.hold(hand.i, false);
    hand = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    const flat = net.points();
    const held = net.held();
    view.clear();
    const screen = Array.from({ length: flat.length / 2 }, (_, i) => view.project(point(flat, i)));
    view.push(0, (c) => {
      c.lineWidth = 1.6;
      // One path for each shade of red, instead of one for each spring.
      const shades = Array.from({ length: 9 }, () => new Path2D());
      for (let i = 0; i < springs.length; i += 2) {
        const [a, b] = [springs[i], springs[i + 1]];
        const stretch = Math.hypot(flat[2 * a] - flat[2 * b], flat[2 * a + 1] - flat[2 * b + 1]) / SPACING - 1;
        const path = shades[Math.max(0, Math.min(8, Math.round(16 * stretch)))];
        path.moveTo(screen[a][0], screen[a][1]);
        path.lineTo(screen[b][0], screen[b][1]);
      }
      shades.forEach((path, i) => {
        c.strokeStyle = mix(colors.s1, colors.bad, i / 8);
        c.stroke(path);
      });
    });
    held.forEach((h, i) => h && view.dot(point(flat, i), hand?.i === i ? 8 : 6, hand?.i === i ? colors.s2 : colors.ink, { lift: 1 }));
    view.line([-1.2, 0.012, 0], [1.2, 0.012, 0], fade(colors.muted, 0.5), 3, { lift: -1 });
    view.flush();
    numbers.set({ stretch: `${digits(100 * net.stretch, 2)} % too long`, solves: (rounds.value * (flat.length / 2 - 2)).toLocaleString("en-US"), time: `${digits(watch.value, 2)} ms` });
  }

  start();
  return {
    redraw: () => draw(),
    frame() {
      if (hand) {
        // The hand is not faster than 3 m/s.
        const flat = net.points();
        const way = hand.target.map((x, k) => x - flat[2 * hand.i + k]);
        const part = Math.min(1, 0.05 / (Math.hypot(...way) || 1));
        net.place(hand.i, flat[2 * hand.i] + part * way[0], flat[2 * hand.i + 1] + part * way[1]);
      }
      watch.run(() => net.step(rounds.value));
      draw();
      view.dirty = false;
    },
  };
}
