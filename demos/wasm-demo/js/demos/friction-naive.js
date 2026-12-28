// The same block with two versions of the friction step: one that stops, and one that cannot.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";

const FRICTION = 0.5;
const SPEED = 1;
/** Seconds in the chart. */
const SECONDS = 0.6;

const signed = (v, n) => (Math.abs(v) < 0.5 * 10 ** -n ? 0 : v).toFixed(n).replace("-", "−");

export function mount(root, { frictionTrack, frictionStoppingDistance }) {
  const speeds = stage(root, "Speed of the block after each step, for both versions", "low");
  const places = stage(root, "Place of the block after each step, for both versions", "low");
  places.style.marginTop = "0.75rem";
  legend(root, [["s1", "Closest point: subtract what friction can stop"], ["s2", "Naive: always the full friction"]]);
  const say = caption(root);
  const bar = controls(root);
  const step = bar.slider("Time step", { min: 2, max: 50, step: 1, value: 25, format: (v) => `${v} ms` }, () => change());
  const slope = bar.slider("Angle of the ground", { min: 0, max: 25, step: 1, value: 0, format: (v) => `${v}°` }, () => change());
  const numbers = readouts(root, { good: "Closest point: speed at the end", bad: "Naive: speed at the end", way: "Closest point: way", exact: "Formula v² / 2μg on flat ground", moved: "Naive: way" });
  const [top, below] = [speeds, places].map((canvas) => new View(canvas, { flat: true }));
  let tracks = [];
  let dirty = true;

  function change() {
    const h = step.value / 1000;
    const count = Math.ceil(SECONDS / h);
    tracks = [false, true].map((naive) => {
      const all = groups(frictionTrack([FRICTION, FRICTION, FRICTION], SPEED, 0, (slope.value * Math.PI) / 180, h, count, naive), 4);
      // The better version ends when the block rests, and from then on nothing changes.
      while (all.length <= count) all.push(all.at(-1));
      return all.map(([x, , v], i) => [i * h, x, v]);
    });
    const [good, bad] = tracks.map((t) => t.at(-1));
    numbers.set({
      good: `${signed(good[2], 3)} m/s`,
      bad: `${signed(bad[2], 3)} m/s`,
      way: `${good[1].toFixed(3)} m`,
      exact: slope.value ? "only for 0°" : `${frictionStoppingDistance(SPEED, FRICTION).toFixed(3)} m`,
      moved: `${bad[1].toFixed(3)} m`,
    });
    say(slope.value
      ? "Friction could hold the block on this slope. But the naive block gets no friction in the moment when it stands still, so it moves down bit by bit."
      : "The naive block reaches zero, jumps past it, and is pushed back in the next step. A smaller step makes the jumps smaller, but it never stops.");
    dirty = true;
  }

  function draw() {
    for (const [view, which, y, name] of [[top, 2, [-0.3, 1.1], "Speed in m/s"], [below, 1, [0, Math.max(0.15, 1.15 * Math.max(...tracks.flat().map((s) => s[1])))], "Place in m"]]) {
      view.clear();
      const plot = new Plot(view, { x: [0, SECONDS], y, box: [48, 26, -16, -38] });
      plot.axes({ x: "Seconds", y: name });
      plot.clip(() => {
        if (which === 2) plot.line([[0, 0], [SECONDS, 0]], colors.muted, 1.2);
        for (const [i, color] of [[1, colors.s2], [0, colors.s1]]) {
          const points = tracks[i].map((s) => [s[0], s[which]]);
          plot.line(points, color, 2);
          if (step.value >= 8) for (const p of points) plot.dot(p, 3, color, { ring: false });
        }
      });
    }
  }

  change();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || top.dirty || below.dirty) draw();
      dirty = top.dirty = below.dirty = false;
    },
  };
}
