// An hourglass. Grains run through it evenly, however many are left. Water would get slower.

import { View, colors, fade, mix, sequential } from "../view.js";
import { Stopwatch, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { drawBalls, outline, ring, runner } from "../grains-3d.js";

const COUNT = 600;
/** Width of a grain in meters. */
const GRAIN = 0.02;
const SPEED = 0.5;
/** A grain has the darkest color when it carries this many times its weight. */
const HEAVY = 30;
/** Seconds for turning it over in the picture. */
const TURN = 0.7;
/** Seconds without a grain until it counts as jammed. */
const JAMMED = 0.8;

export function mount(root, { DemHourglass }) {
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "An hourglass with large grains. Drag to look from another side.", "tall");
  legend(left, [["seq-0", "Carries little"], ["seq-1", "Carries a lot"]]);

  const bar = controls(right);
  const opening = bar.slider("Neck", { min: 1.5, max: 5, step: 0.25, value: 4, format: (v) => `${v} grains wide` }, () => reset());
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.5 }, () => reset());
  const inside = bar.toggle("Look inside", false, () => (view.dirty = true));
  const buttons = controls(right);
  buttons.button("Turn it over", () => turnOver());
  buttons.button("Start again", () => reset());
  const numbers = readouts(right, { state: "Neck", passed: "Grains below", flow: "Grains per second", law: "Beverloo's law says", time: "Computing time for a picture" });
  right.append(h("h3", {}, "How many are below"));
  const curve = stage(right, "Number of grains below the neck over time. It grows evenly, and for water it would get slower.", "low");
  legend(right, [["s1", "Grains"], ["s2", "Water that starts as fast"]]);

  const view = new View(canvas, { fit: [0.18, 0.4], yaw: 0, pitch: 0.12 });
  const small = new View(curve, { flat: true });
  const watch = new Stopwatch();
  const run = runner((time) => glass.advance(time), watch, SPEED);
  let glass = null;
  let seed = 1;
  /** Time and number of grains below. */
  let history = [];
  /** Part of the turn that is still to go in the picture. */
  let turning = 0;

  function reset() {
    glass?.free();
    glass = new DemHourglass(COUNT, opening.value * GRAIN, friction.value, seed++);
    history = [[0, 0]];
    turning = 0;
    view.dirty = true;
  }

  function turnOver() {
    glass.turnOver();
    // The few that got stuck above the neck are below it now.
    history = [[0, glass.passed]];
    turning = 1;
  }

  /** Grains per second between the first and the last fifth, where the flow is even. */
  function flow() {
    const [low, high] = [0.1 * COUNT, 0.8 * COUNT];
    const middle = history.filter(([, n]) => n >= low && n <= high);
    if (middle.length < 5) return 0;
    const [a, b] = [middle[0], middle.at(-1)];
    return (b[1] - a[1]) / (b[0] - a[0]);
  }

  function draw() {
    const { context: c } = view;
    view.clear();
    c.save();
    if (turning > 0) {
      const smooth = turning * turning * (3 - 2 * turning);
      c.translate(view.width / 2, view.height / 2);
      c.rotate(Math.PI * smooth);
      c.translate(-view.width / 2, -view.height / 2);
    }
    const walls = glass.walls();
    // From the lid to the floor, one point for each bend.
    const line = [[walls[0], walls[1]]];
    for (let i = 0; i < walls.length; i += 4) line.push([walls[i + 2], walls[i + 3]]);
    const edge = fade(colors.ink, 0.6);
    const [, lid, shoulder, , , hip, floor] = line;
    const wood = mix(colors.stage, colors.muted, 0.3);
    ring(view, 1.12 * floor[0], floor[1], colors.muted, { fill: wood });
    for (const [r, y] of [shoulder, hip]) ring(view, r, y, fade(colors.ink, 0.25), { part: "back" });
    const loads = glass.loads();
    const cut = inside.checked;
    drawBalls(view, glass.balls(), (i, depth) => {
      if (cut && depth > 0.012) return null;
      return sequential(0.12 + 0.88 * (Math.round(12 * Math.min(1, loads[i] / HEAVY)) / 12));
    });
    for (const [r, y] of [shoulder, hip]) ring(view, r, y, fade(colors.ink, 0.25), { part: "front" });
    outline(view, line.slice(1, -1), edge, 2.5);
    ring(view, 1.12 * lid[0], lid[1], colors.muted, { fill: fade(wood, 0.75) });
    c.restore();
  }

  function drawCurve() {
    small.clear();
    const now = glass.clock;
    const rate = flow();
    const wide = Math.max(4, Math.ceil(now));
    const plot = new Plot(small, { x: [0, wide], y: [0, COUNT], box: [44, 14, -12, -40] });
    plot.axes({ x: "Seconds for the grains", ys: [0, COUNT / 2, COUNT] });
    if (rate > 0) {
      // Water flows as fast as the square root of its height, so its curve is a parabola.
      const end = (2 * COUNT) / rate;
      const points = Array.from({ length: 61 }, (_, i) => {
        const t = (wide * i) / 60;
        return [t, COUNT * (1 - (1 - Math.min(1, t / end)) ** 2)];
      });
      plot.line(points, colors.s2, 2, [6, 6]);
    }
    if (history.length > 1) plot.line(history, colors.s1, 3);
    plot.dot(history.at(-1), 5, colors.s1);
  }

  reset();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      let count = 0;
      if (turning > 0) {
        turning = Math.max(0, turning - dt / TURN);
        view.dirty = true;
      } else {
        count = run(dt);
      }
      if (count) {
        const [time, passed] = [glass.clock, glass.passed];
        if (passed < COUNT || history.at(-1)[1] < COUNT) history.push([time, passed]);
        if (history.length > 3000) history.splice(1, 1000);
        const last = history.findLast(([, n]) => n < passed)?.[0] ?? 0;
        const jammed = passed < 0.97 * COUNT && time - last > JAMMED;
        const rate = flow();
        numbers.set({
          state: passed >= 0.97 * COUNT ? "Everything is through" : jammed ? "Jammed" : "Open",
          passed: `${passed} of ${COUNT}`,
          flow: jammed ? "0" : rate ? Math.round(rate) : "–",
          law: Math.round(glass.beverloo),
          time: `${digits(watch.value, 2)} ms`,
        });
      }
      if (count || view.dirty || small.dirty) {
        draw();
        drawCurve();
      }
      view.dirty = small.dirty = false;
    },
  };
}
