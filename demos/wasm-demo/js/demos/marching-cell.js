// Marching cubes in one cell: click its corners and see the surface between them.

import { View, colors, draggable, fade } from "../view.js";
import { legend, player, readouts, stage } from "../ui.js";
import { split, unpack } from "../mesh.js";

const CORNERS = Array.from({ length: 8 }, (_, i) => [i & 1, (i >> 1) & 1, (i >> 2) & 1]);

export function mount(root, { cellSurface }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A cube with eight corners that you can switch on and off"), { target: [0.5, 0.5, 0.5], fit: [1.1, 0.85], yaw: 0.5, pitch: 0.4 });
  legend(left, [["s1", "Corner inside the shape"], ["muted", "Corner outside"], ["s3", "Surface"]]);
  const cases = player(right, { label: "Case", interval: 0.5, onChange: () => show() });
  const numbers = readouts(right, { inside: "Corners inside", triangles: "Triangles" });
  let surface = null;
  let dirty = true;

  draggable(view, () => CORNERS.map((at, i) => ({
    at,
    reach: 26,
    move: (_, event) => event.type === "pointerdown" && cases.go(cases.step ^ (1 << i)),
  })));

  function show() {
    surface = unpack(cellSurface(cases.step));
    numbers.set({ inside: CORNERS.filter((_, i) => (cases.step >> i) & 1).length, triangles: surface.triangles.length / 3 });
    dirty = true;
  }

  function draw() {
    view.clear();
    view.wireBox([0, 0, 0], [1, 1, 1], colors["ink-2"], 1.5);
    const { points, triangles } = surface;
    for (let i = 0; i < triangles.length; i += 3) {
      const corners = [0, 1, 2].map((k) => points[triangles[i + k]]);
      view.polygon(corners, { fill: fade(colors.s3, 0.6), stroke: colors.s3, width: 2 });
    }
    points.forEach((p) => view.dot(p, 4, colors.s3));
    CORNERS.forEach((p, i) => {
      const inside = (cases.step >> i) & 1;
      view.dot(p, inside ? 10 : 6, inside ? colors.s1 : colors.muted, { lift: 0.05 });
    });
    view.flush();
  }

  cases.setMax(255);
  cases.go(75);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      cases.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
