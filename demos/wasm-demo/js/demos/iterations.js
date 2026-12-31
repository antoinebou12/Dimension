// Error against the number of iterations, and the same work spent on substeps instead.

import { View, WorldPainter, colors, mix } from "../view.js";
import { barChart, lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, player, stage } from "../ui.js";
import { SCENES, SOLVERS } from "../scenes.js";

const MOST = 20;
const PASSES = 16;

export function mount(root, wasm) {
  const scene = choice(root, "Scene", [["load", SCENES.load.name], ["heavy", SCENES.heavy.name], ["pyramid", SCENES.pyramid.name]], "load", () => measure());
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = SOLVERS.map((solver) => {
    const cell = h("div", { class: "panel" }, h("h3", {}, h("i", { class: "key", style: `background: var(--${solver.color})` }), solver.name));
    row.append(cell);
    return { solver, view: new View(stage(cell, `Result of ${solver.name} after this many iterations`, "low"), { yaw: 0.3, pitch: 0.15 }) };
  });
  const steps = player(root, { label: "Iterations", interval: 0.35, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const substeps = bar.slider("Substeps", { min: 1, max: 8, value: 1 }, () => measure());
  const charts = h("div", { class: "pair" });
  root.append(charts);
  const [left, right] = [charts.appendChild(h("div")), charts.appendChild(h("div"))];
  const curve = lineChart(left, { title: "Error after one second", x: "Iterations per substep", y: "Error (mm)", log: true });
  const bars = SOLVERS.map((solver) => barChart(right, { title: `${solver.name}: ${PASSES} passes per step, split up`, format: (v) => `${digits(v, 2)} mm` }));
  let ready = false;

  /** Runs one second and returns the world and its largest error in the last tenth. */
  function run(solver, sub, iterations) {
    const spec = SCENES[scene.value];
    const world = new wasm.PhysicsWorld();
    spec.build(world);
    world.solver = solver;
    // Joints one after the other, as the contacts.
    world.jointSolver = "pgs";
    world.setSleeping(false);
    world.substeps = sub;
    world.iterations = iterations;
    let error = 0;
    for (let i = 0; i < 60; i++) {
      world.step(1 / 60);
      if (i >= 54) error = Math.max(error, spec.measure === "joint" ? wasm.jointError(world) : wasm.overlap(world));
    }
    return { world, error: 1000 * error };
  }

  function measure() {
    const spec = SCENES[scene.value];
    for (const lane of lanes) {
      lane.runs?.forEach((r) => r.world.free());
      lane.runs = [];
      for (let k = 1; k <= MOST; k++) lane.runs.push(run(lane.solver.id, substeps.value, k));
      Object.assign(lane.view, { fit: spec.fit, target: spec.target });
      lane.view.resize();
    }
    lanes.forEach((lane, i) => {
      const rows = [];
      for (let sub = 1; sub <= PASSES; sub *= 2) {
        const { world, error } = run(lane.solver.id, sub, PASSES / sub);
        world.free();
        rows.push({ name: `${sub} × ${PASSES / sub}`, value: error, color: lane.solver.color });
      }
      bars[i].update(rows);
    });
    ready = true;
    steps.setMax(MOST, Math.min(Math.max(1, steps.step || 4), MOST));
  }

  function show() {
    if (!ready) return;
    const k = Math.max(1, steps.step);
    curve.update({
      marker: k,
      series: lanes.map((l) => ({ name: l.solver.name, color: l.solver.color, points: l.runs.map((r, i) => [i + 1, r.error]) })),
    });
    for (const { view, runs, solver } of lanes) {
      const painter = new WorldPainter(runs[k - 1].world, {
        colorOf: (i) => (i === 0 ? colors.shape : i % 2 ? colors[solver.color] : mix(colors[solver.color], colors.stage, 0.3)),
      });
      view.clear();
      if (painter.shapes[0] === 0) view.floor(4);
      painter.draw(view, { sleeping: false });
      view.flush();
    }
    const at = lanes.map((l) => `${l.solver.name} ${digits(l.runs[k - 1].error, 2)} mm`).join(", ");
    say(`One second after the start, with ${k} iteration${k === 1 ? "" : "s"} in each of ${substeps.value} substep${substeps.value === 1 ? "" : "s"}. Error: ${at}. The bars read “substeps × iterations”.`);
  }

  measure();
  return {
    redraw: show,
    frame(dt) {
      steps.tick(dt);
      if (lanes.some((l) => l.view.dirty)) show();
      lanes.forEach((l) => (l.view.dirty = false));
    },
  };
}
