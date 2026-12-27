// Why the area follows the load: the heights of all peaks with the plate in between, and the area over
// the load for the rough surface, for the theory and for one smooth ball.

import { sheet } from "../flat.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, h, legend, readouts } from "../ui.js";
import { colors, fade, mix } from "../view.js";

/** The largest load in millionths of a newton. */
const MOST = 2000;
const POINTS = 40;
/** Height of a bar in micrometers, and the ends of the picture. */
const PART = 0.1;
const HIGH = 2.4;
const VISIBLE = 40_000;

export function mount(root, { RoughGrowth }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "pair" }, left, right));
  const heights = sheet(left, "Bars that show how many peaks have which height, cut by the plate");
  const chart = sheet(right, "The area that touches over the load, for three surfaces");
  legend(root, [["s2", "Rough rubber"], ["muted", "Theory, dashed"], ["s1", "One smooth ball"]]);
  const say = caption(root);
  const row = controls(root);
  const load = row.slider("Load", { min: 20, max: MOST / 2, step: 10, value: 200, format: (v) => `${(v / 1000).toFixed(2)} mN` }, () => {
    moving = false;
    dirty = true;
  });
  const spread = row.slider("Roughness", { min: 0, max: 0.8, step: 0.05, value: 0.5, format: (v) => `${v.toFixed(2)} µm` }, () => start());
  const out = readouts(root, {
    rough: "Twice the load, rough rubber",
    theory: "Twice the load, theory",
    ball: "Twice the load, smooth ball",
  });

  let growth = null;
  let curves = [];
  let peaks = [];
  let moving = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let time = 0;
  let dirty = true;

  function start() {
    growth?.free();
    growth = new RoughGrowth(spread.value, MOST);
    // More points at the start, where the curve of the ball is steep.
    const loads = Array.from({ length: POINTS + 1 }, (_, i) => MOST * (i / POINTS) ** 2);
    curves = loads.map((v) => [v, ...growth.areas(v)]);
    peaks = Array.from(growth.peakHeights());
    dirty = true;
  }

  function drawHeights(plate, touching) {
    heights.clear();
    const bars = Array.from({ length: Math.round((2 * HIGH) / PART) }, (_, i) => {
      const low = -HIGH + i * PART;
      return { low, count: peaks.filter((v) => v >= low && v < low + PART).length };
    });
    const most = Math.max(...bars.map((bar) => bar.count));
    const plot = new Plot(heights, { x: [0, 1.12 * most], y: [-HIGH, HIGH], box: [44, 26, -12, -38] });
    plot.axes({ x: "Number of peaks", y: "Height in µm" });
    // The plate, and everything above it, which it presses down.
    plot.bar(0, 1.12 * most, plate, HIGH, fade(colors.s1, 0.12));
    for (const { low, count } of bars) {
      if (!count) continue;
      const cut = Math.min(low + PART, Math.max(low, plate));
      if (cut > low) plot.bar(0, count, low + 0.01, cut, mix(colors.shape, colors.stage, 0.1));
      if (cut < low + PART) plot.bar(0, count, cut, low + PART - 0.01, colors.s2);
    }
    if (spread.value > 0) {
      const bell = Array.from({ length: 97 }, (_, i) => -HIGH + (i * HIGH) / 48);
      plot.clip(() => plot.line(bell.map((v) => [growth.expected(v, PART), v]), colors.muted, 1.5, [5, 4]));
    }
    plot.line([[0, plate], [1.12 * most, plate]], colors.s1, 2);
    const above = plot.py(plate) - plot.top > 44;
    plot.label(plot.right - 6, plot.py(plate) + (above ? -9 : 18), `${touching} of ${peaks.length} touch`, { align: "right" });
  }

  function drawChart(areas) {
    chart.clear();
    const share = (area) => (100 * area) / VISIBLE;
    const top = share(Math.max(...curves.at(-1).slice(1)));
    const plot = new Plot(chart, { x: [0, MOST / 1000], y: [0, 1.12 * top], box: [44, 26, -14, -38] });
    plot.axes({ x: "Load in mN", y: "Share of the visible area in %" });
    const line = (k) => curves.map((point) => [point[0] / 1000, share(point[k])]);
    plot.line(line(3), colors.s1, 2);
    plot.line(line(1), colors.s2, 2.5);
    plot.line(line(2), colors.muted, 1.5, [5, 4]);
    // The load of the slider, and twice as much.
    for (const [v, [rough, , ball]] of areas) {
      plot.line([[v / 1000, 0], [v / 1000, share(Math.max(rough, ball))]], fade(colors.ink, 0.35), 1);
      plot.dot([v / 1000, share(ball)], 5, colors.s1);
      plot.dot([v / 1000, share(rough)], 5, colors.s2);
    }
    const [a, b] = areas.map(([v]) => plot.px(v / 1000));
    if (b - a > 60) {
      plot.label(a, plot.bottom - 6, "load", { align: "center", light: true, color: colors.muted });
      plot.label(b, plot.bottom - 6, "twice", { align: b > plot.right - 20 ? "right" : "center", light: true, color: colors.muted });
    }
  }

  function draw() {
    const [once, twice] = [load.value, 2 * load.value].map((v) => [v, growth.areas(v)]);
    const [plate, touching] = growth.plate(load.value);
    drawHeights(plate, touching);
    drawChart([once, twice]);
    const factor = (k) => `${(twice[1][k] / once[1][k]).toFixed(2)} × area`;
    out.set({ rough: factor(0), theory: factor(1), ball: factor(2) });
    say(spread.value > 0
      ? `The smooth ball has a radius of ${digits(growth.ballRadius, 2)} µm, so that both touch with the same area at ${MOST / 1000} mN.`
      : "All peaks have the same height now, so all of them touch at once. The rubber then behaves like the smooth ball, although it has 400 peaks.");
    dirty = false;
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (moving) {
        // Up to the largest load once, and back to the start.
        time += dt;
        load.value = 200 + 400 * (1 - Math.cos((2 * Math.PI * Math.min(time, 7)) / 7));
        moving = time < 7;
        dirty = true;
      }
      if (dirty || heights.dirty || chart.dirty) {
        heights.dirty = chart.dirty = false;
        draw();
      }
    },
  };
}
