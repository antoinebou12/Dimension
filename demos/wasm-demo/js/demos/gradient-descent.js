// Steps down a parabola: too small, good, and too large.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";

const START = -3;
const STEPS = 30;
/** Curvature of the parabola. The limit for the step size is 2 divided by it. */
const BEND = 1;
const LIMIT = 2 / BEND;
const MOST = 2.4;

export function mount(root, { descentOnParabola }) {
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "A parabola and the steps that lead down on it, or up if they are too large"), { flat: true });
  const chart = new View(stage(right, "The part of the distance that is left after one step, for each step size. It is zero in the middle and one at the limit."), { flat: true });
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.35, onChange: () => (dirty = true) });
  const row = controls(root);
  const rate = row.slider("Step size", { min: 0, max: MOST, step: 0.02, value: 1.86, format: (v) => v.toFixed(2) }, () => change());
  for (const [name, value] of [["Too small", 0.06], ["Good", 0.8], ["Zigzag", 1.86], ["Too large", 2.08]])
    row.button(name, () => {
      rate.value = value;
      change();
      steps.play();
    });
  const out = readouts(root, { left: "Left of the distance after each step", now: "Distance to the lowest point" });

  let places = [];
  let dirty = true;
  // What is left of the distance after one step, for all step sizes.
  const parts = Array.from({ length: 121 }, (_, i) => {
    const size = (i / 120) * MOST;
    return [size, Math.abs(descentOnParabola(BEND, size, START, 1)[1] / START)];
  });

  function change() {
    places = [...descentOnParabola(BEND, rate.value, START, STEPS)];
    steps.setMax(places.length - 1, 0);
    dirty = true;
  }

  function sentence(part) {
    if (rate.value === 0) return "A step of size zero goes nowhere.";
    if (part > 1.0001) return "Too large: each step lands higher on the other side, and the steps get longer and longer.";
    if (part > 0.9999) return "Exactly at the limit: it jumps from one side to the other and never gets lower.";
    if (part < 0.0001) return "Perfect for this parabola: one step ends at the lowest point. In a real landscape, the bend is not the same everywhere.";
    if (rate.value > LIMIT / 2) return "Each step jumps to the other side, a bit lower than before. It arrives in a zigzag.";
    return part > 0.8 ? "Safe, but slow: each step covers only a small part of the way." : "Each step covers a good part of the way.";
  }

  const chartPlot = () => new Plot(chart, { x: [0, MOST], y: [0, 1.5], box: [44, 26, -14, -40] });

  function draw() {
    view.clear();
    const now = steps.step;
    const p = new Plot(view, { x: [-6, 6], y: [-1, 18], box: [38, 14, -14, -26] });
    p.axes();
    const height = (x) => 0.5 * BEND * x * x;
    p.clip(() => {
      p.line(Array.from({ length: 121 }, (_, i) => -6 + i / 10).map((x) => [x, height(x)]), colors.s1, 3);
      const way = places.slice(0, now + 1).map((x) => [x, height(x)]);
      p.line(way, fade(colors.s2, 0.7), 2);
      way.slice(0, -1).forEach((at) => p.dot(at, 4, colors.s2));
      p.dot(way.at(-1), 8, colors.s2);
    });
    const x = places[now];
    if (Math.abs(x) > 6) p.label((p.left + p.right) / 2, p.top + 16, `Now at ${digits(x).replace("-", "−")}, outside of the picture`, { align: "center", color: colors.s2 });

    chart.clear();
    const q = chartPlot();
    q.bar(LIMIT, MOST, 0, 1.5, fade(colors.bad, 0.1));
    q.axes({ x: "Step size", y: "Part that is left after a step", ys: [0, 0.5, 1, 1.5], xs: [0, 0.5, 1, 1.5, 2] });
    q.line([[0, 1], [MOST, 1]], colors.muted, 1.5, [6, 5]);
    q.line(parts, colors.s1, 3);
    q.label(q.px(LIMIT) - 6, q.top + 14, "Limit", { align: "right", color: colors.bad });
    q.line([[LIMIT, 0], [LIMIT, 1.5]], colors.bad, 1.5, [3, 4]);
    const part = Math.abs(descentOnParabola(BEND, rate.value, START, 1)[1] / START);
    q.dot([rate.value, part], 8, colors.s2);
    out.set({ left: `${digits(100 * part, 3)}%`, now: digits(Math.abs(x), 3) });
    say(sentence(part));
  }

  draggable(chart, () => [chartPlot().handle([rate.value, Math.abs(descentOnParabola(BEND, rate.value, START, 1)[1] / START)], (x) => {
    rate.value = Math.max(0, Math.min(MOST, x));
    change();
  })]);
  change();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
