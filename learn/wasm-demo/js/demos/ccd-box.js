// A turning box that comes closer to a wall in jumps that are always too short to touch it.

import { View, colors, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";

const [WIDTH, HEIGHT, DISTANCE] = [1, 0.4, 2.4];

export function mount(root, { ccdJumps }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A box that turns while it flies toward a wall. Each outline is the end of a safe jump.");
  const chart = lineChart(right, { title: "Distance from the wall", x: "Jump", y: "Meters", height: 200 });
  const numbers = readouts(right, { count: "Jumps", time: "Time so far", gap: "Distance" });
  const steps = player(root, { label: "Jump", interval: 0.5, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const turn = bar.slider("Turns in the step", { min: 0, max: 3, step: 0.05, value: 1, format: (v) => String(v) }, () => solve());
  const speed = bar.slider("Way in the step", { min: 0.5, max: 5, step: 0.1, value: 3, format: (v) => `${v} m` }, () => solve());
  const view = new View(canvas, { flat: true, target: [-1.25, 0, 0], fit: [1.85, 1] });
  let jumps = [];
  let dirty = true;

  function solve() {
    const flat = ccdJumps(DISTANCE, speed.value, 0.3, 2 * Math.PI * turn.value, WIDTH, HEIGHT);
    jumps = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    chart.update({ series: [{ name: "Distance", color: "s1", points: jumps.map(([, gap], i) => [i, gap]) }] });
    steps.setMax(jumps.length - 1);
    dirty = true;
  }

  function corners(time) {
    const angle = 0.3 + 2 * Math.PI * turn.value * time;
    const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
    const x = speed.value * time - DISTANCE;
    return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => {
      const [u, v] = [(a * WIDTH) / 2, (b * HEIGHT) / 2];
      return [x + cos * u - sin * v, sin * u + cos * v, 0];
    });
  }

  function draw() {
    const now = Math.min(steps.step, jumps.length - 1);
    const [time, gap] = jumps[now];
    view.clear();
    view.polygon([[0, -1.2, 0], [1.2, -1.2, 0], [1.2, 1.2, 0], [0, 1.2, 0]], { fill: fade(colors.muted, 0.3), lift: -5 });
    view.line([0, -1.2, 0], [0, 1.2, 0], colors.ink, 3, { lift: -4 });
    for (let i = 0; i < now; i++) view.polygon(corners(jumps[i][0]), { stroke: fade(colors.s1, 0.15 + (0.45 * (i + 1)) / (now + 1)), width: 1.3, lift: -2 });
    const box = corners(time);
    view.polygon(box, { fill: fade(colors.s1, 0.75), stroke: colors.s1, width: 2 });
    const close = box.reduce((a, b) => (b[0] > a[0] ? b : a));
    view.line(close, [0, close[1], 0], colors.s2, 3, { lift: 3 });
    view.dot(close, 5, colors.s2, { lift: 4 });
    view.flush();
    const last = now === jumps.length - 1;
    const touches = last && gap < 0.002;
    numbers.set({ count: `${now} of ${jumps.length - 1}`, time: digits(time, 3), gap: `${digits(1000 * Math.max(0, gap), 3)} mm` });
    say(touches ? "Less than a millimeter is left. That is the moment of the collision."
      : last ? "The step is over, and the box did not reach the wall."
        : "No corner can cross the orange distance in the next jump, however the box turns.");
    chart.update({ marker: now });
  }

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
