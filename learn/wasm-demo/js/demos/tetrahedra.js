// A duck filled with tetrahedra. Cut it open or pull it apart.

import { View, colors } from "../view.js";
import { controls, legend, readouts, stage } from "../ui.js";
import { add, scale, sub } from "../math.js";
import { DUCK_VIEW, count, percent, split } from "../mesh.js";
import { middle, solids } from "../tetrahedra.js";

const SIDES = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];

/** Name of a side, the same for both tetrahedra that share it. */
const key = (names, side) => side.map((k) => names[k]).sort((a, b) => a - b).join();

/** Names of the sides that only one of the parts has. */
function lonely(parts) {
  const found = new Set();
  for (const { names } of parts) {
    for (const side of SIDES) {
      const name = key(names, side);
      if (!found.delete(name)) found.add(name);
    }
  }
  return found;
}

export function mount(root, { duck }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A duck filled with tetrahedra"), { ...DUCK_VIEW, yaw: 0.6 });
  legend(left, [["s1", "Surface"], ["s3", "Inside"]]);
  const bar = controls(right);
  const cells = bar.slider("Cubes along the duck", { min: 5, max: 16, value: 12 }, () => build());
  const open = bar.slider("Cut open", { min: 0, max: 100, value: 45, format: (v) => `${v} %` }, () => (dirty = true));
  const apart = bar.slider("Pull apart", { min: 0, max: 100, value: 0, format: (v) => `${v} %` }, () => (dirty = true));
  const numbers = readouts(right, { count: "Tetrahedra", volume: "Volume of the duck" });
  const model = duck(48);
  const { volume } = model;
  let parts = [];
  let surface = new Set(); // sides that only one tetrahedron has
  let dirty = true;

  function build() {
    const filled = model.tetrahedra(cells.value);
    const { indices } = filled;
    parts = solids(filled).map((corners, i) => {
      const at = middle(corners);
      return { at, corners: corners.map((p) => sub(p, at)), names: [...indices.subarray(4 * i, 4 * i + 4)] };
    });
    surface = lonely(parts);
    numbers.set({ count: count(parts.length), volume: percent(filled.volume / volume) });
    filled.free();
    dirty = true;
  }

  function draw() {
    const limit = 0.75 - 1.5 * (open.value / 100);
    const shown = parts.filter((part) => part.at[2] <= limit);
    const pull = 1 + apart.value / 100;
    // Two tetrahedra that touch hide the side between them.
    const visible = pull === 1 ? lonely(shown) : null;
    view.clear();
    for (const { at, corners, names } of shown) {
      const place = add(view.target, scale(sub(at, view.target), pull));
      const points = corners.map((p) => add(place, p));
      const sides = SIDES.filter((side) => !visible || visible.has(key(names, side)));
      view.mesh(points, sides.flat(), colors.s1, { colorOf: (i) => (surface.has(key(names, sides[i])) ? colors.s1 : colors.s3) });
    }
    view.flush();
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
