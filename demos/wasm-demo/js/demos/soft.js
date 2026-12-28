// One implicit step of a soft beam, solved by VBD, XPBD and the neural optimizer.

import { View, colors } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";
import { vectors } from "../math.js";
import { POSES, SOFT_SOLVERS, STIFFNESS, enlarge, enlargeSlider, stiffnessSlider } from "../soft.js";

const MOST = 24;

export function mount(root, { SoftLab }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = SOFT_SOLVERS.map((solver) => {
    const cell = h("div", { class: "panel" }, h("h3", {}, h("i", { class: "key", style: `background: var(--${solver.color})` }), solver.name));
    row.append(cell);
    return {
      solver,
      view: new View(stage(cell, `The beam during the iterations of ${solver.name}`, "low"), { fit: [1.05, 0.72], target: [0.05, 0.1, 0], yaw: 0.45, pitch: 0.25 }),
      numbers: readouts(cell, { left: "Force left", time: "Per iteration" }),
    };
  });
  const steps = player(root, { label: "Iteration", interval: 0.35, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const pose = bar.select("Start", POSES, "bend", () => solve());
  const stiffness = stiffnessSlider(bar, () => solve());
  const larger = enlargeSlider(bar, () => show());
  const chart = lineChart(root, { title: "Force left after each iteration, compared with the start", x: "Iteration", y: "Residual (start = 1)", log: true });
  let surface = null;

  function solve() {
    for (const lane of lanes) {
      const lab = new SoftLab(lane.solver.id, STIFFNESS[stiffness.value], 1 / 60, pose.value);
      surface ??= lab.surface();
      const start = lab.residual();
      lane.poses = [vectors(lab.positions())];
      lane.points = [[0, 1]];
      let spent = 0;
      for (let k = 1; k <= MOST; k++) {
        const from = performance.now();
        lab.iterate(1);
        spent += performance.now() - from;
        lane.poses.push(vectors(lab.positions()));
        lane.points.push([k, lab.residual() / start]);
      }
      // Browsers round their clocks, so measure a longer run for a steady number.
      const from = performance.now();
      lab.iterate(40);
      lane.time = (spent + performance.now() - from) / (MOST + 40);
      lab.free();
    }
    steps.setMax(MOST, steps.step);
  }

  function show() {
    if (!lanes[0].poses) return;
    const k = steps.step;
    chart.update({ marker: k, series: lanes.map((l) => ({ name: l.solver.name, color: l.solver.color, points: l.points })) });
    for (const { view, poses, points, solver, numbers, time } of lanes) {
      const pose = enlarge(poses[0], poses[k], larger.value);
      view.clear();
      const edge = [0, 1, 2].flatMap((z) => [0, 1, 2].map((y) => pose[7 * (3 * z + y)]));
      edge.forEach((p) => view.dot(p, 3.5, colors.ink, { lift: 5 }));
      view.mesh(pose, surface, colors[solver.color]);
      view.flush();
      numbers.set({ left: `${digits(100 * points[k][1], 2)} %`, time: `${digits(time, 2)} ms` });
    }
    say(k === 0
      ? "All three start from this pose. The dots on the left end are fixed."
      : k < 4
        ? "The first iterations remove the violent local forces. The large bend is still there, because news travels only from neighbor to neighbor."
        : "Now the large, slow bend is what remains. It needs the most iterations, and it is where the solvers differ.");
  }

  solve();
  return {
    redraw: show,
    frame(dt) {
      steps.tick(dt);
      if (lanes.some((l) => l.view.dirty)) show();
      lanes.forEach((l) => (l.view.dirty = false));
    },
  };
}
