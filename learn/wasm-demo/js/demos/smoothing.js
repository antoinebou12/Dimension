// A duck full of bumps, smoothed step by step with one of three methods.

import { View, colors } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, player, stage } from "../ui.js";
import { DUCK_VIEW, percent, split, unpack } from "../mesh.js";

const METHODS = [["uniform", "Plain average"], ["cotangent", "Cotangent weights"], ["implicit", "Implicit"]];
const STEPS = 12;

export function mount(root, { duck, addNoise, roughness }) {
  const method = choice(root, "Method", METHODS, "uniform", () => show());
  const { left, right } = split(root);
  const view = new View(stage(left, "A duck with a bumpy surface that becomes smooth"), DUCK_VIEW);
  const pick = (i) => ((method.value = METHODS[i][0]), show());
  const bumps = barChart(right, { title: "Bumps: angle between two neighbors", format: (v) => `${v.toFixed(1)}°`, onSelect: pick });
  const volume = barChart(right, { title: "Volume left", format: percent, onSelect: pick });
  const bar = controls(right);
  const noise = bar.slider("Bumps at the start", { min: 0, max: 0.06, step: 0.005, value: 0.03, format: (v) => `${Math.round(1000 * v)} mm` }, () => build());
  const size = bar.slider("Step size", { min: 0.1, max: 4, step: 0.1, value: 0.5, format: (v) => v.toFixed(1) }, () => build());
  const steps = player(left, { label: "Step", interval: 0.25, onChange: () => show() });
  const say = caption(left);

  const even = duck(24).remesh(0.1, 6);
  let runs = {}; // for each method, the mesh after every step
  let dirty = true;

  function build() {
    runs = {};
    const bumpy = addNoise(even, noise.value);
    for (const [name] of METHODS) {
      let mesh = bumpy.moved([0, 0, 0]);
      runs[name] = [];
      for (let i = 0; i <= STEPS; i++) {
        const next = i < STEPS ? mesh.smooth(name, size.value, 1) : null;
        const bumps = roughness(mesh);
        const state = { bumps, ...unpack(mesh) };
        // Far away from the duck, or not a number any more.
        state.burst = !state.points.every((p) => p.every((v) => Math.abs(v) < 2.5));
        runs[name].push(state);
        mesh = next;
      }
    }
    bumpy.free();
    steps.setMax(STEPS);
    show();
  }

  /** The current step, or the last one before the shape exploded. */
  function lastVisible() {
    let i = steps.step;
    while (i > 0 && runs[method.value][i].burst) i--;
    return i;
  }

  function show() {
    const i = steps.step;
    const rows = (value) => METHODS.map(([id, name]) => ({ name, value: runs[id][i].burst ? NaN : value(runs[id]), empty: "exploded", active: id === method.value }));
    bumps.update(rows((run) => run[i].bumps));
    volume.update(rows((run) => run[i].volume / run[0].volume));
    say(i === 0
      ? "The start: every point is a little off, as after a 3D scan."
      : runs[method.value][i].burst || runs[method.value][i].bumps > runs[method.value][0].bumps + 1
      ? `The step is too large: every point jumps past the middle of its neighbors, and further each time.${runs[method.value][i].burst ? ` You see step ${lastVisible()}, before the points left the picture.` : ""} Try the implicit method with the same step size.`
      : {
          uniform: "Every point moves toward the middle of its neighbors. The bumps are gone after a few steps, but the duck shrinks with every one.",
          cotangent: "Neighbors count more if the triangles next to them are wide. Points now move only in or out, and never slide along the surface.",
          implicit: "One step solves for the points after the step. It costs more, but stays calm however large the step is.",
        }[method.value]);
    dirty = true;
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !view.dirty) return;
      const { points, triangles } = runs[method.value][lastVisible()];
      view.clear();
      view.mesh(points, triangles, colors.s1);
      view.flush();
      dirty = view.dirty = false;
    },
  };
}
