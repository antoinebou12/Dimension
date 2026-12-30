// Four solvers for the same Poisson equation, with what is still wrong in their answers. In 3D, the
// error is a landscape that has to become flat.

import { Ground, MovingBlock } from "../ground.js";
import { caption, controls, digits, h, legend, player, readouts } from "../ui.js";
import { lineChart } from "../chart.js";
import { Pixels } from "../pixels.js";
import { blueToRed } from "../fields.js";

const SOLVERS = [
  ["jacobi", "Jacobi", "s2", 1],
  ["relaxed", "Over-relaxation", "s3", 1],
  ["conjugate", "Conjugate gradients", "s1", 1],
  ["multigrid", "Multigrid", "ink", 7],
];
const WORK = 210;
const GOOD = 1e-6;
/** An error that gets the full color. At the start, a few places are a bit worse. */
const STRONGEST = 1.5;

export function mount(root, { PoissonRace }) {
  const row = h("div", { class: "quad" });
  root.append(row);
  // One cycle of multigrid counts as 7 passes over the grid, and one step of the others as one.
  let leader = null;
  const lanes = SOLVERS.map(([id, name, color, cost]) => {
    const cell = h("div", {}, h("h3", {}, name));
    row.append(cell);
    const view = new Ground(cell, `Error of the solver: ${name}`, { className: "square", tall: 0.8, yaw: 0.5, pitch: 0.85, leader });
    leader ??= view;
    return { id, name, color, cost, view, numbers: readouts(cell, { [`${id}-error`]: "Error" }) };
  });
  legend(root, [["low", "Too high"], ["high", "Too low"]]);
  const steps = player(root, { label: "Passes over the grid", interval: 0.05, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const bits = bar.slider("Points on a side", { min: 4, max: 7, value: 6, format: (b) => 2 ** b + 1 }, () => build());
  const push = bar.slider("Overshoot of over-relaxation", { min: 1, max: 1.98, step: 0.01, value: 1.91, format: (w) => w.toFixed(2) }, () => run([lanes[1]]));
  const own = bar.toggle("Make small errors visible", false, () => (dirty = true));
  bar.button("Best overshoot", () => {
    push.value = race.bestOvershoot;
    run([lanes[1]]);
  });
  const chart = lineChart(root, { title: "Error of each solver", x: "Passes over the grid", y: "Error", log: true, height: 260 });

  const curves = {};
  let race = null;
  let done = 0;
  let pixels = null;
  let dirty = true;

  function build() {
    race?.free();
    race = new PoissonRace(bits.value);
    pixels = new Pixels(race.side, race.side);
    for (const lane of lanes) {
      lane.block = new MovingBlock([-1, -1, 1, 1], race.side, race.side);
      lane.view.setShape(String(race.side), () => lane.block);
    }
    push.value = race.bestOvershoot;
    run();
  }

  /** Moves all solvers that finish a step within this pass. */
  function pass() {
    done += 1;
    for (const { id, cost } of lanes) if (done % cost === 0) race.advance(id, push.value);
  }

  /** Runs the race once for the chart. If only the overshoot is new, the other curves are the same. */
  function run(changed = lanes) {
    race.restart();
    for (const { id, cost } of changed) {
      const points = [[0, race.error(id)]];
      // A curve ends when its answer is good enough.
      for (let work = cost; work <= WORK && points.at(-1)[1] > GOOD; work += cost) {
        race.advance(id, push.value);
        points.push([work, race.error(id)]);
      }
      curves[id] = points;
    }
    chart.update({ series: lanes.map(({ id, name, color }) => ({ name: { relaxed: "Relaxed", conjugate: "Conjugate" }[id] ?? name, color, points: curves[id] })) });
    race.restart();
    done = 0;
    steps.setMax(WORK);
    dirty = true;
  }

  function draw() {
    if (steps.step < done) {
      race.restart();
      done = 0;
    }
    while (done < steps.step) pass();
    const table = blueToRed();
    for (const { id, view, numbers, block } of lanes) {
      const error = race.error(id);
      view.clear();
      const strongest = own.checked ? Math.max(1e-13, 1.4 * error) : STRONGEST;
      if (view.solid) {
        block.set(race.heights(id, strongest));
        view.drawShape(table);
      } else pixels.rgba(race.picture(id, strongest, table)).draw(view.context, 0, 0, view.width, view.height, { smooth: false });
      view.flush();
      view.dirty = false;
      numbers.set({ [`${id}-error`]: error < 1e-12 ? "0" : `${digits(100 * error, 2)}%` });
    }
    say(done === 0
      ? "All four start with zero everywhere, so the error is the whole answer: one large hollow, small ripples and noise."
      : done < 40
        ? "Jacobi already lost the noise, but the large hollow hardly moves. Each pass moves information by only one point."
        : "Multigrid solves the large hollow on a coarse grid, where it is small. So all parts of the error fall at the same speed.");
    chart.update({ marker: steps.step });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || lanes.some(({ view }) => view.dirty)) draw();
      dirty = false;
    },
  };
}
