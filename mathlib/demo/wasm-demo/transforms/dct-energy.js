// Why the DCT needs fewer numbers than the FFT: it mirrors the signal instead of repeating it.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { lineChart } from "../../demos/js/chart.js";
import { caption, controls, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { heading, largest, names, num, rootMeanSquare, samples } from "./signals.js";

const N = 32;

export function mount(root, { arrowSum, dct2Forward, dct2Inverse, fourierArrows, keepLargest }) {
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const mirror = new View(stage(left, "The signal with its mirror image on both sides, as the DCT sees it, and what is left of it", "small"), { flat: true });
  const repeat = new View(stage(right, "The signal repeated on both sides, as the FFT sees it, and what is left of it", "small"), { flat: true });
  legend(root, [["s1", "The signal"], ["muted", "How it goes on for the transform"], ["s3", "Rebuilt from the kept numbers"], ["bad", "A jump"]]);
  const row = controls(root);
  const which = row.select("Signal", names("slope", "hill", "waves", "steps", "noisy"), "slope", () => compute());
  const keep = row.slider("Numbers to keep", { min: 1, max: N, value: 5 }, () => (dirty = true));
  const out = readouts(root, { dct: "Error with the DCT", fft: "Error with the FFT" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Error for each number of kept values", x: "Numbers that are kept", y: "Typical error", format: (v) => num(v, 2), height: 210 });

  let signal;
  let results;
  let dirty = true;

  /** Rebuilds the signal from the largest `count` coefficients of the DCT. */
  const fromCosines = (count) => dct2Inverse(keepLargest(dct2Forward(signal), count));

  /** The same with the FFT. An arrow costs two numbers, its length and its angle, unless it never turns or flips at every sample. */
  function fromArrows(count) {
    const arrows = fourierArrows(signal);
    const kept = [];
    let left = count;
    for (let i = 0; i < arrows.length; i += 3) {
      const cost = arrows[i] === 0 || arrows[i] === N / 2 ? 1 : 2;
      if (cost > left) continue;
      left -= cost;
      kept.push(...arrows.subarray(i, i + 3));
    }
    return arrowSum(Float64Array.from(kept), N);
  }

  function compute() {
    signal = samples(which.value, N);
    results = Array.from({ length: N }, (_, i) => [fromCosines(i + 1), fromArrows(i + 1)]);
    dirty = true;
  }

  function picture(view, title, around, rebuilt, jump) {
    view.clear();
    const most = 1.25 * Math.max(largest(signal), 0.5);
    const p = new Plot(view, { x: [-N / 2, 1.5 * N - 1], y: [-most, most], box: [8, 30, -8, -10] });
    p.bar(-0.5, N - 0.5, -most, most, fade(colors.s1, 0.07));
    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    const part = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => [from + i, around(from + i)]);
    p.line(part(-N / 2, 0), colors.muted, 2);
    p.line(part(N - 1, 1.5 * N - 1), colors.muted, 2);
    if (jump)
      for (const i of [0, N]) p.line([[i - 1, around(i - 1)], [i, around(i)]], colors.bad, 4);
    p.line(part(0, N - 1), colors.s1, 5);
    p.line(Array.from(rebuilt, (v, i) => [i, v]), colors.s3, 2.5);
    rebuilt.forEach((v, i) => p.dot([i, v], 2.5, colors.s3, { ring: false }));
    heading(p, p.left, 19, title);
  }

  function draw() {
    const [cosines, arrows] = results[keep.value - 1];
    const [first, last] = [signal[0], signal[N - 1]];
    // A step at the seam that is much larger than the steps inside.
    const inside = Math.max(...Array.from(signal.subarray(1), (v, i) => Math.abs(v - signal[i])));
    const jump = Math.abs(first - last) > 1.5 * inside;
    picture(mirror, "DCT: a mirror at each end", (i) => signal[i < 0 ? -1 - i : i < N ? i : 2 * N - 1 - i], cosines, false);
    picture(repeat, "FFT: the same again", (i) => signal[(i + N) % N], arrows, jump);
    const [a, b] = results[keep.value - 1].map((r) => rootMeanSquare(signal, r));
    out.set({ dct: num(a, 2), fft: num(b, 2) });
    chart.update({
      marker: keep.value,
      series: [["DCT", "s1", 0], ["FFT", "s2", 1]].map(([name, color, i]) => ({
        name, color, points: results.map((pair, k) => [k + 1, rootMeanSquare(signal, pair[i])]),
      })),
    });
    const same = Math.abs(a - b) < 0.15 * Math.max(a, b, 0.02);
    if (jump && a < b) say("Repeated, this signal jumps at the seam, and a jump needs many frequencies. In the mirror, the end meets itself, so there is no jump. A few slow cosines are enough.");
    else if (same) say("Here both need about the same. The advantage of the DCT comes from smooth signals whose ends differ.");
    else if (a < b) say("The DCT gets closer with the same amount of numbers.");
    else say("Here the FFT gets closer with the same amount of numbers. Waves that fit exactly into the piece are a single arrow each, and the mirror breaks them at both ends.");
  }

  compute();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || mirror.dirty || repeat.dirty) draw();
      dirty = mirror.dirty = repeat.dirty = false;
    },
  };
}
