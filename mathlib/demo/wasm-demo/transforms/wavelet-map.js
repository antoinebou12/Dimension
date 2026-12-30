// A slow wave with a click: the wavelets show when it happened, the FFT does not.

import { View, colors, draggable, fade, sequential } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, controls, legend, stage } from "../../demos/js/ui.js";
import { bars, heading, largest, num } from "./signals.js";

const N = 64;
const LEVELS = 5;
const HALF = N / 2;

export function mount(root, { dwtDb4MultilevelForward, dwtDb4MultilevelInverse, dwtHaarMultilevelForward, dwtHaarMultilevelInverse, fftForwardReal }) {
  const TRANSFORMS = {
    haar: [dwtHaarMultilevelForward, dwtHaarMultilevelInverse],
    db4: [dwtDb4MultilevelForward, dwtDb4MultilevelInverse],
  };
  const canvas = stage(root, "A signal with a click that can be dragged. Below, a map with one row for each level of the wavelet transform and time from left to right. At the bottom, the spectrum of the same signal.", "high");
  canvas.id = "canvas-wavelet";
  legend(root, [["s1", "The signal"], ["s2", "The click, and the pattern of the tile that you point at"], ["seq-1", "A large difference"], ["seq-0", "A small one"]]);
  const say = caption(root);
  const row = controls(root);
  const event = row.select("What happens", [["click", "A click"], ["step", "A step"], ["burst", "A short tone"]], "click", () => compute());
  const place = row.slider("When", { min: 4, max: 59, value: 21 }, () => compute());
  const hum = row.slider("Slow wave", { min: 0, max: 1, step: 0.05, value: 0.3, format: (v) => v.toFixed(2) }, () => compute());
  const kind = row.select("Wavelet", [["haar", "Haar"], ["db4", "Daubechies, 4 factors"]], "haar", () => compute());

  const view = new View(canvas, { flat: true });
  let signal;
  let coefficients;
  let tones;
  let plot = null;
  let tiles = [];
  let hover = null;
  let dirty = true;

  const happens = {
    click: (i) => (i === place.value ? 1.9 : 0),
    step: (i) => (i >= place.value ? 0.9 : 0),
    burst: (i) => (Math.abs(i - place.value) <= 4 ? 1.1 * (-1) ** i * (1 - Math.abs(i - place.value) / 5) : 0),
  };

  function compute() {
    signal = Float64Array.from({ length: N }, (_, i) => hum.value * Math.sin((4 * Math.PI * i) / N) + happens[event.value](i));
    coefficients = TRANSFORMS[kind.value][0](signal, LEVELS);
    const flat = fftForwardReal(signal);
    tones = Array.from({ length: HALF + 1 }, (_, k) => Math.hypot(flat[2 * k], flat[2 * k + 1]));
    dirty = true;
  }

  /** The curve that one coefficient stands for: the transform back with all others at zero. */
  function pattern(at) {
    return TRANSFORMS[kind.value][1](coefficients.map((v, i) => (i === at ? v : 0)), LEVELS);
  }

  function draw() {
    view.clear();
    const { width, height } = view;
    const wide = width > 560;
    const left = wide ? 92 : 14;
    const [a, b] = [0.3 * height, 0.68 * height];

    const p = (plot = new Plot(view, { x: [-0.5, N - 0.5], y: [-1.3, 2.4], box: [left, 26, -14, a] }));
    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    p.line(Array.from(signal, (v, i) => [i, v]), colors.s1, 2.5);
    if (hover) p.line(Array.from(pattern(hover.at), (v, i) => [i, v]), colors.s2, 2.5);
    p.dot([place.value, signal[place.value]], 8, colors.s2);
    heading(p, left, 17, "The signal over time. Drag the orange dot");

    // One row for each level, the finest at the bottom, on the same time axis.
    const top = a + 34;
    const tall = (b - top) / LEVELS;
    const most = largest(coefficients.subarray(N >> LEVELS)) || 1;
    tiles = [];
    for (let level = LEVELS; level >= 1; level--) {
      const count = N >> level;
      const y = top + (LEVELS - level) * tall;
      for (let i = 0; i < count; i++) {
        const [x0, x1] = [p.px(i * 2 ** level - 0.5), p.px((i + 1) * 2 ** level - 0.5)];
        const at = count + i;
        const size = Math.abs(coefficients[at]) / most;
        view.context.fillStyle = size < 0.01 ? fade(colors.muted, 0.12) : sequential(size ** 0.85);
        view.context.fillRect(x0 + 1, y + 1, x1 - x0 - 2, tall - 2);
        tiles.push({ at, level, first: i * 2 ** level, box: [x0, y, x1, y + tall] });
      }
      if (wide) p.label(left - 8, y + tall / 2 + 4, `${2 ** level} samples`, { align: "right", light: true, color: colors.muted });
    }
    hover = hover && tiles.find((t) => t.at === hover.at);
    if (hover) {
      const [x0, y0, x1, y1] = hover.box;
      view.context.strokeStyle = colors.s2;
      view.context.lineWidth = 3;
      view.context.strokeRect(x0 + 1.5, y0 + 1.5, x1 - x0 - 3, y1 - y0 - 3);
    }
    heading(p, left, top - 9, wide ? "Wavelets: how wide it is, and when it happens" : "Wavelets: wide at the top, fine below");

    const q = new Plot(view, { x: [-0.7, HALF + 0.7], y: [0, 1.05 * Math.max(...tones)], box: [left, b + 38, -14, -40] });
    q.axes({ x: "Turns during the signal (frequency)", xs: [0, 8, 16, 24, 32], ys: [], formatX: String });
    bars(q, tones, () => colors.muted, wide ? 4 : 1.5);
    heading(q, left, b + 28, "FFT: which frequencies, but not when");
    say(sentence());
  }

  function sentence() {
    if (hover) {
      const half = 2 ** (hover.level - 1);
      const range = (from) => (half === 1 ? `sample ${from}` : `samples ${from} to ${from + half - 1}`);
      const what = kind.value === "haar" ? `compares ${range(hover.first)} with ${range(hover.first + half)}` : `belongs to the time around sample ${hover.first + half}`;
      return `This tile ${what}. Its number is ${num(coefficients[hover.at], 2)}, and the orange curve is the pattern that it adds to the signal.`;
    }
    if (event.value === "step") return "Move the step. Only tiles at its place are strong. Everywhere else, the neighbors are almost equal.";
    if (event.value === "burst") return "The short tone goes up and down at each sample, so it lives in the finest row. The rows above hardly notice it.";
    return "Move the click. A column of large differences moves with it and points at its time. The slow wave stays in the wide tiles at the top. The gray bars at the bottom hardly change: a click has all frequencies in equal parts, wherever it is.";
  }

  draggable(view, () => (plot ? [plot.handle([place.value, signal[place.value]], (x) => {
    place.value = Math.max(4, Math.min(59, Math.round(x)));
    compute();
  }, 28)] : []));
  const point = (e) => {
    if (view.busy) return;
    const box = canvas.getBoundingClientRect();
    const [x, y] = [e.clientX - box.left, e.clientY - box.top];
    const next = tiles.find((t) => x >= t.box[0] && x < t.box[2] && y >= t.box[1] && y < t.box[3]) ?? null;
    if (next?.at !== hover?.at) dirty = true;
    hover = next;
  };
  canvas.addEventListener("pointermove", point);
  canvas.addEventListener("pointerdown", point);
  canvas.addEventListener("pointerleave", () => {
    if (hover) dirty = true;
    hover = null;
  });
  compute();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
