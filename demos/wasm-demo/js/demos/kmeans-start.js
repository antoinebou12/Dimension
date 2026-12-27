// Two ways to pick the first centers, step by step and then in hundreds of runs.

import { View, colors, fade, mix } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";
import { areaView, cells, centerMark, dots, places } from "../clusters.js";

const GROUPS = 12;
const RUNS = 500;
/** A run has found all groups if its spread is at most this many times the best one. */
const GOOD = 1.05;
const WAYS = [
  { id: "random", name: "Random points", color: "s2", careful: false },
  { id: "careful", name: "k-means++", color: "s1", careful: true },
];

export function mount(root, { KmeansTrace, clusterExample, kmeansStart, kmeansChances, kmeansCells, kmeansSpread }) {
  const points = clusterExample("many");
  const all = places(points);
  const row = h("div", { class: "pair" });
  root.append(row);
  const lanes = WAYS.map((way) => {
    const cell = h("div", {}, h("h3", {}, way.name));
    row.append(cell);
    return { ...way, view: areaView(stage(cell, `Points in twelve groups, and the centers from the start with ${way.name}`, "low")) };
  });
  const steps = player(root, { label: "Centers", interval: 0.7, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  bar.button("Another start", () => {
    seed += 1;
    steps.restart();
    begin();
  });
  root.append(h("h3", {}, `The same with ${RUNS} different starts`));
  const chart = new View(stage(root, "How often each spread came out, for both ways to start", "low"), { flat: true });
  const numbers = readouts(root, {
    runs: "Runs so far",
    random: "All groups found with random points",
    careful: "All groups found with k-means++",
    randomAverage: "Average spread with random points",
    carefulAverage: "Average spread with k-means++",
  });

  let seed = 3;
  let dirty = true;
  let grown = true;
  const spreads = { random: [], careful: [] };

  function begin() {
    for (const lane of lanes) {
      lane.start = kmeansStart(points, 2, GROUPS, seed, lane.careful);
      const trace = new KmeansTrace(points, lane.start);
      const last = trace.rounds - 1;
      Object.assign(lane, { end: trace.centers(last), labels: trace.labels(last), spread: trace.spread(last), rounds: trace.rounds });
      trace.free();
    }
    steps.setMax(GROUPS + 1, 0);
    dirty = true;
  }

  function drawLane({ view, start, end, labels, spread, careful, color }) {
    const { step } = steps;
    const ready = step > GROUPS;
    const centers = ready ? end : start.subarray(0, 2 * step);
    view.clear();
    if (ready) for (const cell of cells(kmeansCells(end))) view.polygon(cell, { fill: fade(colors[color], 0.06), stroke: colors.muted, lift: -100 });
    // Each area is the chance to be the next center.
    const chances = careful && step > 0 && step < GROUPS ? kmeansChances(points, centers) : null;
    const radius = chances ? (i) => 0.7 + 42 * Math.sqrt(chances[i]) : () => 2.6;
    dots(view, all, radius, () => (ready ? mix(colors.muted, colors[color], 0.4) : fade(colors.muted, chances ? 0.6 : 0.8)));
    places(centers).forEach((place, i) => centerMark(view, place, colors[color], ready ? String(count(labels, i)) : String(i + 1), { radius: 10 }));
    if (ready) view.text([12, 0, 0], `spread ${digits(spread)}`, { dx: -4, dy: -8, align: "right" });
    view.flush();
  }

  const count = (labels, group) => labels.reduce((sum, v) => sum + (v === group ? 1 : 0), 0);

  function describe() {
    const { step } = steps;
    if (step === 0) return "No center yet. At first, every point has the same chance in both pictures.";
    if (step < GROUPS) return "On the right, the size of a point shows its chance to be the next center. Points close to a center almost never win. On the left, all have the same chance.";
    if (step === GROUPS) return "All twelve centers are there. Now both sides run k-means until nothing moves.";
    const [bad, good] = lanes;
    const factor = Math.max(bad.spread, good.spread) / Math.min(bad.spread, good.spread);
    const end = "The number on each center says how many points it has. A group has 40.";
    return factor < GOOD ? `${end} This time, both ways end equally well.` : `${end} The spread with ${bad.spread > good.spread ? "random points" : "k-means++"} is ${digits(factor)} times as large.`;
  }

  /** Two rows of bars over the same scale: how large is the spread compared with the best one? */
  function drawChart() {
    const best = Math.min(...spreads.random, ...spreads.careful);
    const [low, high, width] = [1, 7, 0.2];
    chart.clear();
    const middle = (chart.height - 34) / 2;
    for (const [row, { id, name, color }] of WAYS.entries()) {
      const bins = new Array(Math.round((high - low) / width)).fill(0);
      for (const v of spreads[id]) bins[Math.min(bins.length - 1, Math.floor((v / best - low) / width + 1e-9))] += 1 / spreads[id].length;
      const [top, bottom] = [row * middle + 18, (row + 1) * middle];
      const plot = new Plot(chart, { x: [low, high], y: [0, 0.6], box: [16, top, -16, bottom] });
      plot.stroke([[plot.left, bottom], [plot.right, bottom]], colors.muted, 1);
      bins.forEach((share, i) => {
        if (!share) return;
        const x = low + i * width;
        plot.bar(x + 0.02, x + width - 0.02, 0, share, colors[color]);
        if (share > 0.03) plot.label(plot.px(x + width / 2), plot.py(share) - 5, `${Math.round(100 * share)}%`, { align: "center", color: colors.muted, light: true });
      });
      label(chart.context, plot.right, top + 4, name, { align: "right" });
      if (row) for (let x = low; x <= high; x++) plot.label(plot.px(x), bottom + 15, x === high ? `${x} or more` : `${x}×`, { align: x === high ? "right" : "center", color: colors.muted, light: true });
    }
    label(chart.context, chart.width / 2, chart.height - 4, "Spread, compared with the best one of all runs", { align: "center", color: colors.muted, light: true });
    const found = (list) => `${Math.round((100 * list.filter((v) => v < GOOD * best).length) / list.length)}%`;
    const average = (list) => digits(list.reduce((a, b) => a + b, 0) / list.length);
    numbers.set({
      runs: spreads.careful.length,
      random: found(spreads.random),
      careful: found(spreads.careful),
      randomAverage: average(spreads.random),
      carefulAverage: average(spreads.careful),
    });
  }

  begin();
  return {
    redraw: () => (dirty = grown = true),
    frame(dt) {
      steps.tick(dt);
      const until = performance.now() + 6;
      while (spreads.careful.length < RUNS && performance.now() < until) {
        for (const { id, careful } of WAYS) spreads[id].push(kmeansSpread(points, GROUPS, spreads[id].length + 1, careful));
        grown = true;
      }
      if (dirty || lanes.some(({ view }) => view.dirty)) {
        for (const lane of lanes) {
          drawLane(lane);
          lane.view.dirty = false;
        }
        say(describe());
      }
      if (grown || chart.dirty) drawChart();
      dirty = grown = chart.dirty = false;
    },
  };
}
