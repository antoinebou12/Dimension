// Smoothing with a sliding average, over time and as a product of two spectra.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { controls, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { bars, bell, heading, largest, num, still } from "./signals.js";

const N = 64;
const HALF = N / 2;
/** Shares of the sample itself in the middle, and of its neighbors. */
const WEIGHTS = Float64Array.of(0.1, 0.2, 0.4, 0.2, 0.1);
const REACH = 2;

export function mount(root, { conv1dSame, fftForwardReal }) {
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const wave = new View(stage(left, "A noisy signal and its sliding average", "photo-low"), { flat: true });
  const tones = new View(stage(right, "The spectrum before and after, and the factor for each frequency", "photo-low"), { flat: true });
  legend(root, [["s1", "Before"], ["s2", "The five weights, and the factor that they mean for each frequency"], ["s3", "After"]]);
  const row = controls(root);
  const noise = row.slider("Noise", { min: 0, max: 0.6, step: 0.05, value: 0.35, format: (v) => v.toFixed(2) }, () => compute());
  const place = row.slider("Place", { min: 0, max: N - 1, value: 20 }, () => ((sliding = false), (dirty = true)));
  const out = readouts(root, { sum: "Weighted average at this place", high: "Highest frequency keeps" });

  const jitter = bell(N, 77);
  const size = (signal) => {
    const flat = fftForwardReal(signal);
    return Array.from({ length: HALF + 1 }, (_, k) => Math.hypot(flat[2 * k], flat[2 * k + 1]));
  };
  // The spectrum of the weights alone says what happens to each frequency.
  const factor = size(Float64Array.from({ length: N }, (_, i) => WEIGHTS[i] ?? 0));
  let sliding = !still();
  let time = 0;
  let dirty = true;
  let signal;
  let smooth;

  function compute() {
    signal = Float64Array.from({ length: N }, (_, i) => Math.sin((4 * Math.PI * i) / N) + noise.value * jitter[i]);
    smooth = conv1dSame(signal, WEIGHTS);
    dirty = true;
  }

  function draw() {
    const at = place.value;
    wave.clear();
    const most = 1.1 * Math.max(1, largest(signal));
    const p = new Plot(wave, { x: [-0.5, N - 0.5], y: [-most, most], box: [12, 28, -12, -12] });
    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    WEIGHTS.forEach((w, k) => {
      const i = at + k - REACH;
      if (i < 0 || i >= N) return;
      p.bar(i - 0.5, i + 0.5, -most, most, fade(colors.s2, 1.1 * w));
    });
    p.line(Array.from(signal, (v, i) => [i, v]), fade(colors.s1, 0.5), 1.5);
    signal.forEach((v, i) => p.dot([i, v], Math.abs(i - at) <= REACH ? 4 : 2.2, colors.s1, { ring: false }));
    p.line(Array.from(smooth.subarray(0, at + 1), (v, i) => [i, v]), colors.s3, 3);
    p.line(Array.from(smooth.subarray(at), (v, i) => [at + i, v]), fade(colors.s3, 0.35), 2);
    p.dot([at, smooth[at]], 6, colors.s3);
    heading(p, p.left, 18, "Over time: five neighbors make one new value");

    tones.clear();
    const [before, after] = [size(signal), size(smooth)];
    // The slow wave is much longer than the noise, so its bar may leave the picture.
    const top = 1.25 * Math.max(...before.slice(4), 2);
    const q = new Plot(tones, { x: [-0.7, HALF + 0.7], y: [0, top], box: [12, 28, -34, -40] });
    q.axes({ x: "Frequency", xs: [0, 8, 16, 24, 32], ys: [], formatX: String });
    q.clip(() => {
      bars(q, before, () => fade(colors.s1, 0.4), 1);
      bars(q, after, () => colors.s3, 3);
    });
    q.line(factor.map((v, k) => [k, 0.94 * v * top]), colors.s2, 2.5);
    q.label(q.right + 5, q.py(0.94 * top) + 4, "1", { color: colors.s2 });
    q.label(q.right + 5, q.py(0) + 4, "0", { color: colors.s2 });
    heading(q, q.left, 18, "As frequencies: each bar gets a factor");
    out.set({ sum: num(smooth[at], 2), high: `${num(100 * factor[HALF], 2)}%` });
  }

  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (sliding) {
        time += dt * 7;
        const next = Math.floor(time) % N;
        if (next !== place.value) {
          place.value = next;
          dirty = true;
        }
      }
      if (dirty || wave.dirty || tones.dirty) draw();
      dirty = wave.dirty = tones.dirty = false;
    },
  };
}
