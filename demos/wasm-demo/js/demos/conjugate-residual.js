// Four ways to solve the same equations. On a pass, three of them look for a bottom that is not there.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const SYSTEMS = [["saddle-indefinite", "A pass"], ["spd-stretched", "A stretched bowl"], ["poisson-1d", "A chain"]];
/** In the order of the report. */
const METHODS = [
  ["sd", "Always straight downhill", "s2"],
  ["cg", "Conjugate gradient", "s1"],
  ["pcg", "The same, with each unknown scaled", "muted"],
  ["cr", "Conjugate residual", "s3"],
];
const STEPS = 60;
/** The chart shows errors as powers of ten. */
const [LEAST, MOST] = [-8, 2];
const POWERS = { "-8": "10⁻⁸", "-6": "10⁻⁶", "-4": "10⁻⁴", "-2": "0.01", 0: "1", 2: "100" };

const TEXTS = {
  "saddle-indefinite": "The ground goes up in some directions and down in others. Conjugate gradient soon meets a line without a lowest point and gives up. Straight downhill gets farther and farther away. Only the green one arrives.",
  "spd-stretched": "Here each unknown has its own curvature and nothing else. Scaling makes this bowl round, and one step is enough.",
  "poisson-1d": "Each unknown only pulls on its two neighbors. All curvatures are scaled in the same way, so scaling does not help.",
};

export function mount(root, { linearSolversCompareJson }) {
  const kind = choice(root, "Equations", SYSTEMS, "saddle-indefinite", () => update());
  const view = new View(stage(root, "How wrong the equations still are after each step, for four methods"), { flat: true });
  legend(root, METHODS.map(([, name, color]) => [color, name]));
  const say = caption(root);
  const row = controls(root);
  const size = row.slider("Unknowns", { min: 6, max: 40, step: 2, value: 16 }, () => update());
  row.button("Download the numbers", () => {
    const url = URL.createObjectURL(new Blob([JSON.stringify(report, null, 2)], { type: "application/json" }));
    h("a", { href: url, download: `linear-solvers-${kind.value}.json` }).click();
    URL.revokeObjectURL(url);
  });
  const out = readouts(root, Object.fromEntries(METHODS.map(([id, name]) => [id, name])));
  let report = null;

  function result({ diverged, iters, residuals }) {
    if (diverged) return iters ? `gave up after ${iters}` : "gave up at once";
    if (residuals.at(-1) > 1) return "runs away";
    return residuals.at(-1) < 1e-8 ? `${iters} ${iters === 1 ? "step" : "steps"}` : `more than ${STEPS} steps`;
  }

  function update() {
    report = JSON.parse(linearSolversCompareJson(kind.value, size.value, STEPS));
    out.set(Object.fromEntries(METHODS.map(([id], k) => [id, result(report.traces[k])])));
    say(TEXTS[kind.value]);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const longest = Math.max(8, ...report.traces.map(({ residuals }) => residuals.length - 1));
    const plot = new Plot(view, { x: [0, longest], y: [LEAST, MOST], box: [52, 30, -16, -42] });
    plot.axes({ x: "Steps", y: "How wrong the equations are, compared to the start", ys: Object.keys(POWERS).map(Number), formatY: (v) => POWERS[v] });
    report.traces.forEach(({ residuals, diverged }, k) => {
      const color = colors[METHODS[k][2]];
      const points = residuals.map((v, i) => [i, Math.max(LEAST, Math.log10(Math.max(v, 1e-30)))]);
      plot.clip(() => plot.line(points, color, k === 3 ? 3.5 : 2.5));
      if (points.at(-1)[1] > MOST) return;
      if (!diverged) return plot.dot(points.at(-1), 4.5, color);
      const [x, y] = [plot.px(points.at(-1)[0]), plot.py(points.at(-1)[1])];
      for (const s of [-1, 1]) plot.stroke([[x - 6, y - 6 * s], [x + 6, y + 6 * s]], color, 3);
    });
  }

  update();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
