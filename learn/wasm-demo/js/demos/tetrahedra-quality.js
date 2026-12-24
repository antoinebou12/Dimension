// How good is a tetrahedron? Compare the largest ball inside with the one around it.

import { View, colors } from "../view.js";
import { controls, legend, readouts, stage } from "../ui.js";
import { split } from "../mesh.js";

const THIRD = 1 / Math.sqrt(3);
const BASE = [[THIRD, 0, 0], [-THIRD / 2, 0, 0.5], [-THIRD / 2, 0, -0.5]];
const REGULAR = Math.sqrt(2 / 3);

export function mount(root, { tetQuality }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A tetrahedron with a ball inside and a ball around it", "low"), { target: [0, 0.2, 0], fit: [1.5, 0.95], yaw: 0.5, pitch: 0.2 });
  legend(left, [["s3", "Largest ball inside"], ["s1", "Ball around it"]]);
  const bar = controls(right);
  const change = () => (dirty = true);
  const height = bar.slider("Height", { min: 0.05, max: 1.4, step: 0.01, value: 0.6, format: (v) => v.toFixed(2) }, change);
  const shift = bar.slider("Move the tip", { min: -0.8, max: 0.8, step: 0.01, value: 0, format: (v) => v.toFixed(2) }, change);
  bar.button("Make it regular", () => {
    height.value = REGULAR;
    shift.value = 0;
    change();
  });
  const numbers = readouts(right, { ratio: "Quality", angle: "Smallest angle", balls: "Ball sizes, inside : around" });
  let dirty = true;

  function draw() {
    const tip = [shift.value, height.value, 0];
    const q = tetQuality(...BASE, tip);
    view.clear();
    view.ball([...q.outerCenter], q.outer, colors.s1, { alpha: 0.16 });
    const points = [...BASE, tip];
    for (const [a, b] of [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]]) view.line(points[a], points[b], colors.ink, 2);
    points.forEach((p) => view.dot(p, 4, colors.ink));
    view.ball([...q.innerCenter], q.inner, colors.s3);
    view.flush();
    numbers.set({ ratio: q.ratio.toFixed(2), angle: `${Math.round(q.angle)}°`, balls: `1 : ${(q.outer / q.inner).toFixed(1)}` });
    q.free();
  }

  return {
    redraw: change,
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
