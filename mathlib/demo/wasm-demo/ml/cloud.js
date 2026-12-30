// What both demos about PCA share: the components of a cloud, some vectors, and the 2D | 3D buttons.

import { choice, h } from "../../demos/js/ui.js";
import { Space } from "../linear/space.js";
import { flat } from "./points.js";

export const inner = (a, b) => a.reduce((sum, x, i) => sum + x * b[i], 0);
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (a) => a.map((x) => x / (Math.hypot(...a) || 1));
export const percent = (part) => `${(100 * part).toFixed(Math.abs(part - 0.5) > 0.49 && part > 5e-4 && part < 0.9995 ? 1 : 0)}\u00a0%`;

/** The components point to where most numbers grow, and in space they turn like the axes. */
function facing(components) {
  const out = components.map((c) => (c.reduce((a, b) => a + b, 0) < 0 ? c.map((x) => -x) : c));
  const last = out.length - 1;
  const [a, b] = out;
  const turn = last > 1 ? inner(cross(a, b), out[2]) : a[0] * b[1] - a[1] * b[0];
  if (turn < 0) out[last] = out[last].map((x) => -x);
  return out;
}

/** Runs PCA in Rust. `along(direction)` is the spread of the shadows on a line. */
export function measure(lib, points) {
  const size = points[0].length;
  const cloud = new lib.WasmCloud(flat(points), size);
  const all = Array.from(cloud.components());
  const spreads = Array.from(cloud.spreads(), (v) => Math.max(0, v));
  return {
    mean: Array.from(cloud.mean()),
    components: facing(spreads.map((_, j) => all.slice(j * size, (j + 1) * size))),
    spreads,
    total: spreads.reduce((a, b) => a + b, 0) || 1,
    along: (direction) => cloud.spreadAlong(Float64Array.from(direction)),
    free: () => cloud.free(),
  };
}

/** A `Space` with the same 2D | 3D buttons as the maps on other pages. */
export function switched(root, label, onChange, options) {
  const box = h("div", { class: "ground" });
  root.append(box);
  const space = new Space(box, label, options);
  choice(box, "How to look at it", [["2d", "2D"], ["3d", "3D"]], "2d", (id) => {
    space.flat = id === "2d";
    space.canvas.classList.toggle("grab", !space.flat);
    onChange();
  });
  return space;
}
