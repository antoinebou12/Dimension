// How to find one arrow: wind the signal around a circle and look at its balance point.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, controls, legend, player, stage } from "../../demos/js/ui.js";
import { arrow, bars, circle, heading, largest, names, num, samples, still } from "./signals.js";

const N = 64;
const HALF = N / 2;
/** Seconds until the dot has gone through the signal. */
const DURATION = 7;

export function mount(root, { winding }) {
  const canvas = stage(root, "The signal over time, the same signal wound around a circle with its balance point, and the distance of the balance point from the middle for each number of turns", "tall");
  legend(root, [["s1", "The signal, straight and wound up"], ["s2", "Balance point of all samples"], ["ink", "The same sample in both pictures"]]);
  const steps = player(root, { label: "Turns", interval: 1.2, onChange: () => (dirty = true) });
  const say = caption(root);
  const row = controls(root);
  const which = row.select("Signal", names("waves", "square", "rising", "click"), "waves", () => load());

  const view = new View(canvas, { flat: true });
  let signal;
  let balance;
  let turns = 0;
  let time = 0;
  let dirty = true;

  /** Average of the wound samples, which is one value of the spectrum divided by N. */
  const middle = (points) => {
    let [x, y] = [0, 0];
    for (let i = 0; i < points.length; i += 2) {
      x += points[i];
      y += points[i + 1];
    }
    return [(2 * x) / points.length, (2 * y) / points.length];
  };

  function load() {
    signal = samples(which.value, N);
    balance = Array.from({ length: HALF + 1 }, (_, k) => Math.hypot(...middle(winding(signal, k))));
    turns = 0;
    steps.setMax(HALF);
    dirty = true;
  }

  function sentence(k) {
    const strong = balance[k] > 0.35 * Math.max(...balance);
    if (k === 0) return "Without any turn, all samples lie on one line. The balance point is the average height of the signal.";
    const start = `The signal goes around ${k === 1 ? "once" : `${k} times`}. `;
    if (strong) return `${start}Its high places all land on the same side and pull the balance point away from the middle. So this frequency is in the signal: its arrow is ${num(k === HALF ? balance[k] : 2 * balance[k])} long.`;
    if (balance[k] < 0.01) return `${start}High and low places spread evenly over all sides. The balance point stays in the middle, so this frequency is not in the signal.`;
    return `${start}The balance point moves only a little. There is a bit of this frequency in the signal.`;
  }

  function draw() {
    view.clear();
    const { context: c, width, height } = view;
    const wide = width > 560;
    const most = 1.12 * largest(signal);
    const side = wide ? Math.min(height - 40, 0.42 * width) : 0.5 * height;
    const [cx, cy] = wide ? [side / 2 + 12, height / 2 + 12] : [width / 2, side / 2 + 14];
    const scale = (side / 2 - 8) / most;
    const [left, top] = wide ? [side + 50, 0] : [14, side + 18];
    const strip = wide ? 0.46 * height : 0.2 * height;
    const now = Math.floor(time * N) % N;

    // The signal, with one shade for each turn.
    const p = new Plot(view, { x: [0, N], y: [-most, most], box: [left, top + 26, -14, top + 26 + strip - (wide ? 40 : 10)] });
    const every = turns > 0.01 ? N / turns : Infinity;
    for (let i = 0; i * every < N && every < Infinity; i += 2) {
      c.fillStyle = fade(colors.muted, 0.13);
      c.fillRect(p.px(i * every), p.top, p.px(Math.min(N, (i + 1) * every)) - p.px(i * every), p.bottom - p.top);
    }
    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    p.line(Array.from(signal, (v, i) => [i, v]), colors.s1, 2);
    signal.forEach((v, i) => p.dot([i, v], 2.2, colors.s1, { ring: false }));
    heading(p, p.left, p.top - 8, wide ? "The signal. Each stripe is one turn of the circle" : "The signal, one stripe for each turn");

    // The same samples around the circle.
    const points = winding(signal, turns);
    const at = (i) => [cx + scale * points[2 * i], cy - scale * points[2 * i + 1]];
    circle(c, cx, cy, scale * largest(signal), { stroke: colors.line });
    p.stroke([[cx - side / 2 + 8, cy], [cx + side / 2 - 8, cy]], colors.line, 1);
    p.stroke([[cx, cy - side / 2 + 8], [cx, cy + side / 2 - 8]], colors.line, 1);
    p.stroke(Array.from(signal, (_, i) => at(i)), fade(colors.s1, 0.55), 1.5);
    signal.forEach((_, i) => circle(c, ...at(i), 2.6, { fill: colors.s1 }));
    if (wide) heading(p, 12, 18, "Wound around the circle");

    arrow(c, [cx, cy], at(now), colors.ink, 1.5);
    circle(c, ...at(now), 4.5, { fill: colors.ink });
    p.dot([now, signal[now]], 4.5, colors.ink);
    const [mx, my] = middle(points);
    arrow(c, [cx, cy], [cx + scale * mx, cy - scale * my], colors.s2, 4);
    circle(c, cx + scale * mx, cy - scale * my, 7, { fill: colors.s2, stroke: colors.stage, width: 2 });

    // How far away the balance point was for each number of turns up to now.
    const k = steps.step;
    const q = new Plot(view, { x: [-0.7, HALF + 0.7], y: [0, 1.08 * Math.max(...balance)], box: [left, wide ? height * 0.46 + 38 : p.bottom + 26, -14, -40] });
    q.axes({ x: "Turns", xs: [0, 4, 8, 12, 16, 20, 24, 28, 32], ys: [], formatX: String });
    bars(q, balance.map((v, i) => (i <= k ? v : 0)), (i) => (i === k ? colors.s2 : i < k ? fade(colors.s2, 0.45) : "transparent"), wide ? 3 : 1);
    heading(q, q.left, q.top - 8, "Distance of the balance point from the middle");
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const moving = !still();
      if (moving) time = (time + dt / DURATION) % 1;
      const goal = steps.step;
      if (turns !== goal) {
        turns = Math.abs(goal - turns) < 0.004 || !moving ? goal : turns + (goal - turns) * Math.min(1, 7 * dt);
        dirty = true;
      }
      if (dirty) say(sentence(goal));
      if (!moving && !dirty && !view.dirty) return;
      draw();
      dirty = view.dirty = false;
    },
  };
}
