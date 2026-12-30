// A signal as a sum of turning arrows, put end to end.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { controls, legend, readouts, stage } from "../../demos/js/ui.js";
import { arrow, bars, circle, drawInto, heading, largest, names, num, rootMeanSquare, samples, still } from "./signals.js";

const N = 64;
const HALF = N / 2;
/** Points of the drawn sum. More than the samples, so that it is smooth. */
const FINE = 4 * N;
/** Seconds for the whole signal. */
const DURATION = 9;

export function mount(root, { fourierArrows, arrowChain, arrowSum }) {
  const canvas = stage(root, "On the left, turning arrows put end to end. On the right, the height of the last tip draws a curve over the signal. Below, the length of the arrow for each frequency.", "tall");
  canvas.id = "canvas-fft";
  legend(root, [["s1", "The signal. Draw your own into it"], ["s2", "Arrows, each turns with its own speed"], ["s3", "Height of the last tip"]]);
  const row = controls(root);
  const which = row.select("Signal", [...names("waves", "square", "steps", "rising", "noisy", "click"), ["own", "Your own"]], "square", (id) => {
    if (id !== "own") load(samples(id, N));
  });
  const count = row.slider("Arrows", { min: 1, max: HALF + 1, value: 4 }, () => change());
  const button = row.button(still() ? "Play" : "Pause", () => {
    playing = !playing;
    button.textContent = playing ? "Pause" : "Play";
  });
  const out = readouts(root, { used: "Arrows in use", energy: "Energy of the signal in them", error: "Typical error" });

  const view = new View(canvas, { flat: true });
  let playing = !still();
  let time = 0.28;
  let dirty = true;
  let signal;
  let arrows;
  let used;
  let sum;
  let reach;
  let plot = null;

  function load(next) {
    signal = next;
    arrows = fourierArrows(signal);
    change();
  }

  function change() {
    used = arrows.slice(0, 3 * count.value);
    sum = arrowSum(used, FINE);
    // The highest place that any arrow gets to, so that the picture keeps its scale.
    reach = 1.03 * Math.max(0.2, largest(signal), ...Array.from({ length: 48 }, (_, i) => largest(arrowChain(used, i / 48))));
    const atSamples = arrowSum(used, N);
    const [whole, error] = [rootMeanSquare(signal), rootMeanSquare(signal, atSamples)];
    out.set({
      used: `${count.value} of ${HALF + 1}`,
      energy: whole ? `${num(100 * (1 - (error / whole) ** 2), 3)}%` : "–",
      error: num(error, 2),
    });
    dirty = true;
  }

  function draw() {
    view.clear();
    const { context: c, width, height } = view;
    const low = height * 0.3;
    const top = 26;
    const bottom = height - low - 24;
    const size = bottom - top;
    const side = Math.min(size, 0.4 * width);
    const p = (plot = new Plot(view, { x: [0, N], y: [-reach, reach], box: [side + 26, top, -14, bottom] }));

    // The chain has the scale of the plot, so its last tip is as high as the curve.
    const scale = Math.min(size, side) / (2 * reach);
    const center = [side / 2 + 6, (top + bottom) / 2];
    p.y = [-size / 2 / scale, size / 2 / scale];
    const chain = arrowChain(used, time);
    const at = (k) => (k < 0 ? center : [center[0] - scale * chain[2 * k + 1], center[1] - scale * chain[2 * k]]);
    c.save();
    c.beginPath();
    c.rect(0, 0, side + 14, bottom + 12);
    c.clip();
    for (let k = 0; k < used.length / 3; k++)
      if (used[3 * k]) circle(c, ...at(k - 1), scale * used[3 * k + 1], { stroke: fade(colors.muted, 0.35) });
    for (let k = 0; k < used.length / 3; k++) arrow(c, at(k - 1), at(k), colors.s2, k < 6 ? 2.5 : 1.5);
    c.restore();

    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    p.line(Array.from(signal, (v, i) => [i, v]), fade(colors.s1, 0.55), 5);
    const points = Array.from(sum, (v, i) => [(i * N) / FINE, v]);
    p.line(points, fade(colors.s3, 0.3), 2);
    p.line(points.slice(0, Math.floor(time * FINE) + 1), colors.s3, 3);
    const tip = at(used.length / 3 - 1);
    const now = [p.px(time * N), tip[1]];
    p.stroke([tip, now], colors.s3, 1.5, [5, 5]);
    circle(c, ...tip, 5, { fill: colors.s3 });
    circle(c, ...now, 6, { fill: colors.s3, stroke: colors.stage, width: 2 });
    heading(p, p.left, 17, "Signal over time");
    if (width > 560) heading(p, 12, 17, "Arrows");

    const lengths = new Array(HALF + 1).fill(0);
    const mine = new Set();
    for (let k = 0; k < arrows.length / 3; k++) {
      lengths[arrows[3 * k]] = arrows[3 * k + 1];
      if (k < count.value) mine.add(arrows[3 * k]);
    }
    const q = new Plot(view, { x: [-0.7, HALF + 0.7], y: [0, 1.05 * largest(lengths) || 1], box: [16, height - low + 18, -14, -40] });
    q.axes({ x: "Turns during the signal (frequency)", xs: [0, 4, 8, 12, 16, 20, 24, 28, 32], ys: [], formatX: String });
    bars(q, lengths, (k) => (mine.has(k) ? colors.s2 : fade(colors.muted, 0.45)), width > 560 ? 4 : 1.5);
    heading(q, q.left, q.top - 7, "Length of each arrow");
  }

  drawInto(view, () => plot, N, (i, v) => {
    if (which.value !== "own") which.value = "own";
    signal = signal.slice();
    signal[i] = v;
    load(signal);
  });
  load(samples("square", N));
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (playing) time = (time + dt / DURATION) % 1;
      if (!playing && !dirty && !view.dirty) return;
      draw();
      dirty = view.dirty = false;
    },
  };
}
