// Many runs of both searches with different amounts of time.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { Queue } from "../flat.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const TRIES = [1000, 3000, 10_000, 30_000, 100_000, 300_000];
const RUNS = 20;
const COLD = 0.002;

export function mount(root, { annealingCities, annealingRun }) {
  const view = new View(stage(root, "Final length of many runs, for more and more tries"), { flat: true });
  legend(root, [["s2", "Only shorter tours"], ["s1", "Simulated annealing"]]);
  const say = caption(root);
  const row = controls(root);
  const count = row.slider("Cities", { min: 10, max: 120, step: 5, value: 60 }, () => change());
  const heat = row.slider("Temperature at the start", { min: -2.5, max: 0.5, step: 0.1, value: -0.5, format: (v) => digits(10 ** v, 2) }, () => change());
  row.button("Other cities", () => {
    seed += 1;
    change();
  });
  const out = readouts(root, { greedy: "Only shorter tours, average", annealing: "Annealing, average", gain: "Shorter by" });
  const queue = new Queue(9);
  let seed = 1;
  /** Final lengths by method and number of tries. */
  let lengths = [];

  function change() {
    const cities = annealingCities("random", count.value, seed);
    lengths = [0, 1].map(() => TRIES.map(() => []));
    queue.start(2 * RUNS * TRIES.length, (i) => {
      // One run of each kind in turn, so that all columns fill at the same time.
      const run = Math.floor(i / (2 * TRIES.length));
      const [method, k] = [i % 2, Math.floor(i / 2) % TRIES.length];
      lengths[method][k].push(annealingRun(cities, run + 1, TRIES[k], method ? 10 ** heat.value : 0, COLD));
    });
    view.dirty = true;
  }

  const mean = (values) => values.reduce((a, b) => a + b, 0) / values.length;

  function draw() {
    view.clear();
    const all = lengths.flat(2);
    if (!all.length) return;
    const low = Math.min(...all);
    // Runs with little time can be very long, and the picture is about the good ones.
    const top = Math.min(Math.max(...all) * 1.02, low * 1.9);
    const plot = new Plot(view, { x: [600, 500_000], y: [low * 0.97, top], box: [48, 24, -14, -40], log: true });
    plot.axes({ x: "Tries", y: "Final length", xs: TRIES, formatX: (v) => (v < 1000 ? String(v) : `${v / 1000}k`) });
    plot.clip(() => {
      lengths.forEach((rows, method) => {
        const color = colors[method ? "s1" : "s2"];
        rows.forEach((values, k) => values.forEach((value, i) => {
          const shift = (method ? 1.06 : 0.94) * (1 + 0.004 * ((i * 7) % 11));
          plot.dot([TRIES[k] * shift, value], 3, fade(color, 0.45), { ring: false });
        }));
      });
      lengths.forEach((rows, method) => {
        const line = rows.map((values, k) => [TRIES[k], mean(values)]).filter(([, y]) => Number.isFinite(y));
        plot.line(line, colors[method ? "s1" : "s2"], 3);
        line.forEach((at) => plot.dot(at, 5, colors[method ? "s1" : "s2"]));
      });
    });
    const [greedy, warm] = lengths.map((rows) => mean(rows.at(-1)));
    if (!Number.isFinite(greedy + warm)) return;
    const gain = 1 - warm / greedy;
    out.set({ greedy: greedy.toFixed(3), annealing: warm.toFixed(3), gain: `${(100 * gain).toFixed(1)}%`.replace("-", "−") });
    if (!queue.done) say("Running both searches many times.");
    else if (gain < 0.01) say("There is almost no difference here. With few cities or a cold start, both searches do nearly the same.");
    else say(`With little time, going straight down is as good or better. With ${TRIES.at(-1) / 1000}k tries, annealing is ahead, and its runs lie closer together.`);
  }

  change();
  return {
    redraw: draw,
    frame() {
      if (queue.run()) view.dirty = true;
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
