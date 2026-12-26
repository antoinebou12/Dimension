// A room that gets clean while you watch, with two ways to look for light.

import { View } from "../view.js";
import { choice, controls, h, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { Pixels } from "../pixels.js";

const SIDE = 200;
const BUDGET = 8;
const ENOUGH = 2000;
const NO_LIMIT = 9;
const percent = (v) => `${v > 0 && v < 0.1 ? (100 * v).toFixed(1) : Math.round(100 * v)}%`;

export function mount(root, { PathTracer }) {
  const how = choice(root, "How to find light",
    [["both", "Compare both"], ["chance", "Only random bounces"], ["ask", "Also ask the lamp"]], "both", () => restart());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A room with a lamp, a block, a mirror ball and a glass ball. Noise disappears over time.", "tall");
  const side = h("div");
  split.append(side);
  const numbers = readouts(side, { passes: "Paths per pixel", chance: "Noise, only random", ask: "Noise, asks the lamp" });
  const chart = lineChart(side, { title: "The noise falls with every path", x: "paths per pixel", y: "noise", format: percent, height: 210 });
  const bar = controls(root);
  const bounces = bar.slider("Bounces of light", {
    min: 0, max: NO_LIMIT, value: NO_LIMIT, format: (n) => (n === NO_LIMIT ? "no limit" : String(n)),
  }, () => restart());
  bar.button("Start again", () => restart());

  const view = new View(canvas, { flat: true });
  const picture = new Pixels(SIDE, SIDE);
  let tracer = null;
  let measured = 0;
  let history = [];

  function restart() {
    tracer?.free();
    const limit = bounces.value === NO_LIMIT ? 1000 : bounces.value;
    tracer = new PathTracer(SIDE, limit, how.value === "ask", how.value !== "chance");
    measured = 0;
    history = [];
    numbers.set({ passes: 0, chance: "–", ask: "–" });
    chart.update({ series: [] });
    view.dirty = true;
  }

  function measure(passes) {
    const [left, right, all] = tracer.noise();
    const now = { both: [left, right], chance: [all, null], ask: [null, all] }[how.value];
    numbers.set({
      passes,
      chance: now[0] == null ? "–" : percent(now[0]),
      ask: now[1] == null ? "–" : percent(now[1]),
    });
    // More points would not be visible, and the list would get long.
    if (passes < 4 || passes < 1.12 * (history.at(-1)?.passes ?? 0)) return;
    history.push({ passes, now });
    const series = [["only random", "s2", 0], ["asks lamp", "s1", 1]]
      .filter(([, , k]) => now[k] != null)
      .map(([name, color, k]) => ({ name, color, points: history.map((p) => [p.passes, p.now[k]]) }));
    if (history.length > 1) chart.update({ series });
  }

  function draw() {
    view.clear();
    const { x, y, scale } = picture.rgb(tracer.pixels()).fit(view);
    if (how.value !== "both") return;
    const c = view.context;
    const middle = x + (SIDE / 2) * scale;
    c.fillStyle = "#ffffff";
    c.fillRect(middle - 1, y, 2, SIDE * scale);
    c.font = "600 13px system-ui, sans-serif";
    for (const [text, align, at] of [["only random bounces", "right", middle - 10], ["also asks the lamp", "left", middle + 10]]) {
      c.textAlign = align;
      const width = c.measureText(text).width + 12;
      c.fillStyle = "rgba(0, 0, 0, 0.65)";
      c.fillRect(align === "left" ? at - 6 : at - width + 6, y + SIDE * scale - 30, width, 22);
      c.fillStyle = "#ffffff";
      c.fillText(text, at, y + SIDE * scale - 14);
    }
  }

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      const start = performance.now();
      if (measured < ENOUGH) {
        do tracer.add(500);
        while (performance.now() - start < BUDGET);
        view.dirty = true;
      }
      const passes = tracer.passes();
      if (passes > measured && passes > 1) {
        measured = passes;
        measure(passes);
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
