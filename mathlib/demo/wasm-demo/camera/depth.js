// How the numbers of a depth buffer are shared between near and far.

import { View, colors, draggable, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, controls, legend, readouts, stage } from "../../demos/js/ui.js";
import { RANGES, camera, num, project } from "./scene.js";
import { mulAdd } from "../../demos/js/math.js";

/** So few steps that one can see them. A real depth buffer has 2²⁴ or more. */
const STEPS = 16;
const POINTS = 200;

export function mount(root, lib) {
  const canvas = stage(root, "The depth number for each distance from the camera. It rises steeply behind the near plane and is almost flat far away. Sixteen equal steps of the number lie close together near the camera and far apart at the back.");
  canvas.id = "canvas-camera-depth";
  legend(root, [["s1", "Depth that is stored"], ["muted", "Sixteen equal steps of it"], ["s2", "A surface, drag it"], ["s3", "Half of all numbers are used up to here"]]);
  const row = controls(root);
  const slider = (key, name, format) => {
    const [min, max, step] = RANGES[key];
    return row.slider(name, { min, max, step, value: camera[key], format }, (v) => camera.set({ [key]: v }));
  };
  const near = slider("near", "Near plane", (v) => num(v));
  const far = slider("far", "Far plane", (v) => num(v));
  const out = readouts(root, { half: "Half of the numbers end at", gap: "Smallest gap at the surface, 24 bits", low: "The same with 16 bits" });
  const say = caption(root);

  const view = new View(canvas, { flat: true });
  let surface = 8;
  let plot = null;
  let dirty = true;
  camera.follow(() => {
    near.value = camera.near;
    far.value = camera.far;
    surface = Math.max(camera.near, Math.min(camera.far, surface));
    dirty = true;
  });

  /** The depth of points straight ahead of the camera, from the matrices of the camera itself. */
  function depths(distances) {
    const now = camera.look(lib);
    return project(lib, now.both, distances.map((d) => mulAdd(now.place, now.back, -d))).map((p) => p[2]);
  }

  function draw() {
    const { near: n, far: f } = camera;
    const lens = camera.look(lib).projection;
    view.clear();
    const wide = view.width > 560;
    const p = (plot = new Plot(view, { x: [0, f * 1.02], y: [-1.12, 1.12], box: [wide ? 60 : 30, 30, -16, -40] }));
    p.axes({ x: "Distance from the camera", ys: [-1, 0, 1], formatY: (v) => num(v) });
    if (wide) p.label(p.left, 18, "Depth", { color: colors.muted });
    const half = lib.distanceAt(lens, 0);
    for (let i = 0; i <= STEPS; i++) {
      const z = -1 + (2 * i) / STEPS;
      const d = lib.distanceAt(lens, z);
      p.line([[0, z], [d, z], [d, -1.12]], fade(colors.muted, 0.55), 1);
    }
    p.line([[half, 0], [half, -1.12]], colors.s3, 3);
    p.label(p.px(half) + 8, p.py(-0.94), "half", { color: colors.s3 });
    const distances = Array.from({ length: POINTS + 1 }, (_, i) => n + ((f - n) * i) / POINTS);
    const curve = depths(distances);
    p.line(distances.map((d, i) => [d, curve[i]]), colors.s1, 3);
    const [z] = depths([surface]);
    p.dot([surface, z], 8, colors.s2);
    const share = Math.round((100 * (half - n)) / (f - n));
    const gap = (bits) => lib.depthStep(lens, surface, bits);
    out.set({ half: num(half), gap: small(gap(24)), low: small(gap(16)) });
    if (camera.lens > 0.99) say("The orthographic view from above has no division, so equal steps of the number are equal steps in the world. All surfaces get the same accuracy, and the near plane may be as near as you like.");
    else say(`The first half of all numbers covers only ${share}% of the way from the near to the far plane. ${n < 1
      ? "Such a close near plane wastes most of them right in front of the camera. Two surfaces far away then get the same number and flicker."
      : "Pull the near plane to 0.2 and watch how the steps crowd at the camera."}`);
  }
  const small = (v) => (v < 0.01 ? `1 / ${Math.round(1 / v).toLocaleString("en")}` : num(v, 2));

  draggable(view, () => (plot ? [plot.handle([surface, depths([surface])[0]], (d) => {
    surface = Math.max(camera.near, Math.min(camera.far, d));
    dirty = true;
  }, 60)] : []));
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
