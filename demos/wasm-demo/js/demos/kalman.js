// A cart on a track: guess, measurement and their product, one round after the other.

import { View, colors, draggable, fade } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { fixed } from "../language.js";

const ROUNDS = 9;
const [LEFT, RIGHT] = [-1.5, 12.5];
const PLACES = Float64Array.from({ length: 351 }, (_, i) => LEFT + ((RIGHT - LEFT) * i) / 350);
/** What happens in the three steps of a round. */
const [GUESS, MEASURE, COMBINE] = [0, 1, 2];

export function mount(root, { kalmanCart, kalmanSteady, gaussianHeights }) {
  const canvas = stage(root, "A track in meters with bell curves for the guess, the measurement, and the best mix of both. The measurement can be dragged", "photo-low");
  legend(root, [["s1", "Guess"], ["s2", "Measurement"], ["s3", "Best mix of both"], ["ink", "Where the cart really is"]]);
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => (dirty = true) });
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const say = caption(left);
  const redraw = () => (dirty = true);
  const bar = controls(left);
  const meters = (v) => `${fixed(v)} m`;
  const error = bar.slider("Error of a measurement", { min: 0.2, max: 2.5, step: 0.05, value: 0.8, format: meters }, redraw);
  const drift = bar.slider("Unknown drift per second", { min: 0.05, max: 1.5, step: 0.05, value: 0.5, format: meters }, redraw);
  const first = bar.slider("Error of the first guess", { min: 0.3, max: 3, step: 0.05, value: 1.5, format: meters }, redraw);
  bar.button("Random measurements again", () => {
    given.fill(NaN);
    redraw();
  });
  const numbers = readouts(left, { guess: "Width of the guess", result: "Width of the mix", gain: "The measurement counts" });
  const small = stage(side, "Width of the guess over time. It grows while the cart rolls, and it shrinks with each measurement", "small");

  const view = new View(canvas, { flat: true });
  const chart = new View(small, { flat: true });
  /** Measurements of the reader. The others are random. */
  const given = new Float64Array(ROUNDS).fill(NaN);
  let dirty = true;
  let plot = null;
  let round = 0;
  let now = null;

  const curve = (mean, width) => Array.from(gaussianHeights(mean, width, PLACES), (v, i) => [PLACES[i], v]);
  const top = (mean, width) => gaussianHeights(mean, width, Float64Array.of(mean))[0];

  draggable(view, () => (plot && steps.step % 3 !== GUESS
    ? [plot.handle([now.measured, Math.min(plot.y[1], top(now.measured, error.value))], (x) => {
        given[round] = Math.max(LEFT + 0.5, Math.min(RIGHT - 0.5, x));
        redraw();
      }, 60)]
    : []));
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: -0.1, ArrowRight: 0.1 }[e.key];
    if (!step || steps.step % 3 === GUESS) return;
    e.preventDefault();
    given[round] = Math.max(LEFT + 0.5, Math.min(RIGHT - 0.5, now.measured + step));
    redraw();
  });

  function draw() {
    const flat = kalmanCart(first.value, error.value, drift.value, 1, given);
    const rows = Array.from({ length: ROUNDS }, (_, i) => {
      const [truth, guess, width, measured, gain, mean, after] = flat.subarray(7 * i, 7 * i + 7);
      return { truth, guess, width, measured, gain, mean, after };
    });
    round = Math.floor(steps.step / 3);
    const phase = steps.step % 3;
    now = rows[round];
    const old = rows[round - 1];

    // The vertical scale stays the same while the steps go by.
    const highest = Math.max(...rows.map((r) => top(r.mean, r.after)));
    view.clear();
    plot = new Plot(view, { x: [LEFT, RIGHT], y: [0, 1.12 * highest], box: [12, 20, -12, -44] });
    plot.axes({ ys: [], xs: [0, 2, 4, 6, 8, 10, 12], formatX: (v) => `${v} m` });
    const area = (mean, width, color, strong) => {
      const points = curve(mean, width);
      if (strong) plot.band(points.map(([x, v]) => [x, 0, v]), fade(color, 0.22));
      plot.line(points, strong ? color : fade(color, 0.55), strong ? 3 : 2, strong ? [] : [5, 5]);
    };
    plot.clip(() => {
      if (phase === GUESS && old) area(old.mean, old.after, colors.s3, false);
      area(now.guess, now.width, colors.s1, phase === GUESS);
      if (phase !== GUESS) area(now.measured, error.value, colors.s2, phase === MEASURE);
      if (phase === COMBINE) area(now.mean, now.after, colors.s3, true);
    });
    const name = (mean, width, color, text) => plot.label(plot.px(mean), Math.max(plot.top + 6, plot.py(top(mean, width)) - 9), text, { align: "center", color });
    if (phase === GUESS) name(now.guess, now.width, colors.s1, "Guess");
    if (phase === MEASURE) name(now.measured, error.value, colors.s2, "Measurement");
    if (phase === COMBINE) name(now.mean, now.after, colors.s3, "Best mix");
    if (phase !== GUESS) plot.dot([now.measured, top(now.measured, error.value)], 7, colors.s2);
    drawCart(plot.px(now.truth), plot.bottom);
    drawWidths(rows, phase);

    numbers.set({
      guess: meters(now.width),
      result: phase === COMBINE ? meters(now.after) : "–",
      gain: phase === COMBINE ? `${Math.round(100 * now.gain)}%` : "–",
    });
    say(sentence(phase, old));
  }

  function sentence(phase, old) {
    if (phase === GUESS) {
      return old
        ? `One second goes by. The filter moves its last result (dashed) ahead by 1 m, and makes it wider, from ${meters(old.after)} to ${meters(now.width)}. Nobody knows how far the cart really went.`
        : `The first guess: the cart is at 1 m, give or take ${meters(now.width)}.`;
    }
    if (phase === MEASURE) return `The sensor says ${meters(now.measured)}. It is often wrong by ${meters(error.value)}. Drag the orange dot to try another value.`;
    const nearer = now.gain > 0.5 ? "measurement, because it is sharper than the guess" : "guess, because it is sharper than the measurement";
    return `Multiply both curves. The result lies closer to the ${nearer}. It is narrower than each of them.`;
  }

  function drawCart(x, ground) {
    const c = view.context;
    c.fillStyle = colors.ink;
    c.beginPath();
    c.roundRect(x - 13, ground - 13, 26, 9, 2);
    c.fill();
    for (const wheel of [-8, 8]) {
      c.beginPath();
      c.arc(x + wheel, ground - 3.5, 3.5, 0, 7);
      c.fill();
    }
  }

  /** The width before and after each measurement, up to now, and where it goes. */
  function drawWidths(rows, phase) {
    const [, before, after] = kalmanSteady(drift.value, error.value);
    const most = 1.1 * Math.max(...rows.map((r) => r.width), before);
    chart.clear();
    const p = new Plot(chart, { x: [0, ROUNDS - 0.6], y: [0, most], box: [34, 22, -10, -24] });
    p.axes({ y: "Width in m", xs: rows.map((_, i) => i), formatX: String });
    for (const [value, color] of [[before, colors.s1], [after, colors.s3]]) p.line([[0, value], [ROUNDS - 0.6, value]], color, 1.5, [4, 4]);
    const points = [];
    rows.slice(0, round + 1).forEach((r, i) => {
      points.push([i, r.width, colors.s1]);
      if (i < round || phase === COMBINE) points.push([i, r.after, colors.s3]);
    });
    p.line(points, colors.muted, 1.5);
    for (const [x, y, color] of points) p.dot([x, y], 4, color);
    label(chart.context, p.right, p.bottom + 16, "s", { align: "right", light: true, color: colors.muted });
  }

  steps.setMax(3 * ROUNDS - 1);
  return {
    redraw,
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
