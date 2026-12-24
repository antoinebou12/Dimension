// Three beams in motion, each with its own solver. Pulling one pulls all of them.

import { Beams, drawBeam } from "../beam.js";
import { Stopwatch, caption, controls, digits, h, readouts, stage } from "../ui.js";
import { View, colors } from "../view.js";
import { SOFT_SOLVERS } from "../soft.js";

const STIFFNESS = [1e5, 2e5, 4e5, 1e6];

export function mount(root, { SoftLab }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const beams = new Beams(SoftLab, SOFT_SOLVERS.map((s) => s.id), { substeps: 2, iterations: 8 });
  const lanes = SOFT_SOLVERS.map((solver, i) => {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${solver.color})` }), solver.name));
    row.append(cell);
    const view = new View(stage(cell, `A beam that swings, solved with ${solver.name}. You can pull it.`, "low"), { fit: [0.95, 0.85], target: [0, -0.12, 0], yaw: 0.5, pitch: 0.2 });
    beams.grabbable(view, i);
    return { solver, view, watch: new Stopwatch(), numbers: readouts(cell, { height: "Free end", time: "Time per step" }) };
  });
  const say = caption(root);
  say("Pull a beam with the pointer. The other two get the same pull, so you can compare them.");
  const bar = controls(root);
  const stiffness = bar.slider("Stiffness", { min: 0, max: STIFFNESS.length - 1, value: 1, format: (i) => `${digits(STIFFNESS[i] / 1000)} kPa` }, () => restart());
  bar.button("Shake them", () => beams.shake());
  bar.button("Start again", () => restart());

  function restart() {
    beams.restart(STIFFNESS[stiffness.value]);
    lanes.forEach((lane) => (lane.watch.value = 0));
  }

  restart();
  return {
    frame(dt) {
      beams.advance(dt, (run, i) => lanes[i].watch.run(run));
      lanes.forEach(({ solver, view, watch, numbers }, i) => {
        const points = beams.points[i];
        view.clear();
        drawBeam(view, points, beams.surface, colors[solver.color], { wall: colors.shape, edge: colors.stage });
        if (beams.held) view.dot(points[beams.held.vertex], 6, colors.ink, { lift: 5 });
        view.flush();
        numbers.set({ height: `${Math.round(1000 * points[34][1])} mm`, time: `${digits(watch.value, 2)} ms` });
      });
    },
  };
}
