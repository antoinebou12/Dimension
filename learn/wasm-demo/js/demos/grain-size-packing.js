// A box that is filled with two sizes of grains: how much space is left between them?

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot, label } from "../plot.js";
import { Pacer, drawGrains, drawWalls } from "../grains.js";

const LARGE = 0.012;
const WIDTH = 0.24;
const RATIOS = [["2", "2 times"], ["3.5", "3.5 times"], ["5", "5 times"]];

export function mount(root, { GrainMixture, grainDensityRuns, grainBestDensity }) {
  const flat = grainDensityRuns();
  const runs = Array.from({ length: flat.length / 3 }, (_, i) => flat.slice(3 * i, 3 * i + 3));
  const alone = runs.find(([, share]) => share === 0)[2];
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A box that fills with large and small grains. A frame shows where the density is measured.");
  const say = caption(left);
  const bar = controls(right);
  const share = bar.slider("Share of the small grains", { min: 0, max: 60, step: 5, value: 25, format: (v) => `${v} %` }, () => restart());
  const ratio = bar.select("The large ones are larger by", RATIOS, "5", () => restart());
  bar.button("Start again", () => restart());
  const numbers = readouts(right, { density: "Covered area", grains: "Grains" });
  right.append(h("h3", {}, "How dense is each mixture?"));
  const chart = new View(stage(right, "Density against the share of small grains, for three sizes and for endlessly small grains"), { flat: true });
  legend(right, [["s1", "Runs that were made before, mean of 5"], ["s2", "This box"]]);
  const view = new View(canvas, { flat: true, target: [0, 0.075, 0], fit: [0.13, 0.095] });
  let pacer = null;
  let box = null;
  let density = 0;

  function restart() {
    box?.free();
    box = new GrainMixture(LARGE, Number(ratio.value), share.value / 100, 1);
    pacer = new Pacer(1 / 960, 8);
    numbers.set({ grains: box.grains().length / 4, density: "–" });
    say("The grains fall into the box. Then a few taps help them to find better places.");
    view.dirty = chart.dirty = true;
  }

  function draw() {
    view.clear();
    const grains = box.grains();
    drawGrains(view, grains, (i) => (grains[4 * i + 2] > 0.8 * LARGE && Number(ratio.value) > 1 ? colors.shape : mix(colors.s1, colors.stage, 0.35)));
    const [x0, y0, x1, y1] = box.window();
    view.polygon([[x0, y0, 0], [x1, y0, 0], [x1, y1, 0], [x0, y1, 0]], { stroke: colors.s2, width: 2 });
    view.flush();
    const w = 0.5 * WIDTH;
    drawWalls(view, [[[-w, 0.2], [-w, 0]], [[-w, 0], [w, 0]], [[w, 0], [w, 0.2]]]);
  }

  function drawChart() {
    chart.clear();
    const [low, high] = [0.84, 1];
    const plot = new Plot(chart, { x: [0, 100], y: [low, high], box: [48, 24, -14, -38] });
    plot.axes({ x: "Share of the small grains (%)", y: "Covered area", xs: [0, 25, 50, 75, 100], ys: [0.85, 0.9, 0.95, 1], formatY: (v) => `${Math.round(100 * v)} %` });
    const ideal = Array.from({ length: 101 }, (_, i) => [i, grainBestDensity(alone, i / 100)]);
    plot.line(ideal, colors.muted, 1.5, [6, 4]);
    label(chart.context, plot.px(24), plot.py(0.985), "endlessly small", { color: colors.muted, light: true });
    for (const [name] of RATIOS) {
      const now = name === ratio.value;
      const mine = runs.filter(([r]) => r === Number(name)).map(([, s, d]) => [100 * s, d]);
      const color = now ? colors.s1 : fade(colors.s1, 0.4);
      plot.line(mine, color, now ? 2.5 : 1.5);
      if (now) for (const p of mine) plot.dot(p, 4.5, colors.s1);
    }
    if (box.done) plot.dot([share.value, density], 7, colors.s2);
  }

  restart();
  return {
    redraw: () => (view.dirty = chart.dirty = true),
    frame(dt) {
      const busy = !box.done;
      if (busy) pacer.run(dt, (time) => box.advance(time));
      if (busy && box.done) {
        density = box.density;
        numbers.set({ density: `${digits(100 * density, 3)} %` });
        say("Everything is at rest. The frame leaves out the border, because next to a straight wall the gaps are always larger.");
        chart.dirty = true;
      }
      if (busy || view.dirty) draw();
      if (chart.dirty) drawChart();
      view.dirty = chart.dirty = false;
    },
  };
}
