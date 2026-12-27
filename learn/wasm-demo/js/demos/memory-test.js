// How often a test notices a memory, for 1000 recordings of the same length.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, readouts, stage } from "../ui.js";

const TIMES = 1000;
const BINS = 20;
const LENGTHS = [20, 50, 100, 200, 500, 1000, 2000];

export function mount(root, { memoryTests }) {
  const view = new View(stage(root, "How many of 1000 recordings got each p-value. The first bar is below 5%.", "low"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const stay = row.slider("True chance to repeat the last state", { min: 20, max: 80, value: 60, format: (v) => `${v}%` }, () => run());
  const length = row.slider("Length of each recording", { min: 0, max: LENGTHS.length - 1, value: 2, format: (i) => String(LENGTHS[i]) }, () => run());
  row.button("Record again", () => run());
  const out = readouts(root, { found: "The test sees a memory in", missed: "It sees nothing in" });
  let bins = [];
  let seed = 1;

  function run() {
    const values = memoryTests(stay.value / 100, LENGTHS[length.value], TIMES, seed++);
    bins = new Array(BINS).fill(0);
    for (const p of values) bins[Math.min(BINS - 1, Math.floor(p * BINS))]++;
    const found = bins[0];
    out.set({ found: `${found} of ${TIMES}`, missed: `${TIMES - found} of ${TIMES}` });
    if (stay.value === 50) say("There is no memory here, so each alarm is a false one. All p-values are about equally likely, and 5% of them are below 5%. That is the price of this limit.");
    else if (found < 0.5 * TIMES) say("The memory is real, but most recordings are too short to show it. “Nothing found” does not mean that nothing is there.");
    else if (found < 0.95 * TIMES) say("Now most recordings show the memory. A longer one, or a stronger memory, makes the first bar higher.");
    else say("With this length, almost every recording shows the memory.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const most = Math.max(...bins, 100);
    const plot = new Plot(view, { x: [0, 1], y: [0, 1.08 * most], box: [50, 24, -14, -40] });
    plot.axes({ x: "p-value", y: "Recordings", formatX: (v) => `${Math.round(100 * v)}%` });
    bins.forEach((count, i) => plot.bar((i + 0.08) / BINS, (i + 0.92) / BINS, 0, count, i ? fade(colors.muted, 0.6) : colors.s1));
    plot.line([[0, TIMES / BINS], [1, TIMES / BINS]], colors.s2, 1.5, [6, 5]);
    plot.label(plot.right - 4, plot.py(TIMES / BINS) - 8, "without any memory", { align: "right", color: colors.s2 });
    view.flush();
  }

  run();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
