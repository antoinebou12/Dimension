// A run of random points, and the picture of how its estimate settles down.

import { colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";

export const number = (n) => n.toLocaleString("en-US");
const short = (n) => (n >= 1e6 ? `${n / 1e6}M` : n >= 1e3 ? `${n / 1e3}k` : String(n));
/** With fewer points, the spread says too little about the error. */
export const ENOUGH = 10;

/**
 * Throws `most` points. `points` has the first `keep` of them, each with its coordinates and its value,
 * and `path` the numbers after 1, 2, 3 … points, with larger and larger gaps, and after each of `sizes`.
 */
export function record(lib, kind, dims, seed, { sizes = [], most, keep = 0 }) {
  const run = new lib.WasmMonteCarlo(kind, dims, seed);
  const counts = new Set([...sizes, keep, most]);
  for (let k = 0; 10 ** (k / 16) <= most; k++) counts.add(Math.round(10 ** (k / 16)));
  const flat = [];
  const path = [];
  let done = 0;
  for (const n of [...counts].filter((n) => n > 0 && n <= most).sort((a, b) => a - b)) {
    const more = n - done;
    flat.push(...run.throw(more, n <= keep ? more : 0));
    done = n;
    const [, average, estimate, error] = run.numbers();
    path.push({ n, average, estimate, error });
  }
  const { truth } = run;
  run.free();
  const size = dims + 1;
  return { points: Array.from({ length: flat.length / size }, (_, i) => flat.slice(i * size, (i + 1) * size)), path, truth };
}

/** The numbers of a run after `n` points. */
export const after = (run, n) => run.path.find((step) => step.n === n);

/**
 * The estimate over the number of points. `half` is half of the height of the plot around the truth, and
 * `factor` makes the shown number out of the estimate.
 */
export function funnel(view, { run, others, n, half, factor = 1, name }) {
  view.clear();
  const truth = factor * run.truth;
  const most = run.path.at(-1).n;
  const plot = new Plot(view, { x: [1, most], y: [truth - half, truth + half], box: [40, 14, -16, -36], log: true });
  const tens = Array.from({ length: Math.floor(Math.log10(most)) + 1 }, (_, k) => 10 ** k);
  plot.axes({ x: "Number of points", xs: tens, formatX: short });
  const at = (step) => [step.n, factor * step.estimate];
  const seen = run.path.filter((step) => step.n <= n);
  plot.clip(() => {
    for (const other of others) plot.line(other.path.map(at), fade(colors.muted, 0.3), 1);
    const sure = seen.filter((step) => step.n >= ENOUGH);
    const end = (step, side) => factor * (step.estimate + 2 * side * step.error);
    if (sure.length > 1) plot.band(sure.map((step) => [step.n, end(step, -1), end(step, 1)]), fade(colors.s1, 0.22));
    plot.line([[1, truth], [most, truth]], colors.ink, 1.5, [6, 5]);
    if (seen.length > 1) plot.line(seen.map(at), colors.s1, 2.4);
    if (seen.length) plot.dot(at(seen.at(-1)), 5, colors.s1);
  });
  plot.label(plot.right - 2, plot.py(truth) - 9, name, { align: "right" });
}
