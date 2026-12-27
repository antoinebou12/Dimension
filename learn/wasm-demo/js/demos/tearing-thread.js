// One thread that is pulled, let go, pulled further, and breaks. A chart shows its force.

import { View, colors } from "../view.js";
import { caption, controls, digits, player, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";

const COMPLIANCE = 3e-4;
/** Steps of the program for each part: pull, let go, pull further, let go, pull until it breaks. */
const PART = 24;
const percent = (x) => `${digits(100 * x, 3)} %`;

export function mount(root, { threadForces }) {
  const canvas = stage(root, "A thread between two hands, with a mark at its new length and at its length without a force", "low");
  const run = player(root, { label: "Moment", interval: 0.05, onChange: () => show() });
  const bar = controls(root);
  const yields = bar.slider("Yields at a stretch of", { min: 1, max: 40, value: 10, format: (v) => `${v} %` }, () => build());
  const hardening = bar.slider("Gets stronger while it yields", { min: 0, max: 1, step: 0.05, value: 0.15 }, () => build());
  const breaks = bar.slider("Breaks at a stretch of", { min: 5, max: 150, value: 80, format: (v) => `${v} %` }, () => build());
  const numbers = readouts(root, { stretch: "Stretch", force: "Force", permanent: "Permanent stretch" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Force of the thread", x: "Stretch in percent", y: "Force in newtons" });
  const view = new View(canvas, { flat: true, target: [1, 0, 0], fit: [1.35, 0.42] });
  let program = [];
  let forces = [];

  function build() {
    const material = [COMPLIANCE, yields.value / 100, hardening.value, breaks.value / 100];
    const permanent = (stretch) => threadForces(new Float32Array([stretch]), ...material)[1];
    // Without a force, the thread is as long as its permanent stretch says.
    const [first, second, last] = [0.35, 0.7, 1.02].map((part) => (part * breaks.value) / 100);
    program = [0];
    let from = 0;
    for (const to of [first, permanent(first), second, permanent(second), last]) {
      for (let i = 1; i <= PART; i++) program.push(from + ((to - from) * i) / PART);
      from = to;
    }
    forces = threadForces(new Float32Array(program), ...material);
    run.setMax(program.length - 1);
    show();
  }

  function show() {
    const i = run.step;
    const [force, permanent] = [forces[2 * i], forces[2 * i + 1]];
    const points = Array.from({ length: i + 1 }, (_, k) => [100 * program[k], forces[2 * k]]).filter((p) => Number.isFinite(p[1]));
    const whole = program.map((s, k) => [100 * s, forces[2 * k]]).filter((p) => Number.isFinite(p[1]));
    chart.update({
      series: [
        { name: "Whole experiment", color: "muted", points: whole, quiet: true },
        { name: "So far", color: "s1", points },
      ],
      marker: 100 * program[i],
    });
    numbers.set({ stretch: percent(program[i]), force: Number.isFinite(force) ? `${digits(force, 3)} N` : "broken", permanent: percent(permanent) });
    const pulls = i === 0 || program[i] > program[i - 1];
    say(!Number.isFinite(force) ? "The thread is broken. In the cloth, a particle splits at this moment."
      : pulls && program[i] - permanent <= yields.value / 100 - 1e-6 ? "The force grows with the stretch, as in a spring. Up to the yield point, the thread stays as long as it was."
      : pulls ? "Beyond the yield point the thread flows. A part of the stretch becomes permanent, and the force hardly grows."
      : "Now the hands let go. The force falls to zero before the thread is back at its new length.");
    view.dirty = true;
  }

  build();
  return {
    redraw() {
      view.clear();
      const i = run.step;
      const [length, rest] = [1 + program[i], 1 + forces[2 * i + 1]];
      const isBroken = !Number.isFinite(forces[2 * i]);
      const mark = (x, name, color, side) => {
        view.line([x, -0.2, 0], [x, 0.2, 0], color, 1.5, { dash: [4, 4] });
        view.text([x, 0.27 * side, 0], name, { color, align: "center", dx: 0, dy: side > 0 ? -2 : 10 });
      };
      mark(1, "new", colors.muted, 1);
      if (rest > 1.005) mark(rest, "without a force", colors.s2, -1);
      if (isBroken) {
        view.line([0, 0, 0], [0.45 * rest, -0.02, 0], colors.s1, 4);
        view.line([length - 0.45 * rest, -0.02, 0], [length, 0, 0], colors.s1, 4);
      } else {
        view.line([0, 0, 0], [length, 0, 0], colors.s1, 4 / Math.sqrt(length));
      }
      view.dot([0, 0, 0], 8, colors.shape);
      view.dot([length, 0, 0], 8, colors.shape);
      view.flush();
    },
    frame(dt) {
      run.tick(dt);
      if (view.dirty) this.redraw();
      view.dirty = false;
    },
  };
}
