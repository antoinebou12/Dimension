// The same hole with grains of different sizes: how much comes out, and what it costs.

import { View, colors, fade, mix } from "../view.js";
import { controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot, label } from "../plot.js";
import { Pacer, drawGrains, drawWalls } from "../grains.js";

const LEVEL = 0.26;
/** Square centimeters in a square meter. */
const CM2 = 1e4;
/** The pile that the costs are for: as large as the picture, and as deep as it is wide. */
const [AREA, DEPTH] = [0.3 * LEVEL, 0.3];

export function mount(root, { GrainSilo, grainFlowRuns, grainFlowLaw, grainFlow, grainWork }) {
  const [WIDTH, TOP] = GrainSilo.size();
  const [factor, border] = grainFlowLaw();
  const flat = grainFlowRuns();
  const runs = Array.from({ length: flat.length / 3 }, (_, i) => flat.slice(3 * i, 3 * i + 3));
  const law = (hole, grain) => CM2 * grainFlow(factor, border, hole, grain);
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A silo with a hole in its floor. Grains fall out, and come back in at the top.", "tall");
  const bar = controls(left);
  const size = bar.slider("Width of a grain", { min: 8, max: 20, step: 1, value: 14, format: (v) => `${v} mm` }, () => restart());
  const hole = bar.select("Width of the hole", [["0.06", "6 cm"], ["0.08", "8 cm"], ["0.1", "10 cm"]], "0.08", () => restart());
  bar.button("Start again", () => restart());
  const numbers = readouts(left, { flow: "Flow now", law: "Flow of the formula", grains: "Grains", steps: "Steps for each second", speed: "Speed of the simulation" });
  right.append(h("h3", {}, "How much comes out"));
  const chart = new View(stage(right, "Flow against the width of a grain, from runs of the same code and from the formula"), { flat: true });
  legend(right, [["s1", "Run that was made before, 12 s long"], ["s2", "The silo now"], ["muted", "Formula"]]);
  right.append(h("h3", {}, "How much work it is"));
  const cost = new View(stage(right, "Work for a second of simulation against the width of a grain", "low"), { flat: true });
  const view = new View(canvas, { flat: true, target: [0, 0.165, 0], fit: [0.17, 0.235] });
  let pacer = null;
  let silo = null;
  let shown = 0;

  function restart() {
    silo?.free();
    silo = new GrainSilo(size.value / 1000, Number(hole.value), LEVEL, 1);
    pacer = new Pacer(1 / 960, 8);
    shown = 0;
    numbers.set({
      law: `${Math.round(law(Number(hole.value), size.value / 1000))} cm²/s`,
      grains: silo.grains().length / 4,
      steps: Math.round(silo.steps),
      flow: "–",
    });
    view.dirty = chart.dirty = cost.dirty = true;
  }

  /** The mean of the last seconds, without the first one, in which the flow begins. */
  const flow = () => (silo.clock < 2 ? null : CM2 * silo.flow(Math.min(10, silo.clock - 1)));

  function draw() {
    view.clear();
    drawGrains(view, silo.grains(), () => colors.shape);
    const [w, o] = [0.5 * WIDTH, 0.5 * Number(hole.value)];
    drawWalls(view, [[[-w, TOP], [-w, 0]], [[-w, 0], [-o, 0]], [[o, 0], [w, 0]], [[w, 0], [w, TOP]]]);
  }

  function drawChart() {
    chart.clear();
    const most = 1100;
    const plot = new Plot(chart, { x: [0, 22], y: [0, most], box: [48, 24, -14, -38] });
    plot.axes({ x: "Width of a grain (mm)", y: "Flow (cm²/s)", xs: [0, 5, 10, 15, 20] });
    const mine = Number(hole.value);
    for (const wide of [0.06, 0.08, 0.1]) {
      const now = wide === mine;
      const points = Array.from({ length: 45 }, (_, i) => [0.5 * i, law(wide, 0.0005 * i)]).filter(([, f]) => f <= most);
      plot.line(points, now ? colors.muted : fade(colors.muted, 0.45), now ? 2 : 1.3, [6, 4]);
      for (const [w, grain, f] of runs) if (Math.abs(w - wide) < 1e-6) plot.dot([1000 * grain, CM2 * f], now ? 5.5 : 4, now ? colors.s1 : mix(colors.s1, colors.stage, 0.55));
      label(chart.context, plot.px(4.2) + 5, plot.py(law(wide, 0.0042)) - 5, `${100 * wide} cm hole`, { color: now ? colors.ink : colors.muted, light: !now });
    }
    const f = flow();
    if (f != null) plot.dot([size.value, Math.min(most, f)], 7, colors.s2);
  }

  function drawCost() {
    cost.clear();
    const at = (mm) => {
      const [n2, s2, n3, s3] = grainWork(mm / 1000, AREA, DEPTH);
      return [n2 * s2, n3 * s3].map(Math.log10);
    };
    const plot = new Plot(cost, { x: [1, 20], y: [5, 13], box: [48, 24, -14, -38], log: true });
    plot.axes({
      x: "Width of a grain (mm)", y: "Moves of a grain in a second", xs: [1, 2, 5, 10, 20], ys: [6, 8, 10, 12],
      formatY: (v) => `10${[...String(v)].map((d) => "⁰¹²³⁴⁵⁶⁷⁸⁹"[d]).join("")}`,
    });
    const all = [1, 2, 5, 10, 20].map((mm) => [mm, ...at(mm)]);
    plot.line(all.map(([mm, a]) => [mm, a]), colors.s1, 2.5);
    plot.line(all.map(([mm, , b]) => [mm, b]), colors.s3, 2.5);
    label(cost.context, plot.px(1.15), plot.py(7.1), "one layer, 1/d³", { color: colors.s1 });
    label(cost.context, plot.px(2.2), plot.py(at(2.2)[1]) - 8, "full box, 1/d⁴", { color: colors.s3 });
    plot.dot([size.value, at(size.value)[0]], 7, colors.s2);
  }

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      const done = pacer.run(dt, (time) => silo.advance(time));
      if (done || view.dirty) draw();
      // A few new numbers per second are enough.
      if (silo.clock - shown > 0.25 || chart.dirty || view.dirty) {
        shown = silo.clock;
        const f = flow();
        numbers.set({
          flow: silo.blocked ? "Blocked" : f == null ? "–" : `${Math.round(f)} cm²/s`,
          speed: `${Math.round(100 * pacer.speed)} % of real time`,
        });
        drawChart();
      }
      if (cost.dirty || view.dirty) drawCost();
      view.dirty = chart.dirty = cost.dirty = false;
    },
  };
}
