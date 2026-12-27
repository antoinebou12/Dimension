// A box with small grains and one large ball. Shaking brings the large one to the top.

import { View, colors, fade, mix } from "../view.js";
import { Stopwatch, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { drawBalls, outline, ring, runner } from "../grains-3d.js";

const COUNT = 400;
const SPEED = 0.6;
/** Pictures until the grains have settled and the shaking starts. */
const SETTLE = 70;

export function mount(root, { DemShaker }) {
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A round box with small grains and one large ball at the bottom. The box shakes up and down. Drag to look from another side.", "tall");
  legend(left, [["s2", "Large ball"], ["shape", "Small grains, in layers at the start"]]);

  const bar = controls(right);
  const strength = bar.slider("Strength", { min: 0, max: 4, step: 0.25, value: 3, format: (v) => `${v} times gravity` }, () => shake());
  const rate = bar.slider("Shakes per second", { min: 5, max: 20, step: 1, value: 8 }, () => shake());
  const size = bar.slider("Large ball", { min: 1, max: 4, step: 0.5, value: 3, format: (v) => (v === 1 ? "as large as the others" : `${v} times larger`) }, () => reset());
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.5 }, () => reset());
  const inside = bar.toggle("Look inside", true, () => (view.dirty = true));
  const buttons = controls(right);
  buttons.button("Start again", () => reset());
  const numbers = readouts(right, { state: "Large ball", risen: "Small grains below it", time: "Computing time for a picture" });
  right.append(h("h3", {}, "Small grains below the large ball"));
  const curve = stage(right, "Part of the small grains that is below the large ball, over time", "low");

  const view = new View(canvas, { target: [0, 0.1, 0], fit: [0.13, 0.145], yaw: 0.4, pitch: 0.2 });
  const small = new View(curve, { flat: true });
  const watch = new Stopwatch();
  const run = runner((time) => shaker.advance(time), watch, SPEED);
  let shaker = null;
  let seed = 1;
  let pictures = 0;
  let clock = 0;
  let history = [];

  function shake() {
    if (pictures > SETTLE) shaker.shake(strength.value, rate.value);
    view.dirty = true;
  }

  function reset() {
    shaker?.free();
    shaker = new DemShaker(COUNT, size.value, friction.value, seed++);
    pictures = clock = 0;
    history = [];
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const { shift } = shaker;
    const walls = shaker.walls();
    const [radius, top] = [walls[2], 0.26];
    const glass = fade(colors.ink, 0.55);
    ring(view, 1.25 * radius, -0.018, colors.line, { fill: mix(colors.stage, colors.muted, 0.1) });
    ring(view, radius, shift, colors.muted, { fill: mix(colors.stage, colors.muted, 0.22) });
    const layers = [colors.shape, mix(colors.shape, colors.ink, 0.22)];
    const cut = inside.checked;
    drawBalls(view, shaker.balls(), (i, depth) => {
      if (i === 0) return colors.s2;
      if (cut && depth > 0.004) return null;
      return layers[Math.floor((6 * i) / COUNT) % 2];
    }, { raise: shift });
    outline(view, [[radius, shift], [radius, top + shift]], glass);
    ring(view, radius, shift, glass, { part: "front", width: 2 });
  }

  function drawCurve() {
    small.clear();
    const wide = Math.max(10, clock);
    const plot = new Plot(small, { x: [0, wide], y: [0, 1], box: [48, 14, -12, -40] });
    plot.axes({ x: "Seconds in the box", ys: [0, 0.5, 1], formatY: (v) => `${100 * v} %` });
    if (history.length > 1) plot.line(history, colors.s2, 2.5);
  }

  reset();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      const count = run(dt);
      if (count) {
        pictures += count;
        if (pictures > SETTLE) {
          if (pictures - count <= SETTLE) shake();
          clock += (count * SPEED) / 60;
          history.push([clock, shaker.risen]);
          if (history.length > 4000) history = history.filter((_, i) => i % 2 === 0);
        }
        const { risen } = shaker;
        numbers.set({
          state: risen > 0.8 ? "At the top" : risen > 0.35 ? "On its way" : "At the bottom",
          risen: `${Math.round(100 * risen)} %`,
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
