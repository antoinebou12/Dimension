// How much each place sticks out. Bending moves it around, but the sum stays the same.

import { View, colors } from "../view.js";
import { Surface, skin } from "../surface.js";
import { blueToRed } from "../fields.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";
import { split } from "../mesh.js";

const FULL = 360 / (2 * Math.PI);
const TEXT = {
  cube: "All of it is in the 8 corners. Three right angles meet there, so 360° − 270° = 90° are missing. 8 · 90° = 720°.",
  ball: "On a ball, it is spread evenly. Bend it, and new bumps appear together with new saddles.",
  ring: "Outside, the ring is round like a ball. Inside, it is a saddle. Both cancel out, and the sum is 0°.",
  mug: "The same sum as on the ring, because a mug is a ring for topology.",
  two: "One hole more, and the sum goes down by 720°.",
};

export function mount(root, { angleDefects, bentShape, topologyShape }) {
  const shape = choice(root, "Shape", [["cube", "Cube"], ["ball", "Ball"], ["ring", "Ring"], ["mug", "Mug"], ["two", "Two rings"]], "ball", () => load());
  const { left, right } = split(root);
  const view = new View(stage(left, "A shape whose colors show where angles are missing"), { fit: [1.6, 1.2], yaw: 0.5, pitch: 0.4 });
  const surface = new Surface(view);
  legend(left, [["high", "Something is missing (bump)"], ["low", "Too much (saddle)"]]);
  const say = caption(left);
  const bar = controls(right);
  const bend = bar.slider("Bend", { min: 0, max: 100, value: 0, format: (v) => `${v} %` }, () => {
    swing = false;
    stale = true;
  });
  const out = readouts(right, { less: "Missing on bumps", more: "Too much on saddles", sum: "Together" });

  let swing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let time = 0;
  let mesh = null;
  let stale = true;

  function load() {
    mesh?.free();
    mesh = topologyShape(shape.value, 3);
    say(TEXT[shape.value]);
    stale = true;
  }

  function update() {
    stale = false;
    const bent = bentShape(mesh, bend.value / 100);
    const flat = skin(bent);
    const [sum, less, more, ...each] = angleDefects(bent);
    bent.free();
    surface.setSkin(flat);
    // Per area, so that the color does not depend on the size of the triangles.
    const area = areas(flat);
    surface.setValues(Float32Array.from(each, (missing, i) => 0.5 - 0.5 * Math.tanh((0.32 * missing) / area[i])));
    const turn = (x) => `${Math.round(FULL * x)}°`.replace("-", "−").replace("−0°", "0°");
    out.set({ less: turn(less), more: turn(more), sum: turn(sum) });
    view.dirty = true;
  }

  /** A third of the area of all triangles at each vertex. */
  function areas({ positions, triangles, count }) {
    const out = new Float64Array(count);
    for (let i = 0; i < triangles.length; i += 3) {
      const [a, b, c] = [0, 1, 2].map((k) => 3 * triangles[i + k]);
      const [ux, uy, uz, vx, vy, vz] = [0, 1, 2].map((k) => positions[b + k] - positions[a + k]).concat([0, 1, 2].map((k) => positions[c + k] - positions[a + k]));
      const third = Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx) / 6;
      for (let k = 0; k < 3; k++) out[triangles[i + k]] += third;
    }
    return out;
  }

  load();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (swing) {
        time += dt;
        const next = Math.round(50 - 50 * Math.cos(Math.max(0, time - 1)));
        if (next !== bend.value) {
          bend.value = next;
          stale = true;
        }
        swing = time < 1 + 1.5 * Math.PI;
      }
      if (stale) update();
      if (view.dirty) {
        view.clear();
        surface.draw({ palette: blueToRed() });
        view.flush();
      }
      view.dirty = false;
    },
  };
}
