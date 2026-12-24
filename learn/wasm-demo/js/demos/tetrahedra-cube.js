// One cube, cut into six tetrahedra around its diagonal.

import { View, colors } from "../view.js";
import { controls, readouts, stage } from "../ui.js";
import { mulAdd, sub } from "../math.js";
import { split } from "../mesh.js";
import { middle, solids } from "../tetrahedra.js";

export function mount(root, { Tetrahedra }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A cube made of six tetrahedra", "low"), { target: [0.5, 0.5, 0.5], fit: [1.5, 1.3], yaw: 0.55, pitch: 0.35 });
  const bar = controls(right);
  const apart = bar.slider("Pull apart", { min: 0, max: 100, value: 45, format: (v) => `${v} %` }, () => (dirty = true));
  const numbers = readouts(right, { count: "Tetrahedra", quality: "Quality of each", angle: "Smallest angle" });
  const cube = Tetrahedra.block(1, 1, 1, 1);
  const parts = solids(cube);
  numbers.set({
    count: parts.length,
    quality: Math.min(...cube.quality()).toFixed(2),
    angle: `${Math.round((Math.min(...cube.angles()) * 180) / Math.PI)}°`,
  });
  cube.free();
  // In order around the diagonal, so that neighbors never have the same color.
  const around = (p) => {
    const [x, y, z] = sub(middle(p), [0.5, 0.5, 0.5]);
    return Math.atan2(Math.sqrt(3) * (y - x), 2 * z - x - y);
  };
  parts.sort((a, b) => around(a) - around(b));
  let dirty = true;

  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !view.dirty) return;
      view.clear();
      const pull = apart.value / 100;
      parts.forEach((corners, i) => {
        const out = sub(middle(corners), [0.5, 0.5, 0.5]);
        const moved = corners.map((p) => mulAdd(p, out, pull * 1.6));
        view.mesh(moved, [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3], [colors.s1, colors.s2, colors.s3][i % 3]);
      });
      view.line([0, 0, 0], [1, 1, 1], colors.ink, 2.5, { dash: [2, 6], lift: 10 });
      view.flush();
      dirty = view.dirty = false;
    },
  };
}
