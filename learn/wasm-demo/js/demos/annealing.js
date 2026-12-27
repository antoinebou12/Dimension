// The same cities for two searches: one takes only shorter tours, the other one starts hot.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups, strokePath } from "../fields.js";
import { clickable } from "../surface.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const HOT = 0.3;
const COLD = 0.002;
/** Random changes that both searches try in each second. */
const TRIES = 40_000;
const MAPS = [["random", "Random"], ["groups", "Four towns"], ["circle", "Circle"]];
const SAMPLES = 500;
const MOST = 200;

export function mount(root, { AnnealingTour, annealingBest, annealingChance, annealingCities, annealingCooled }) {
  const map = choice(root, "Map", MAPS, "random", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const views = ["Only shorter tours", "Simulated annealing"].map((name) => {
    const side = h("div");
    split.append(side);
    side.append(h("h3", {}, name));
    return new View(stage(side, `${name}: a tour through all cities`), { flat: true, target: [0.5, 0.5, 0], fit: [0.5, 0.5] });
  });
  const chart = new View(stage(root, "Length of both tours and the temperature over time", "low"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const heat = row.slider("Temperature", { min: -3, max: 0, step: 0.01, value: -0.5, format: (v) => digits(10 ** v, 2) }, () => (byHand = true));
  row.button("Heat up again", () => {
    [part, byHand, history] = [0, false, []];
  });
  row.button("Start again", () => restart());
  const time = row.slider("Cooling takes", { min: 2, max: 30, value: 9, format: (v) => `${v} s` });
  const count = row.slider("Cities", { min: 5, max: MOST, value: 60 }, () => load());
  row.button("Other cities", () => {
    seed += 1;
    load();
  });
  const out = readouts(root, { greedy: "Only shorter tours", annealing: "Annealing", best: "Best of all tours", chance: "Chance to take a tour that is 0.1 longer" });

  let seed = 1;
  let cities = [];
  let tours = [];
  let best = NaN;
  let history = [];
  let part = 0;
  let byHand = false;
  let dirty = true;

  function load() {
    cities = groups(annealingCities(map.value, count.value, seed), 2);
    restart();
  }

  function restart() {
    tours.forEach((tour) => tour.free());
    const flat = Float64Array.from(cities.flat());
    tours = [0, 1].map(() => new AnnealingTour(flat, seed));
    best = annealingBest(flat);
    [part, byHand, history] = [0, false, []];
    dirty = true;
  }

  function sentence(chance) {
    if (chance > 0.6) return "Hot: many changes are taken, also bad ones. The tour jumps around.";
    if (chance > 0.02) return "Warm: short tours are taken more often, but it can still climb out of a dead end.";
    const [greedy, warm] = tours.map((tour) => tour.length);
    const gain = 1 - warm / greedy;
    if (!byHand && part >= 1) return gain > 0.001 ? `Cold and done. The tour on the right is ${digits(100 * gain, 2)}% shorter, because it did not get stuck so early.` : `Cold and done. This time, ${gain < -0.001 ? "the simple search was lucky and found the shorter tour" : "both tours are equally long"}. Start again, or take more cities.`;
    return "Cold: a longer tour is taken only if it is a tiny bit longer. The order of the cities hardly changes now.";
  }

  function draw() {
    const temperature = 10 ** heat.value;
    views.forEach((view, k) => {
      view.clear();
      const order = tours[k].order();
      if (order.length > 1) strokePath(view, [...order, order[0]].map((i) => cities[i]), colors[k ? "s1" : "s2"], 2.5, { lift: 1 });
      cities.forEach((city) => view.dot([...city, 0], cities.length > 100 ? 3 : 4.5, colors.ink, { lift: 2 }));
      view.flush();
    });

    chart.clear();
    const lengths = tours.map((tour) => tour.length);
    const shortest = Math.min(...lengths, ...(Number.isNaN(best) ? [] : [best]));
    // The chart shows the good lengths. While the tour is much longer, the scale grows in a few large steps.
    const recent = Math.max(...lengths, ...history.slice(-40).map((sample) => Math.max(sample[0], sample[1])));
    let top = 1.9 * shortest;
    while (top < recent) top *= 1.4;
    const plot = new Plot(chart, { x: [0, SAMPLES], y: [0.9 * shortest, top], box: [48, 24, -14, -28] });
    plot.axes({ y: "Length", xs: [] });
    plot.label((plot.left + plot.right) / 2, plot.bottom + 18, "Time", { align: "center", color: colors.muted, light: true });
    plot.clip(() => {
      plot.line(history.map(([, , t], i) => [i, plot.y[0] + (plot.y[1] - plot.y[0]) * (0.04 + 0.9 * t)]), fade(colors.muted, 0.7), 1.5, [3, 4]);
      [0, 1].forEach((k) => plot.line(history.map((all, i) => [i, all[k]]), colors[k ? "s1" : "s2"], 2.5));
      if (!Number.isNaN(best)) plot.line([[0, best], [SAMPLES, best]], colors.s3, 2, [6, 5]);
    });
    if (!Number.isNaN(best)) plot.label(plot.right - 4, plot.py(best) + 13, "Best of all tours", { align: "right", color: colors.s3 });
    if (history.length > 40) {
      const [, , t] = history[30];
      plot.label(plot.px(34), plot.py(plot.y[0] + (plot.y[1] - plot.y[0]) * (0.04 + 0.9 * t)) - 8, "Temperature", { color: colors.muted, light: true });
    }
    const chance = annealingChance(0.1, temperature);
    out.set({
      greedy: lengths[0].toFixed(3),
      annealing: lengths[1].toFixed(3),
      best: Number.isNaN(best) ? "unknown" : best.toFixed(3),
      chance: chance < 1e-4 ? "below 0.01%" : `${digits(100 * chance, 2)}%`,
    });
    say(sentence(chance));
  }

  views.forEach((view) => {
    draggable(view, () => cities.map(([x, y], i) => ({
      at: [x, y, 0],
      reach: 16,
      move: ([a, b]) => {
        cities[i] = [a, b].map((v) => Math.max(0.02, Math.min(0.98, v)));
        tours.forEach((tour) => tour.moveCity(i, ...cities[i]));
        best = annealingBest(Float64Array.from(cities.flat()));
        dirty = true;
      },
    })));
    clickable(view, (event) => {
      const [x, y] = view.unproject(event);
      if (cities.length >= MOST || Math.min(x, y) < 0 || Math.max(x, y) > 1) return;
      cities.push([x, y]);
      count.value = cities.length;
      restart();
    });
  });
  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!byHand) {
        part = Math.min(1, part + dt / time.value);
        heat.value = Math.log10(annealingCooled(HOT, COLD, part));
      }
      const temperature = 10 ** heat.value;
      const times = Math.round(TRIES * dt);
      const taken = tours[0].search(0, times) + tours[1].search(byHand || part < 1 ? temperature : COLD, times);
      if (byHand || part < 1) {
        // One sample for each part of the time, so that the whole cooling fits into the chart.
        const wanted = byHand ? history.length + 1 : Math.ceil(part * SAMPLES);
        while (history.length < wanted) history.push([tours[0].length, tours[1].length, (heat.value + 3) / 3]);
        if (history.length > SAMPLES) history.splice(0, history.length - SAMPLES);
        dirty = true;
      }
      if (taken || dirty || views.some((view) => view.dirty) || chart.dirty) draw();
      dirty = chart.dirty = false;
      views.forEach((view) => (view.dirty = false));
    },
  };
}
