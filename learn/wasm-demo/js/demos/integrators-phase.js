// A cloud of pendulums in phase space. Its area must not change, but some methods do not know that.

import { View, colors, fade } from "../view.js";
import { controls, h, legend, player, readouts, stage } from "../ui.js";

const METHODS = [["euler", "Explicit Euler"], ["symplectic", "Symplectic Euler"], ["rk4", "Runge-Kutta 4"]];
/** Time that the player goes through, in units of √(length / gravity). */
const TIME = 24;

export function mount(root, { PendulumCloud, pendulumSpeed }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = METHODS.map(([id, name]) => {
    const cell = h("div", {}, h("h3", {}, name));
    row.append(cell);
    const view = new View(stage(cell, `Angle and speed of many pendulums, with the method: ${name}`, "low"), { flat: true, fit: [Math.PI, 2.6] });
    const numbers = readouts(cell, { [`${id}-area`]: "Area of the cloud" });
    return { id, view, numbers, clouds: [], areas: [] };
  });
  legend(root, [["s1", "Cloud of pendulums"], ["s2", "One of them"], ["muted", "Paths of equal energy"]]);
  const steps = player(root, { label: "Step", interval: 0.07, onChange: () => (dirty = true) });
  const bar = controls(root);
  const step = bar.slider("Length of a step", { min: 0.05, max: 1, step: 0.05, value: 0.3, format: (x) => x.toFixed(2) }, () => build());
  const size = bar.slider("Size of the cloud", { min: 0.1, max: 0.8, step: 0.1, value: 0.4, format: (x) => x.toFixed(1) }, () => build());

  let dirty = true;

  // Angle to the right and speed upwards. With an energy of more than 1, a pendulum turns over.
  const paths = [-0.8, -0.4, 0, 0.4, 0.8, 0.999, 1.6, 2.4].flatMap((energy) => {
    const turn = Array.from({ length: 121 }, (_, i) => i / 60 - 1);
    if (energy > 1) return [1, -1].map((side) => turn.map((t) => [2 * Math.PI * t, side * pendulumSpeed(2 * Math.PI * t, energy), 0]));
    const widest = Math.acos(-energy);
    return [turn.map((t) => {
      const angle = widest * Math.sin(Math.PI * t);
      return [angle, Math.sign(Math.cos(Math.PI * t)) * pendulumSpeed(angle, energy), 0];
    })];
  });

  function build() {
    const count = Math.round(TIME / step.value);
    for (const lane of lanes) {
      const cloud = new PendulumCloud(lane.id, step.value, 1.1, 0, size.value);
      lane.clouds = [cloud.states()];
      lane.areas = [cloud.area()];
      for (let i = 0; i < count; i++) {
        cloud.advance();
        lane.clouds.push(cloud.states());
        lane.areas.push(cloud.area());
      }
      cloud.free();
    }
    steps.setMax(count);
    dirty = true;
  }

  function draw({ id, view, numbers, clouds, areas }) {
    const now = Math.min(steps.step, clouds.length - 1);
    const flat = clouds[now];
    view.clear();
    for (const path of paths) view.path(path, fade(colors.muted, 0.35), 1, { lift: -3 });
    view.line([-9, 0, 0], [9, 0, 0], colors.line, 1, { lift: -4 });
    view.line([0, -9, 0], [0, 9, 0], colors.line, 1, { lift: -4 });
    const points = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);
    view.polygon(points, { fill: fade(colors.s1, 0.45), stroke: colors.s1, width: 1.5, lift: 1 });
    view.dot(points[0], 4, colors.s2, { lift: 3 });
    view.text([-Math.PI, 0, 0], "angle", { dx: 6, dy: -6, color: colors.muted });
    view.text([0, 2.6, 0], "speed", { dx: 6, dy: 14, color: colors.muted });
    view.flush();
    const part = (100 * areas[now]) / areas[0];
    numbers.set({ [`${id}-area`]: part > 1000 ? `${(part / 100).toFixed(0)} times` : `${part.toFixed(1)}%` });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      lanes.forEach(draw);
      lanes.forEach(({ view }) => (view.dirty = false));
      dirty = false;
    },
  };
}
