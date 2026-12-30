// Take the noise out of a signal: transform, drop the small numbers, transform back.

import { View, colors, draggable, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, controls, legend, readouts, stage } from "../../demos/js/ui.js";
import { bell, heading, largest, num, rootMeanSquare } from "./signals.js";

const N = 256;
const LEVELS = 5;
/** Numbers that are no differences: the averages of the last level. */
const AVERAGES = N >> LEVELS;
const bump = (t, at, width) => Math.exp(-(((t - at) / width) ** 2));
const SIGNALS = {
  steps: ["Steps", (t) => (t < 0.2 ? 0 : t < 0.38 ? 1.6 : t < 0.7 ? -0.9 : t < 0.8 ? 1 : 0.3)],
  heart: ["Heartbeat", (t) => [0.15, 0.48, 0.81].reduce((s, c) => s + 1.9 * bump(t, c, 0.008) - 0.5 * bump(t, c + 0.025, 0.01) + 0.35 * bump(t, c + 0.13, 0.03), 0)],
  hills: ["Hills", (t) => 0.9 * Math.sin(4 * Math.PI * t) + 0.5 * Math.sin(2 * Math.PI * t)],
};

export function mount(root, lib) {
  const KINDS = {
    haar: [lib.dwtHaarMultilevelForward, lib.dwtHaarMultilevelInverse],
    db4: [lib.dwtDb4MultilevelForward, lib.dwtDb4MultilevelInverse],
  };
  const canvas = stage(root, "The noisy signal with the cleaned one on top. Below, all numbers of the transform. Those between the two lines are dropped.", "tall");
  legend(root, [["s1", "Noisy signal"], ["ink", "Without noise, only for comparison"], ["s3", "Result"], ["s2", "Differences that stay, the gray ones are dropped"]]);
  const row = controls(root);
  const which = row.select("Signal", Object.entries(SIGNALS).map(([id, [name]]) => [id, name]), "steps", () => load());
  const kind = row.select("Wavelet", [["haar", "Haar"], ["db4", "Daubechies, 4 factors"]], "haar", () => load());
  const strength = row.slider("Noise", { min: 0, max: 0.5, step: 0.01, value: 0.22, format: (v) => v.toFixed(2) }, () => load());
  const limit = row.slider("Limit", { min: 0, max: 3, step: 0.01, value: 0.7, format: (v) => v.toFixed(2) }, () => (dirty = true));
  row.button("Suggest a limit", () => {
    limit.value = suggested;
    dirty = true;
  });
  const out = readouts(root, { stay: "Numbers that stay", before: "Error before", after: "Error after" });
  const say = caption(root);

  const view = new View(canvas, { flat: true });
  const jitter = bell(N, 4);
  let clean;
  let noisy;
  let numbers;
  let suggested = 0;
  let plot = null;
  let dirty = true;

  function load() {
    clean = Float64Array.from({ length: N }, (_, i) => SIGNALS[which.value][1](i / N));
    noisy = clean.map((v, i) => v + strength.value * jitter[i]);
    numbers = KINDS[kind.value][0](noisy, LEVELS);
    // The finest differences are the second half of the list.
    suggested = Math.min(3, lib.noiseLimit(numbers.subarray(N / 2), N));
    limit.value = suggested;
    dirty = true;
  }

  /** Bars in the order of the transform, the widest first. Each level gets the same width in the picture. */
  function drawNumbers(kept, wide, top) {
    const { width } = view;
    const reach = Math.max(1.15 * suggested, 0.6, Math.min(3.4, 1.05 * largest(numbers.subarray(AVERAGES))));
    const q = (plot = new Plot(view, { x: [0, LEVELS], y: [-reach, reach], box: [14, top, width - 14, -26] }));
    const band = Math.min(limit.value, reach);
    q.bar(0, LEVELS, -band, band, fade(colors.muted, 0.13));
    const zero = q.py(0);
    for (let level = LEVELS; level >= 1; level--) {
      const count = N >> level;
      const x = LEVELS - level;
      if (x) q.stroke([[q.px(x), q.top], [q.px(x), q.bottom]], colors.line, 1);
      q.clip(() => {
        for (let i = 0; i < count; i++) {
          const at = count + i;
          const [x0, x1] = [q.px(x + 0.03 + (0.94 * i) / count), q.px(x + 0.03 + (0.94 * (i + 1)) / count)];
          const space = Math.min(1.5, 0.15 * (x1 - x0));
          const y = q.py(numbers[at]);
          q.c.fillStyle = kept[at] ? colors.s2 : fade(colors.muted, 0.7);
          q.c.fillRect(x0 + space, Math.min(zero, y), x1 - x0 - 2 * space, Math.max(1, Math.abs(y - zero)));
        }
      });
      q.label(q.px(x + 0.5), q.bottom + 17, wide ? `${2 ** level} samples wide` : String(2 ** level), { align: "center", light: true, color: colors.muted });
    }
    for (const sign of [1, -1]) q.stroke([[q.left, q.py(sign * band)], [q.right, q.py(sign * band)]], colors.ink, 1.5, [6, 5]);
    q.dot([LEVELS - 0.03, band], 7, colors.ink);
    heading(q, q.left, top - 10, wide ? "Its differences on each level. Drag the dashed line" : "Differences on each level");
  }

  function draw() {
    const kept = lib.dropSmallDetails(numbers, AVERAGES, limit.value);
    const result = KINDS[kind.value][1](kept, LEVELS);
    const [before, after] = [rootMeanSquare(noisy, clean), rootMeanSquare(result, clean)];

    view.clear();
    const { width, height } = view;
    const middle = 0.54 * height;
    const most = 1.08 * largest(noisy);
    const p = new Plot(view, { x: [0, N - 1], y: [-most, most], box: [14, 26, -14, middle] });
    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    p.line(Array.from(noisy, (v, i) => [i, v]), fade(colors.s1, 0.55), 1.5);
    p.line(Array.from(result, (v, i) => [i, v]), colors.s3, 3);
    p.line(Array.from(clean, (v, i) => [i, v]), colors.ink, 1.5, [2, 5]);
    heading(p, p.left, 17, "The signal");
    drawNumbers(kept, width > 560, middle + 38);

    const count = numbers.reduce((s, _, i) => s + Number(i < AVERAGES || kept[i] !== 0), 0);
    out.set({ stay: `${count} of ${N}`, before: num(before, 2), after: num(after, 2) });
    if (limit.value === 0) say("With the limit zero, nothing is dropped, and the noise stays.");
    else if (limit.value > 1.6 * suggested + 0.05) say("The limit is high. Now it drops real parts of the signal too, and the result gets blocky.");
    else if (limit.value < 0.6 * suggested) say("The limit is low. Some of the noise is above it and stays as small spikes.");
    else say("Noise spreads evenly over all numbers and stays small everywhere. An edge of the signal makes a few large ones. A limit between both keeps the edge sharp.");
  }

  draggable(view, () => (plot ? [plot.handle([LEVELS - 0.03, Math.min(limit.value, plot.y[1])], (_, y) => {
    limit.value = Math.max(0, Math.min(3, y));
    dirty = true;
  }, 34)] : []));
  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
