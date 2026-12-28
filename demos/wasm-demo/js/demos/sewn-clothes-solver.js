// The system of equations of one step, solved in three ways. Colors show where the error still is.

import { View, colors, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin } from "../cloth-skin.js";

const ROUNDS = 180;
const PARTICLES = 900;
const SOLVERS = [
  { name: "One by one", short: "One by one", color: "s2" },
  { name: "Conjugate gradients", short: "Gradients", color: "s3" },
  { name: "With blocks", short: "With blocks", color: "s1" },
];
const LOADS = {
  fall: "Gravity, after the last seam",
  pull: "A hand pulls at the hem",
};

export function mount(root, { GarmentLab }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = SOLVERS.map((solver) => {
    const cell = h("div", { class: "panel" }, h("h3", {}, h("i", { class: "key", style: `background: var(--${solver.color})` }), solver.name));
    row.append(cell);
    const view = new View(stage(cell, `Error on the garment with ${solver.name}`, "low"), { target: [0, 0.84, 0], fit: [0.42, 0.33], yaw: 0.5, pitch: 0.12 });
    return { solver, view, solids: new Solids(view), numbers: readouts(cell, { error: "Average error" }), skin: null, averages: [] };
  });
  const steps = player(root, { label: "Round", interval: 0.12, onChange: () => (dirty = true) });
  legend(root, [["seq-0", "Right"], ["seq-1", "Still wrong"]]);
  const say = caption(root);
  const bar = controls(root);
  const load = bar.select("What happens in this step", Object.entries(LOADS), "fall", () => prepare());
  const facts = readouts(root, { particles: "Particles", size: "Numbers in the full matrix", entries: "Not zero", build: "Time to make the matrix" });
  const chartRoot = h("div");
  root.append(chartRoot);
  const chart = lineChart(chartRoot, { title: "Average distance to the right places", x: "Round", y: "Error (mm)", log: true });
  let errors = null;
  let biggest = 1;
  let dirty = true;

  function prepare() {
    const lab = new GarmentLab("skirt", new Float64Array([0.76, 0.45, 0.5, 0, 15]), PARTICLES);
    lab.setWork(5, 8);
    lab.sew();
    for (let i = 0; i < 400 && !lab.sewn; i++) lab.step();
    if (load.value === "pull") {
      for (let i = 0; i < 60; i++) lab.step();
      // The particle that is the farthest to the front and low.
      const p = lab.positions();
      let best = 0;
      for (let i = 0; i < p.length / 3; i++) if (p[3 * i + 2] - 2 * p[3 * i + 1] > p[3 * best + 2] - 2 * p[3 * best + 1]) best = i;
      lab.grab(best, p[3 * best] + 0.1, p[3 * best + 1] + 0.1, p[3 * best + 2] + 0.3);
    }
    errors?.free();
    errors = lab.compareSolvers(ROUNDS);
    const positions = lab.positions();
    const triangles = lab.triangles();
    lanes.forEach((lane, i) => {
      if (lane.skin) lane.solids.free(lane.skin);
      lane.skin = new ClothSkin(triangles, positions);
      lane.averages = Array.from(errors.averages(i), (e) => 1000 * e);
    });
    biggest = Math.max(...errors.places(0, 0));
    const count = positions.length / 3;
    let time = Infinity;
    for (let k = 0; k < 5; k++) {
      const start = performance.now();
      lab.rebuildMatrix();
      time = Math.min(time, performance.now() - start);
    }
    facts.set({ particles: count, size: (count * count).toLocaleString("en"), entries: lab.entries.toLocaleString("en"), build: `${digits(time, 2)} ms` });
    lab.free();
    say(load.value === "fall"
      ? "This is the first step in which the garment has a weight. Each particle has to learn that the form holds the waist. Watch where the cloth is still wrong."
      : "A hand pulls at one place of the hem. Watch how far the news has come in each round.");
    chart.update({ series: lanes.map(({ solver, averages }) => ({ name: solver.short, color: solver.color, points: averages.map((e, k) => [k, e]) })) });
    steps.setMax(ROUNDS, Math.min(10, ROUNDS));
    dirty = true;
  }

  function draw() {
    const k = steps.step;
    lanes.forEach(({ view, solids, skin, averages, numbers }, i) => {
      const places = errors.places(i, k);
      // The root makes small errors visible.
      skin.move(skin.positions, places.map((e) => Math.min(1, Math.sqrt(e / biggest))));
      view.clear();
      solids.draw([{ mesh: skin, color: mix(colors["seq-0"], colors.stage, 0.2), core: colors["seq-1"] }]);
      view.flush();
      numbers.set({ error: `${digits(averages[Math.min(k, averages.length - 1)], 2)} mm` });
    });
  }

  prepare();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || lanes.some((l) => l.view.dirty)) draw();
      dirty = false;
      lanes.forEach((l) => (l.view.dirty = false));
    },
  };
}
