// Many searches for each length of the ban.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { Queue } from "../flat.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const BANS = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256];
const RUNS = 30;
/** Rooms side by side for each number of machines. */
const SIZES = { 12: 4, 16: 4, 20: 5, 25: 5 };

export function mount(root, { tabuFlow, tabuRuns }) {
  const view = new View(stage(root, "Cost after the search, for bans of different lengths"), { flat: true });
  legend(root, [["s1", "Tabu search, average of 30 starts"], ["s2", "Only better swaps, average"]]);
  const say = caption(root);
  const row = controls(root);
  const count = row.select("Machines", Object.keys(SIZES).map((n) => [n, n]), "20", () => change());
  const steps = row.slider("Steps", { min: 50, max: 1000, step: 50, value: 300 }, () => change());
  row.button("Other machines", () => {
    seed += 1;
    change();
  });
  const out = readouts(root, { ban: "Best length of the ban", none: "Without a ban", greedy: "Only better swaps" });
  const queue = new Queue(9);
  let seed = 1;
  let costs = [];
  let greedy = [];

  function change() {
    const n = Number(count.value);
    const flow = tabuFlow("random", n, seed);
    costs = BANS.map(() => []);
    greedy = tabuRuns(flow, SIZES[n], -1, 1000, 100, 1);
    queue.start(RUNS * BANS.length, (i) => {
      const [k, run] = [i % BANS.length, Math.floor(i / BANS.length)];
      costs[k].push(tabuRuns(flow, SIZES[n], BANS[k], steps.value, 1, 1 + run)[0]);
    });
    view.dirty = true;
  }

  const mean = (values) => values.reduce((a, b) => a + b, 0) / values.length;

  function draw() {
    view.clear();
    if (costs.some((all) => !all.length)) return;
    // The best plan that any of the runs has found.
    const low = Math.min(...costs.flat(), ...greedy);
    const above = (cost) => 100 * (cost / low - 1);
    const simple = above(mean(greedy));
    const top = 1.15 * Math.max(simple, ...costs.map((all) => above(mean(all))));
    const plot = new Plot(view, { x: [-0.5, BANS.length - 0.5], y: [0, Math.max(1, top)], box: [48, 24, -14, -40] });
    plot.axes({ x: "Length of the ban in steps", y: "Above the best known plan", formatY: (v) => `${digits(v, 2)}%`, xs: BANS.map((_, k) => k), formatX: (k) => BANS[k] });
    plot.clip(() => {
      costs.forEach((all, k) => all.forEach((cost, i) => plot.dot([k + 0.12 * Math.sin(5 * i), above(cost)], 2.5, fade(colors.s1, 0.35), { ring: false })));
      plot.line([[-0.5, simple], [BANS.length - 0.5, simple]], colors.s2, 2.5, [6, 5]);
      const line = costs.map((all, k) => [k, above(mean(all))]);
      plot.line(line, colors.s1, 3);
      line.forEach((at) => plot.dot(at, 5, colors.s1));
    });
    const means = costs.map((all) => above(mean(all)));
    const best = means.indexOf(Math.min(...means));
    out.set({ ban: `${BANS[best]} steps`, none: `${digits(means[0], 2)}% above`, greedy: `${digits(simple, 2)}% above` });
    if (!queue.done) say("Searching many times.");
    else say(`With a short ban, the search walks in a small circle. Here, a ban of ${BANS[best]} steps works best, but the exact number is not critical. About as many steps as there are machines is a good start.`);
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
