// Five methods with the same steps on a thin foil that follows a lamp at once.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const WAYS = [
  ["euler", "Explicit Euler", "bad", [6, 5]],
  ["rk4", "Runge-Kutta 4", "bad", [2, 5]],
  ["bdf1", "BDF1", "s2", []],
  ["trapezoid", "Trapezoid rule", "s3", []],
  ["bdf2", "BDF2", "s1", []],
];
const [END, START] = [8, 0.3];
const [LEAST, MOST] = [0, 1.4];
const kelvin = (t) => `${Math.round(1000 * t)} K`;

export function mount(root, { foilPath }) {
  const view = new View(stage(root, "The temperature of the foil with five methods, and the exact one", "wide"), { flat: true });
  legend(root, [["muted", "Exact"], ["bad", "Explicit methods (dashed)"], ["s2", "BDF1"], ["s3", "Trapezoid rule"], ["s1", "BDF2"]]);
  const say = caption(root);
  const bar = controls(root);
  const length = bar.slider("Length of a step", { min: 2, max: 60, value: 25, format: (v) => `${(v / 100).toFixed(2)} s` }, () => update());
  const thick = bar.slider("Thickness of the foil", { min: 1, max: 40, value: 2, format: (v) => `${v} µm` }, () => update());
  const numbers = readouts(root, Object.fromEntries(WAYS.map(([key, name]) => [key, `Error: ${name}`])));
  let [paths, exact] = [{}, []];

  function update() {
    const step = length.value / 100;
    const count = Math.floor(END / step + 1e-9);
    // Ten points between two steps for the smooth curve.
    exact = foilPath(thick.value, START, "exact", step / 10, 10 * count);
    const shown = {};
    for (const [key] of WAYS) {
      const path = foilPath(thick.value, START, key, step, count);
      paths[key] = Array.from(path, (y, i) => [i * step, y]);
      // The first second is the jump at the start, which no method with such steps can follow.
      const errors = paths[key].map(([t, y], i) => (t < 1 ? 0 : Math.abs(y - exact[10 * i])));
      const worst = Math.max(...errors.map((e) => (Number.isFinite(e) ? e : Infinity)));
      shown[key] = worst > 5 ? "explodes" : `${(1000 * worst).toFixed(1)} K`;
    }
    numbers.set(shown);
    const wild = [shown.euler, shown.rk4].filter((x) => x === "explodes").length;
    say(wild === 2
      ? "Both explicit methods explode, although the foil only follows the lamp. The implicit ones stay calm. BDF2 is the closest one, and the trapezoid rule still rings from the jump at the start."
      : wild === 1
        ? "Runge-Kutta can take a bit longer steps than Euler. With a thinner foil, it explodes as well."
        : "With a thick foil or short steps, all methods work, and Runge-Kutta 4 is the best one. The equation is not stiff any more.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [0, END], y: [LEAST, MOST], box: [54, 14, -12, -36] });
    plot.axes({ x: "Seconds", formatY: kelvin });
    plot.clip(() => {
      const step = length.value / 1000;
      plot.line(Array.from(exact, (y, i) => [i * step, y]), fade(colors.muted, 0.8), 5);
      for (const [key, , color, dash] of WAYS) {
        const points = paths[key].filter(([, y]) => Number.isFinite(y)).map(([t, y]) => [t, Math.max(-9, Math.min(9, y))]);
        plot.line(points, colors[color], key === "bdf2" ? 3 : 2, dash);
        if (points.length < 45 && !dash.length) for (const p of points) plot.dot(p, 3, colors[color], { ring: false });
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
