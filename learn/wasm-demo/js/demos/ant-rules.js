// What the ants know: only the scent, only the distances, or both.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { Queue } from "../flat.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const ROUNDS = 100;
const COLONIES = 6;
const ANTS = 20;
const RULES = [["scent", "s2", "Only the scent"], ["nearness", "s3", "Only the distances"], ["both", "s1", "Both"]];

export function mount(root, { annealingCities, antRounds }) {
  const view = new View(stage(root, "Shortest tour over the rounds, for three kinds of ants"), { flat: true });
  legend(root, RULES.map(([, color, name]) => [color, name]));
  const say = caption(root);
  const row = controls(root);
  const count = row.slider("Cities", { min: 10, max: 60, step: 5, value: 40 }, () => change());
  const nearness = row.slider("Power of the nearness β", { min: 1, max: 8, step: 0.5, value: 4 }, () => change());
  const fading = row.slider("Scent lost per round ρ", { min: 0.02, max: 0.9, step: 0.02, value: 0.2, format: (v) => `${Math.round(100 * v)}%` }, () => change());
  row.button("Other cities", () => {
    seed += 1;
    change();
  });
  const out = readouts(root, Object.fromEntries(RULES.map(([id, , name]) => [id, `${name}, after ${ROUNDS} rounds`])));
  const queue = new Queue(9);
  let seed = 1;
  /** Sums of the lengths after each round, and the number of colonies in them. */
  let sums = [];

  function change() {
    const cities = annealingCities("random", count.value, seed);
    sums = RULES.map(() => ({ all: new Float64Array(ROUNDS), colonies: 0 }));
    queue.start(RULES.length * COLONIES, (i) => {
      const rule = i % RULES.length;
      const [alpha, beta] = [[1, 0], [0, nearness.value], [1, nearness.value]][rule];
      const lengths = antRounds(cities, ANTS, alpha, beta, fading.value, ROUNDS, 1, 1 + Math.floor(i / RULES.length));
      lengths.forEach((length, k) => (sums[rule].all[k] += length));
      sums[rule].colonies += 1;
    });
    view.dirty = true;
  }

  function draw() {
    view.clear();
    if (sums.some(({ colonies }) => !colonies)) return;
    const lines = sums.map(({ all, colonies }) => Array.from(all, (sum) => sum / colonies));
    const low = Math.min(...lines.map((line) => line.at(-1)));
    const plot = new Plot(view, { x: [1, ROUNDS], y: [0, 1.05 * Math.max(...lines.flat())], box: [48, 24, -14, -40] });
    plot.axes({ x: "Rounds", y: "Shortest tour so far" });
    lines.forEach((line, k) => plot.line(line.map((length, i) => [i + 1, length]), colors[RULES[k][1]], k === 2 ? 3 : 2.5));
    out.set(Object.fromEntries(RULES.map(([id], k) => [id, `${digits(lines[k].at(-1), 3)}${lines[k].at(-1) > 1.0005 * low ? ` (${Math.round(100 * (lines[k].at(-1) / low - 1))}% longer)` : ""}`])));
    if (!queue.done) return say("Sending out the ants.");
    const [scent, near, both] = lines.map((line) => line.at(-1));
    if (both <= Math.min(scent, near)) say("Ants with both kinds of knowledge win. The distances give a good start, and the scent keeps what worked.");
    else say("Here, one kind of knowledge alone is as good. Try more cities.");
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
