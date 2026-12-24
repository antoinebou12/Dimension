// Isotropic remeshing, one pass at a time.

import { View, colors, mix } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, legend, player, readouts, stage } from "../ui.js";
import { clamp } from "../math.js";
import { DUCK_VIEW, count, percent, split, unpack } from "../mesh.js";

const BINS = ["0–10°", "10–20°", "20–30°", "30–40°", "40–50°", "50–60°"];

export function mount(root, { TriMesh, Remesher, duck, edgeLengths, smallestAngles }) {
  const MODELS = {
    duck: () => duck(24),
    box: () => TriMesh.cuboid([1, 0.62, 0.7]).subtract(TriMesh.cylinder(0.42, 2, 40)).moved([0, 0.32, 0]),
  };
  const model = choice(root, "Model", [["duck", "Duck"], ["box", "Box with a hole"]], "duck", () => (steps.restart(), build()));
  const { left, right } = split(root);
  const view = new View(stage(left, "A mesh whose triangles become even"), { ...DUCK_VIEW, pitch: 0.4 });
  legend(left, [["s2", "Thin triangle"], ["s1", "Even triangle"]]);
  const steps = player(left, { label: "Pass", interval: 0.4, onChange: () => show() });
  const say = caption(left);
  const angles = barChart(right, { title: "Smallest angle of each triangle", format: percent });
  const bar = controls(right);
  const target = bar.slider("Wanted edge length", { min: 0.07, max: 0.25, step: 0.01, value: 0.1, format: (v) => v.toFixed(2) }, () => build());
  const numbers = readouts(right, { triangles: "Triangles", edge: "Average edge", thin: "Thin triangles" });
  let states = [];
  let dirty = true;

  function look(mesh, text) {
    const lengths = edgeLengths(mesh);
    states.push({ text, angles: smallestAngles(mesh), edge: lengths.reduce((s, l) => s + l, 0) / lengths.length, ...unpack(mesh) });
  }

  function build() {
    states = [];
    const start = MODELS[model.value]();
    const work = new Remesher(start, target.value);
    const rounds = work.halvings + 5;
    look(start, model.value === "duck"
      ? "The start: marching cubes made these triangles. Many are thin, and their size is random."
      : "The start: cutting a hole leaves long, thin triangles.");
    for (let i = 0; i < rounds; i++) {
      const split = work.split();
      look(work.mesh(), `Split: ${count(split)} edges were too long and got a new point in the middle, each one once.`);
      const collapsed = work.collapse();
      look(work.mesh(), `Collapse: ${count(collapsed)} edges were too short, so their two ends became one point.`);
      const flipped = work.flip();
      look(work.mesh(), `Flip: ${count(flipped)} edges now connect the other two corners, so that every point has about six neighbors.`);
      work.relax();
      look(work.mesh(), "Relax: every point moves to the middle of its neighbors and then back onto the original surface.");
    }
    work.free();
    steps.setMax(states.length - 1);
  }

  function show() {
    const now = states[steps.step];
    const bins = BINS.map(() => 0);
    for (const a of now.angles) bins[Math.min(5, Math.floor(a / 10))]++;
    angles.update(BINS.map((name, i) => ({ name, value: bins[i] / now.angles.length, color: i < 3 ? "s2" : "s1" })));
    numbers.set({
      triangles: count(now.angles.length),
      edge: now.edge.toFixed(2),
      thin: percent((bins[0] + bins[1] + bins[2]) / now.angles.length),
    });
    say(now.text);
    dirty = true;
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !view.dirty) return;
      const now = states[steps.step];
      view.clear();
      view.mesh(now.points, now.triangles, colors.s1, {
        colorOf: (i) => mix(colors.s2, colors.s1, clamp((now.angles[i] - 15) / 25, 0, 1)),
      });
      view.flush();
      dirty = view.dirty = false;
    },
  };
}
