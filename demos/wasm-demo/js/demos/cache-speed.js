// Loops of different sizes: how often a simulated cache misses, and the time on this computer.

import { colors } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, readouts } from "../ui.js";
import { Queue, groups, letters, nanoseconds, sheet } from "../flat.js";

const TESTS = {
  matrix: {
    name: "Rows or columns", powers: [4, 5, 6, 7, 8, 9], picture: 24,
    loops: [["rows", "Rows"], ["columns", "Columns"]],
    text: "The size is the width of the matrix. A power of 2 is the worst case for columns, because all numbers of a column then fight for a few sets of the cache.",
  },
  product: {
    name: "Matrix product", powers: [3, 4, 5, 6, 7, 8, 9], picture: 8,
    loops: [["byColumns", "Simple"], ["byRows", "Along rows"], ["inBlocks", "In blocks"]],
    text: "The size is the width of the matrices, and “Simple” is row times column. The blocks have the fewest misses. But they are small here, so their loops have to count a lot, and going along the rows is often faster.",
  },
  objects: {
    name: "Objects or lists", powers: [8, 10, 12, 14, 16, 18], picture: 256,
    loops: [["structs", "Objects"], ["arrays", "Lists"]],
    text: "The size is the number of objects, and “Lists” has one list for each field. With large sizes, the loop over objects misses at every read. But the time hardly grows: the steps are regular, so most processors guess the next line and load it early. The simulation does not do that.",
  },
  list: {
    name: "Linked list or array", powers: [8, 10, 12, 14, 16, 18, 20], picture: 256,
    loops: [["list", "Linked list"], ["array", "Array"]],
    text: "The size is the number of items. Nobody can guess where the next item of the list is, so the processor has to wait for each one. With a million items, this is often more than ten times slower than the array.",
  },
};
const COLORS = ["s1", "s2", "s3"];

export function mount(root, { cacheTrace, cacheMissRate, LoopTimer }) {
  const test = choice(root, "Which loops", Object.entries(TESTS).map(([id, { name }]) => [id, name]), "list", () => measure());
  root.append(h("h3", {}, "The way through memory"));
  const view = sheet(root, "Which number each loop reads at which time", "low");
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  const rates = lineChart(left, { title: "Simulated: reads that miss, in percent", x: "Size, as a power of 2", y: "percent" });
  const times = lineChart(right, { title: "Measured on your computer: time per read", x: "Size, as a power of 2", y: "nanoseconds" });
  const say = caption(root);
  const numbers = readouts(root, { misses: "Misses at the largest size", ratio: "Slowest against fastest loop, measured" });
  controls(root).button("Measure again", () => measure());
  const queue = new Queue(4);
  let traces = [];
  let dirty = true;

  function measure() {
    const { loops, powers, picture, text } = TESTS[test.value];
    traces = loops.map(([id]) => groups(cacheTrace(id, picture, 4, 2), 3));
    say(text);
    numbers.set({ misses: "–", ratio: "–" });
    const lines = () => loops.map(([, name], i) => ({ name, color: COLORS[i], points: [] }));
    const [missed, spent] = [lines(), lines()];
    const jobs = powers.flatMap((power) => loops.map(([id], i) => ({ power, id, i })));
    queue.start(jobs.length, (job) => {
      const { power, id, i } = jobs[job];
      missed[i].points.push([power, 100 * cacheMissRate(id, 2 ** power)]);
      const timer = new LoopTimer(id, 2 ** power);
      spent[i].points.push([power, nanoseconds((n) => timer.run(n)) / timer.reads()]);
      timer.free();
      rates.update({ series: missed });
      times.update({ series: spent });
      if (job < jobs.length - 1) return;
      const last = spent.map((line) => line.points.at(-1)[1]);
      numbers.set({
        misses: missed.map((line) => `${digits(line.points.at(-1)[1], 2)} %`).join(" / "),
        ratio: `${digits(Math.max(...last) / Math.min(...last), 2)} times`,
      });
    });
    dirty = true;
  }

  function draw() {
    const c = view.context;
    const { loops } = TESTS[test.value];
    const wide = view.width / loops.length;
    view.clear();
    traces.forEach((trace, i) => {
      const most = Math.max(...trace.map(([number]) => number));
      const [x0, y0, w, high] = [i * wide + 12, 30, wide - 24, view.height - 54];
      letters(c, loops[i][1], x0, 15, { align: "left", size: 12 });
      c.strokeStyle = colors.line;
      c.strokeRect(x0 - 4, y0 - 4, w + 8, high + 8);
      trace.forEach(([number, hit], k) => {
        c.fillStyle = hit ? colors.s3 : colors.s2;
        c.fillRect(x0 + (k / trace.length) * w - 1, y0 + (number / most) * high - 1, 2.4, 2.4);
      });
      letters(c, "time →", x0, view.height - 11, { align: "left", size: 11, weight: 400, color: colors.muted });
      letters(c, "↓ place in memory", x0 + w, view.height - 11, { align: "right", size: 11, weight: 400, color: colors.muted });
    });
  }

  measure();
  return {
    redraw: () => (dirty = true),
    frame() {
      queue.run();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
