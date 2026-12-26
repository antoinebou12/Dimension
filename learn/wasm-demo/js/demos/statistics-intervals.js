// A hundred samples with their confidence intervals, and how many of them contain the truth.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { controls, legend, readouts, stage } from "../ui.js";

const SAMPLES = 100;
const TRUTH = 500;
// The first picture shows a typical case, where five intervals miss the truth.
const FIRST = 4;

export function mount(root, { statisticsIntervals }) {
  const canvas = stage(root, "A hundred vertical lines, one for each sample, and a horizontal line for the true value");
  legend(root, [["s1", "The interval contains the truth"], ["s2", "It misses the truth"], ["s3", "The true mean, 500 ml"]]);
  const bar = controls(root);
  const size = bar.slider("Bottles in each sample", { min: 2, max: 40, value: 5 }, () => restart());
  const level = bar.select("Confidence", [["0.8", "80%"], ["0.9", "90%"], ["0.95", "95%"], ["0.99", "99%"]], "0.95", () => restart());
  const kind = bar.select("Computed with", [["student", "Student t"], ["normal", "Normal distribution"]], "student", () => restart());
  bar.button("100 new samples", () => next());
  bar.button("Repeat 100 times", () => {
    for (let i = 0; i < 100; i++) next();
  });
  const numbers = readouts(root, { caught: "Contain the truth", missed: "Miss it", total: "So far", share: "Share so far" });

  const view = new View(canvas, { flat: true });
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let intervals = [];
  let [seed, total, all] = [0, 0, 0];
  let shown = still ? SAMPLES : 0;
  let dirty = true;

  const catches = ([, low, high]) => low <= TRUTH && TRUTH <= high;

  function next() {
    seed += 1;
    const flat = statisticsIntervals(SAMPLES, size.value, Number(level.value), kind.value === "normal", FIRST + seed);
    intervals = Array.from({ length: SAMPLES }, (_, i) => [...flat.subarray(3 * i, 3 * i + 3)]);
    total += intervals.filter(catches).length;
    all += SAMPLES;
    if (seed > 1) shown = SAMPLES;
    dirty = true;
  }

  function restart() {
    [seed, total, all] = [0, 0, 0];
    next();
  }

  function draw() {
    view.clear();
    const reach = 1.05 * Math.max(...intervals.map(([, low, high]) => Math.max(high - TRUTH, TRUTH - low)));
    const end = Math.min(reach, 45);
    const plot = new Plot(view, { x: [0, SAMPLES], y: [TRUTH - end, TRUTH + end], box: [44, 24, -12, -34] });
    plot.axes({ x: "Sample", y: "ml in a bottle" });
    plot.clip(() => {
      plot.line([[0, TRUTH], [SAMPLES, TRUTH]], colors.s3, 2);
      const width = Math.max(1.5, Math.min(4, (0.5 * (plot.right - plot.left)) / SAMPLES));
      // The orange ones come last and a bit wider, to find them on a small screen as well.
      for (const good of [true, false]) {
        intervals.slice(0, shown).forEach((interval, i) => {
          if (catches(interval) !== good) return;
          const [mean, low, high] = interval;
          const [color, thick] = good ? [colors.s1, width] : [colors.s2, Math.max(3, width)];
          plot.line([[i + 0.5, low], [i + 0.5, high]], color, thick);
          plot.dot([i + 0.5, mean], thick, color, { ring: false });
        });
      }
    });
    const caught = intervals.slice(0, shown).filter(catches).length;
    numbers.set({
      caught: `${caught} of ${shown}`,
      missed: shown - caught,
      total: `${total.toLocaleString("en-US")} of ${all.toLocaleString("en-US")}`,
      share: `${((100 * total) / all).toFixed(1)}%`,
    });
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (shown < SAMPLES) {
        shown += 1;
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
