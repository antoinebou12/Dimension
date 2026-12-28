// The central limit theorem: averages of throws with an odd die, piling up into a bell curve.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { choice, controls, legend, readouts, stage } from "../ui.js";

const SHAPES = {
  die: { name: "Odd die", range: [0, 7], bars: [[1, 0.45], [2, 0.05], [3, 0.05], [4, 0.05], [5, 0.05], [6, 0.35]] },
  waiting: { name: "Waiting time", range: [0, 6] },
  events: { name: "Rare events", range: [-0.5, 5] },
};
const MOST = 20_000;

export function mount(root, { StatisticsAverages, statisticsBell }) {
  const shape = choice(root, "What to throw", Object.entries(SHAPES).map(([id, { name }]) => [id, name]), "die", () => restart());
  const canvas = stage(root, "Above, single throws. Below, a histogram of their averages with a bell curve", "tall");
  legend(root, [["shape", "How likely each value is"], ["s2", "The last throws and their average"], ["s1", "All averages so far"], ["s3", "The bell curve of the theorem"]]);
  const bar = controls(root);
  const size = bar.slider("Throws in each average", { min: 1, max: 50, value: 5 }, () => restart());
  const run = bar.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  bar.button("One more average", () => {
    running = false;
    run.textContent = "Go on";
    averages.throwMore(1);
    dirty = true;
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { averages: "Averages", mean: "Their mean", truth: "True mean", spread: "Their standard deviation", theory: "Theory: σ / √n", close: "Closer than σ / √n (bell: 68.3%)" });

  const view = new View(canvas, { flat: true });
  let averages = null;
  let single = [];
  let running = true;
  let wait = 0;
  let dirty = true;

  function restart() {
    averages?.free();
    averages = new StatisticsAverages(shape.value, size.value);
    // The shape of single throws comes from the same code, with one throw in each average.
    const alone = new StatisticsAverages(shape.value, 1);
    alone.throwMore(20_000);
    const bins = [...alone.bins()];
    single = SHAPES[shape.value].bars ?? bins.map((count, i) => [alone.first + (i + 0.5) * alone.width, count / 20_000]);
    single.width = alone.width;
    alone.free();
    averages.throwMore(1);
    wait = 0;
    running = true;
    run.textContent = "Pause";
    dirty = true;
  }

  function draw() {
    const { range } = SHAPES[shape.value];
    const c = view.context;
    view.clear();
    const middle = Math.round(0.4 * view.height);
    const top = new Plot(view, { x: range, y: [0, 1.15 * Math.max(...single.map((b) => b[1]))], box: [16, 26, -16, middle - 34] });
    const half = Math.min(0.36, 0.5 * single.width);
    for (const [x, share] of single) top.bar(x - half, x + half, 0, share, colors.shape);
    top.axes({ ys: [] });
    top.label(16, 18, "Single throws");

    const last = averages.last();
    const average = last.reduce((a, b) => a + b, 0) / last.length;
    const seen = new Map();
    for (const value of last) {
      const key = Math.round(value * 40);
      const level = seen.get(key) ?? 0;
      seen.set(key, level + 1);
      if (value <= range[1]) top.dot([value, 0], 5, colors.s2);
      if (value <= range[1] && level) top.label(top.px(value), top.bottom - 9, `×${level + 1}`, { align: "center", color: colors.s2 });
    }

    const bins = averages.bins();
    const { first, width, count, mean, error } = averages;
    const xs = Array.from({ length: 241 }, (_, i) => range[0] + ((range[1] - range[0]) * i) / 240);
    const bell = statisticsBell(mean, error, xs);
    const heights = Array.from(bins, (n) => n / (count * width));
    const highest = Math.max(statisticsBell(mean, error, [mean])[0], ...heights);
    const below = new Plot(view, { x: range, y: [0, 1.12 * highest], box: [16, middle + 26, -16, -38] });
    below.clip(() => {
      heights.forEach((height, i) => {
        if (height) below.bar(first + i * width, first + (i + 1) * width - 0.1 * width, 0, height, fade(colors.s1, 0.8));
      });
      below.line(xs.map((x, i) => [x, bell[i]]), colors.s3, 2.5);
    });
    below.axes({ ys: [], x: `Average of ${last.length} ${last.length === 1 ? "throw" : "throws"}` });
    below.label(16, middle + 18, "Averages");
    if (average <= range[1]) {
      below.stroke([[top.px(average), top.bottom + 22], [below.px(average), below.bottom]], colors.s2, 1.5, [5, 4]);
      below.dot([average, 0], 6, colors.s2);
    }
    c.setLineDash([]);

    numbers.set({
      averages: count.toLocaleString("en-US"),
      mean: averages.averageMean.toFixed(3),
      truth: mean.toFixed(3),
      spread: count > 1 ? averages.averageDeviation.toFixed(3) : "–",
      theory: error.toFixed(3),
      close: `${((100 * averages.close) / count).toFixed(1)}%`,
    });
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait += dt;
      if (running && averages.count < MOST) {
        // Slow at first, to see single averages arrive, and then faster and faster.
        const { count } = averages;
        if (count > 12 || wait > 0.3) {
          averages.throwMore(Math.min(MOST - count, Math.ceil(count / 60)));
          wait = 0;
          dirty = true;
        }
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
