// The projection turns the frustum into a cube. A slider goes from one to the other.

import { View, colors, fade } from "../../demos/js/view.js";
import { caption, controls, legend, stage } from "../../demos/js/ui.js";
import { camera, drawSides, project, shape } from "./scene.js";

/** Half of an edge of the cube, in the unit of the scene. */
const HALF = 3;
/** Seconds from the frustum to the cube. */
const DURATION = 3.5;
const SLICES = 7;

export function mount(root, lib) {
  const canvas = stage(root, "The frustum with the objects inside of it. A slider squeezes it into a cube, and near objects get larger than far ones.", "squeeze");
  canvas.id = "canvas-camera-squeeze";
  const row = controls(root);
  const button = row.button("Squeeze", () => {
    direction = amount.value < 0.5 ? 1 : -1;
  });
  const amount = row.slider("From the world to the cube", { min: 0, max: 1, step: 0.01, value: 0, format: (v) => `${Math.round(100 * v)}%` }, () => {
    direction = 0;
    dirty = true;
  });
  row.button("Look from the side", () => aim(camera.around - 62, 20));
  row.button("Look along the camera", () => aim(camera.around, camera.height));
  legend(root, [["s1", "The two blue boxes are equally large in the world"], ["s2", "Near plane"], ["muted", "Slices with equal distances in the world"]]);
  const say = caption(root);

  const view = new View(canvas, { yaw: 0, pitch: 0.35 });
  let direction = 0;
  let turning = null;
  let dirty = true;
  const angles = (around, height) => [(around * Math.PI) / 180, (height * Math.PI) / 180];
  [view.yaw, view.pitch] = angles(camera.around - 62, 20);
  camera.follow(() => (dirty = true));

  /** Turns the view with a smooth motion. */
  function aim(around, height) {
    const [yaw, pitch] = angles(around, height);
    // The short way around.
    const way = ((yaw - view.yaw + 3 * Math.PI) % (2 * Math.PI)) - Math.PI;
    turning = { yaw: view.yaw + way, pitch };
  }

  function sentence(t) {
    const front = Math.abs(((view.yaw - (camera.around * Math.PI) / 180 + 3 * Math.PI) % (2 * Math.PI)) - Math.PI) < 0.05 && Math.abs(view.pitch - (camera.height * Math.PI) / 180) < 0.05;
    if (camera.lens > 0.99) {
      if (t < 0.01) return "This is the orthographic view from above. The part of the world that it sees is a box already.";
      return "An orthographic view only stretches its box. Both blue boxes stay equally large, and the gray slices stay equally far apart.";
    }
    if (front && t > 0.99) return "From the front, the cube is the picture of the camera. Only its shape is still a square. Now one may simply leave out the depth: all the perspective is already in the positions.";
    if (front && t < 0.01) return "This drawing has no perspective of its own, so both blue boxes look equally large. Squeeze, and watch them.";
    if (t < 0.01) return "This is the part of the world that the camera sees. The near plane is small and the far plane is large.";
    if (t > 0.99) return "Now the near plane is as large as the far plane. Things near the camera were stretched and things far away were shrunk. The gray slices show that the far part of the world is pressed together at the back.";
    return "Halfway. All straight lines stay straight, but parallel edges do not stay parallel.";
  }

  function draw() {
    const now = camera.look(lib);
    view.target = now.middle;
    // Both ends of the way have to fit in, so that the scale stays while the slider moves.
    const cube = lib.squeezeMatrix(now.view, now.projection, 1, HALF);
    const ends = [...now.nearPlane, ...now.farPlane];
    const places = [...ends, ...project(lib, cube, ends)].map((p) => view.toView(p));
    cube.free();
    view.fit = [0, 1].map((axis) => 1.06 * Math.max(...places.map((p) => Math.abs(p[axis]))));
    view.resize();
    // Without a perspective of its own, or one could not tell where a size comes from.
    view.far = 1e5;
    view.clear();

    const matrix = lib.squeezeMatrix(now.view, now.projection, amount.value, HALF);
    const move = (points) => project(lib, matrix, points).map((p) => p.slice(0, 3));
    const [nearPlane, farPlane] = [move(now.nearPlane), move(now.farPlane)];
    if (now.floor.length > 2) shape(view, move(now.floor), { fill: fade(colors.s1, 0.12), depth: -5e3 });
    drawSides(view, nearPlane, farPlane, colors.s1);
    for (let i = 1; i < SLICES; i++) {
      const part = i / SLICES;
      const slice = now.nearPlane.map((p, k) => p.map((v, axis) => v + (now.farPlane[k][axis] - v) * part));
      shape(view, move(slice), { stroke: fade(colors.muted, 0.6), width: 1, dash: [4, 4], depth: -300 });
    }
    for (const object of now.objects) {
      if (object.state === "outside") continue;
      const parts = object.parts.filter((part) => part.seen.length > 2).map((part) => ({ part, points: move(part.seen) }));
      const all = parts.flatMap(({ points }) => points);
      const center = all.reduce((s, p) => s.map((v, i) => v + p[i] / all.length), [0, 0, 0]);
      const depth = view.project(center)[2];
      for (const { part, points } of parts) shape(view, points, { depth, fill: view.shade(colors[object.color], part.normal), stroke: colors.stage, width: 0.8, cull: true });
    }
    matrix.free();
    shape(view, nearPlane, { fill: fade(colors.s2, 0.07), stroke: colors.s2, width: 2.5, depth: view.project(nearPlane[0])[2] });
    view.flush();
    button.textContent = amount.value < 0.5 ? "Squeeze" : "Back to the world";
    say(sentence(amount.value));
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (direction) {
        const next = amount.value + Math.max(0.01, dt / DURATION) * direction;
        amount.value = Math.max(0, Math.min(1, next));
        if (next <= 0 || next >= 1) direction = 0;
        dirty = true;
      }
      if (turning) {
        if (view.busy) turning = null;
        else {
          const step = Math.min(1, 6 * dt);
          const [a, b] = [turning.yaw - view.yaw, turning.pitch - view.pitch];
          view.yaw += a * step;
          view.pitch += b * step;
          if (Math.hypot(a, b) < 0.004) {
            [view.yaw, view.pitch] = [turning.yaw, turning.pitch];
            turning = null;
          }
          dirty = true;
        }
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
