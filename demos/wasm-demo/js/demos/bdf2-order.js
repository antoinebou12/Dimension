// The measured error of five methods against the length of the step, on logarithmic scales.

import { View, colors } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const WAYS = [["euler", "Explicit Euler", "bad"], ["bdf1", "BDF1", "s2"], ["trapezoid", "Trapezoid rule", "s3"], ["bdf2", "BDF2", "s1"], ["rk4", "Runge-Kutta 4", "ink"]];
/** Numbers of steps for two seconds. */
const COUNTS = Uint32Array.from({ length: 11 }, (_, i) => Math.round(8 * 2 ** (i / 1.25)));
/** Errors in kelvins that the picture shows, as powers of ten. Smaller ones are only rounding. */
const [LEAST, MOST] = [-8, 3];
const tens = (e) => `10${[...String(e)].map((c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[c])).join("")} K`;

export function mount(root, { foilErrors, fittedOrder }) {
  const view = new View(stage(root, "The error after two seconds for steps of different lengths. Each method gives a straight line, and its slope is the order."), { flat: true });
  legend(root, WAYS.map(([, name, color]) => [color, name]));
  const say = caption(root);
  const bar = controls(root);
  const thick = bar.slider("Thickness of the foil", { min: 1, max: 40, value: 20, format: (v) => `${v} µm` }, () => update());
  const numbers = readouts(root, Object.fromEntries(WAYS.map(([key, name]) => [key, `Slope: ${name}`])));
  const steps = Array.from(COUNTS, (n) => 2 / n);
  let lines = {};

  function update() {
    const shown = {};
    for (const [key] of WAYS) {
      const errors = foilErrors(thick.value, key, COUNTS);
      const all = steps.map((step, i) => [step, errors[i]]);
      // Runs that exploded, and errors that are only rounding, say nothing about the order.
      const good = all.filter(([, e]) => Number.isFinite(e) && e < 200 && e > 1e-7).slice(-6);
      lines[key] = all.filter(([, e]) => Number.isFinite(e) && e > 0).map(([step, e]) => [step, Math.log10(e)]);
      shown[key] = good.length > 2 ? fittedOrder(Float64Array.from(good, (p) => p[0]), Float64Array.from(good, (p) => p[1])).toFixed(2) : "–";
    }
    numbers.set(shown);
    say(thick.value < 8
      ? "For a thin foil, the red and the dark line shoot up as soon as the steps are too long. No line of an implicit method does that."
      : "Half the step gives half the error for a slope of 1, a quarter for 2, and a sixteenth for 4. The first step of BDF2 with BDF1 does not change its slope, because it happens only once.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [steps.at(-1) * 0.9, steps[0] * 1.1], y: [LEAST, MOST], box: [62, 22, -14, -38], log: true });
    plot.axes({ x: "Length of a step in seconds", y: "Error after 2 seconds", xs: [0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2].filter((v) => v > steps.at(-1)), formatX: String, ys: [-8, -6, -4, -2, 0, 2], formatY: tens });
    plot.clip(() => {
      for (const [key, , color] of WAYS) {
        plot.line(lines[key], colors[color], key === "bdf2" ? 3 : 2);
        for (const p of lines[key]) plot.dot(p, 4, colors[color]);
      }
    });
    view.flush();
  }

  update();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
