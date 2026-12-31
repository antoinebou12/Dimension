// The same scene, solved three ways at the same time.

import { View, WorldPainter, colors, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { Stopwatch, caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { SCENES, SOLVERS } from "../scenes.js";

const MEASURES = {
  overlap: { title: "Deepest overlap", unit: "Overlap (mm)", of: (w, wasm) => 1000 * wasm.overlap(w) },
  joint: { title: "Widest gap in a joint", unit: "Gap (mm)", of: (w, wasm) => 1000 * wasm.jointError(w) },
  energy: { title: "Energy that is left", unit: "Share (%)", of: (w, _, start) => (100 * (w.kineticEnergy + w.potentialEnergy - start.floor)) / (start.energy - start.floor) },
};
const SECONDS = 10;

export function mount(root, wasm) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([k, s]) => [k, s.name]), "heavy", () => rebuild());
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = SOLVERS.map((solver) => {
    const cell = h("div", { class: "panel" }, h("h3", {}, h("i", { class: "key", style: `background: var(--${solver.color})` }), solver.name));
    row.append(cell);
    return {
      solver,
      view: new View(stage(cell, `The scene solved with ${solver.name}`, "low"), { yaw: 0.45, pitch: 0.18 }),
      numbers: readouts(cell, { value: "Now", time: "Time per step" }),
      watch: new Stopwatch(),
      points: [],
    };
  });
  const say = caption(root);
  const bar = controls(root);
  const slow = bar.select("Speed", [["1", "Normal"], ["0.25", "Slow motion"], ["0", "Paused"]], "1");
  bar.button("Start again", () => rebuild());
  const chartRoot = h("div");
  root.append(chartRoot);
  let chart = null;
  let time = 0;

  function rebuild() {
    const s = SCENES[scene.value];
    const measure = MEASURES[s.measure];
    time = 0;
    for (const lane of lanes) {
      lane.world?.free();
      lane.world = new wasm.PhysicsWorld();
      s.build(lane.world);
      lane.world.solver = lane.solver.id;
      // Joints one after the other, as the contacts.
      lane.world.jointSolver = "pgs";
      lane.world.setSleeping(false);
      const color = lane.solver.color;
      lane.painter = new WorldPainter(lane.world, { colorOf: () => colors[color] });
      const { shapes } = lane.painter;
      const base = lane.painter;
      base.colorOf = (i) => (i === 0 ? colors.shape : i % 2 ? colors[color] : mix(colors[color], colors.stage, 0.3) + (shapes ? "" : ""));
      Object.assign(lane.view, { fit: s.fit, target: s.target });
      lane.view.resize();
      lane.points = [];
      lane.watch.value = 0;
      const energy = lane.world.kineticEnergy + lane.world.potentialEnergy;
      lane.start = { energy, floor: lowest(lane.world) };
    }
    say(s.note);
    chartRoot.replaceChildren();
    chart = lineChart(chartRoot, { title: `${measure.title} over time`, x: "Seconds", y: measure.unit, height: 230 });
    sample();
  }

  /** Energy of the chain when it hangs straight down at rest. */
  function lowest(world) {
    if (scene.value !== "swing") return 0;
    const hanging = new wasm.PhysicsWorld();
    SCENES.swing.build(hanging);
    const t = hanging.transforms();
    const [x0, y0] = [t[0], t[1]];
    for (let i = 1; i < hanging.bodyCount; i++) hanging.setPosition(i, [x0, y0 - (t[7 * i] - x0), 0]);
    const energy = hanging.potentialEnergy;
    hanging.free();
    return energy + 0 * world.bodyCount;
  }

  function sample() {
    const { of } = MEASURES[SCENES[scene.value].measure];
    for (const lane of lanes) {
      const value = of(lane.world, wasm, lane.start);
      lane.points.push([Number(time.toFixed(2)), value]);
      const energy = SCENES[scene.value].measure === "energy";
      lane.numbers.set({ value: energy ? `${digits(value)} %` : `${digits(value, 2)} mm`, time: `${digits(lane.watch.value, 2)} ms` });
    }
    chart.update({ series: lanes.map((l) => ({ name: l.solver.name, color: l.solver.color, points: l.points })) });
  }

  rebuild();
  let owed = 0;
  let sampled = 0;
  return {
    frame(dt) {
      owed = Math.min(owed + dt * Number(slow.value), 4 / 60);
      while (owed >= 1 / 60) {
        owed -= 1 / 60;
        time += 1 / 60;
        for (const lane of lanes) lane.watch.run(() => lane.world.step(1 / 60));
        if (time <= SECONDS && time - sampled >= 0.1 - 1e-6) sample();
        else if (time < sampled) sampled = 0;
        if (Math.abs(time - lanes[0].points.at(-1)[0]) < 0.01) sampled = time;
      }
      for (const { view, painter } of lanes) {
        view.clear();
        if (painter.shapes[0] === 0) view.floor(4);
        painter.draw(view, { sleeping: false });
        view.flush();
      }
    },
  };
}
