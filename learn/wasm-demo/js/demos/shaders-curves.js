// Curves of one-line formulas, and the strip of brightness that a shader makes of them.

import { colors } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, readouts } from "../ui.js";
import { field, sheet } from "../flat.js";

/** Name, formula, what it is good for, and the ranges of a and b. */
const FORMULAS = [
  ["step", "step(a, x)", "A hard edge at a: 0 before it, and 1 after it."],
  ["smoothstep", "smoothstep(a, b, x)", "A soft edge from a to b. It starts and ends flat, so nobody sees where it begins."],
  ["mix", "mix(a, b, x)", "A straight way from a to b. With two colors instead of two numbers, it blends them."],
  ["pow", "pow(x, 4.0 * a)", "Bends the way from 0 to 1. A large exponent waits and then hurries."],
  ["sin", "0.5 + 0.5 * sin(6.28 * x / a)", "Goes up and down forever. The factor and the 0.5 bring −1 to 1 into the range of a brightness."],
  ["fract", "fract(x / a)", "Keeps only the part after the point, so the same ramp starts again and again. All patterns begin here."],
  ["bump", "smoothstep(a, 0.5, x) * smoothstep(1.0 - a, 0.5, x)", "Two soft edges multiplied make a bump. This is how a shader draws a line."],
  ["stairs", "floor(x / a) * a", "Rounds down to steps. Pictures with few colors use it."],
];

export function mount(root, { shaderCurve }) {
  const [LOW, HIGH] = [-0.25, 1.25];
  const pick = choice(root, "Formula", FORMULAS.map(([name]) => [name, name === "bump" || name === "stairs" ? name[0].toUpperCase() + name.slice(1) : name]), "smoothstep", (name) => load(name));
  const view = sheet(root, "The curve of the formula, and below it the brightness for each x");
  const say = caption(root);
  const numbers = readouts(root, { at0: "At x = 0", half: "At x = 0.5", at1: "At x = 1" });
  const bar = controls(root);
  const formula = field(bar, "y =", { value: "", max: 90, size: 44, onInput: () => solve() });
  const a = bar.slider("a", { min: 0.05, max: 0.95, step: 0.01, value: 0.25, format: (v) => digits(v, 2) }, () => solve());
  const b = bar.slider("b", { min: 0.05, max: 0.95, step: 0.01, value: 0.75, format: (v) => digits(v, 2) }, () => solve());
  let values = new Float32Array(0);
  let dirty = true;

  function load(name) {
    formula.value = FORMULAS.find(([n]) => n === name)[1];
    solve();
  }

  function solve() {
    const known = FORMULAS.find(([, text]) => text === formula.value);
    const run = (low, high, count) => shaderCurve(formula.value, a.value, b.value, low, high, count);
    try {
      values = run(LOW, HIGH, 601);
      const three = run(0, 1, 3);
      const show = (v) => (Number.isFinite(v) ? digits(v, 3) : "no number");
      numbers.set({ at0: show(three[0]), half: show(three[1]), at1: show(three[2]) });
      say(known?.[2] ?? "Your own formula. It can use x, a, b and all functions of the shader language.");
      root.removeAttribute("data-problem");
    } catch (error) {
      root.dataset.problem = "yes";
      say(`This formula does not work yet: ${error}`);
    }
    dirty = true;
  }

  function draw() {
    view.clear();
    const strip = 34;
    const plot = new Plot(view, { x: [LOW, HIGH], y: [-0.25, 1.25], box: [44, 26, -14, -(strip + 52)] });
    plot.axes({ x: "x", y: "y" });
    const c = view.context;
    c.save();
    c.beginPath();
    c.rect(plot.left, plot.top, plot.right - plot.left, plot.bottom - plot.top);
    c.clip();
    const points = Array.from(values, (v, i) => [plot.px(LOW + ((HIGH - LOW) * i) / 600), plot.py(Math.min(9, Math.max(-9, v)))]);
    // A jump gets no line, because the function has no values in between.
    let part = [];
    points.forEach((p, i) => {
      if (!Number.isFinite(values[i])) part = part.length ? (plot.stroke(part, colors.s2, 3), []) : part;
      else if (part.length && Math.abs(values[i] - values[i - 1]) > 0.2) {
        plot.stroke(part, colors.s2, 3);
        part = [p];
      } else part.push(p);
    });
    if (part.length > 1) plot.stroke(part, colors.s2, 3);
    c.restore();
    const top = plot.bottom + 44;
    values.forEach((v, i) => {
      const g = Math.round(255 * Math.min(1, Math.max(0, v || 0)));
      const [x0, x1] = [plot.px(LOW + ((HIGH - LOW) * i) / 601), plot.px(LOW + ((HIGH - LOW) * (i + 1)) / 601)];
      c.fillStyle = `rgb(${g} ${g} ${g})`;
      c.fillRect(x0, top, x1 - x0 + 0.6, strip);
    });
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.strokeRect(plot.left, top, plot.right - plot.left, strip);
  }

  load("smoothstep");
  return {
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
    redraw: () => (dirty = true),
  };
}
