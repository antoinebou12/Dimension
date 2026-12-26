// How long each sorting algorithm takes in this browser, for lists of different lengths.

import { sequential } from "../view.js";
import { lineChart } from "../chart.js";
import { choice, controls, digits, h, readouts } from "../ui.js";
import { Queue, nanoseconds, sheet } from "../flat.js";

const METHODS = [
  { id: "insertion", name: "Insertion", color: "bad" }, { id: "heap", name: "Heap", color: "s2" },
  { id: "merge", name: "Merge", color: "s3" }, { id: "quick", name: "Quick", color: "s1" },
  { id: "radix", name: "Radix", color: "ink" }, { id: "standard", name: "Rust library", quiet: true },
];
const POWERS = Array.from({ length: 13 }, (_, i) => i + 4);
/** With more time than this for a list, the next longer list would take too long. */
const SLOW = 6e6;

export function mount(root, { sortInput, SortTimer }) {
  const order = choice(root, "Order at the start",
    [["random", "Random"], ["sorted", "Sorted"], ["reversed", "Reversed"], ["few", "Few different"]], "random", () => measure());
  root.append(h("p", {}, "The start of the list, with small numbers in one color and large numbers in the other:"));
  const strip = sheet(root, "The numbers of the list as colors, from left to right", "strip");
  const chart = lineChart(root, {
    title: "Time per item", x: "Length of the list, as a power of 2", y: "nanoseconds", log: true, format: (v) => digits(v, 2), height: 300,
  });
  const numbers = readouts(root, { quick: "Quicksort, 65 536 items", radix: "Radix sort, 65 536 items", slowest: "Insertion sort, 4096 items" });
  controls(root).button("Measure again", () => measure());
  const queue = new Queue(4);
  let list = [];
  let dirty = true;

  function measure() {
    list = sortInput(order.value, 200, 1);
    const jobs = POWERS.flatMap((power) => METHODS.map((method) => ({ power, method })));
    const points = new Map(METHODS.map(({ id }) => [id, []]));
    numbers.set({ quick: "–", radix: "–", slowest: "–" });
    queue.start(jobs.length, (i) => {
      const { power, method } = jobs[i];
      const seen = points.get(method.id);
      const items = 2 ** power;
      if (seen.length && seen.at(-1)[1] * (items / 2) > SLOW) return;
      const timer = new SortTimer(sortInput(order.value, items, 1));
      const time = nanoseconds((times) => timer.run(method.id, times));
      timer.free();
      seen.push([power, time / items]);
      const shown = `${digits(time / 1e6, 2)} ms`;
      if (power === 16 && method.id === "quick") numbers.set({ quick: shown });
      if (power === 16 && method.id === "radix") numbers.set({ radix: shown });
      if (power === 12 && method.id === "insertion") numbers.set({ slowest: shown });
      chart.update({ series: METHODS.map((m) => ({ ...m, points: points.get(m.id) })) });
    });
    dirty = true;
  }

  function draw() {
    const c = strip.context;
    const wide = strip.width / list.length;
    strip.clear();
    list.forEach((item, i) => {
      c.fillStyle = sequential(item / 65535);
      c.fillRect(i * wide, 0, wide + 0.5, strip.height);
    });
  }

  measure();
  return {
    redraw: () => (dirty = true),
    frame() {
      queue.run();
      if (dirty || strip.dirty) draw();
      dirty = strip.dirty = false;
    },
  };
}
