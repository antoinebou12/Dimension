// The same duck from marching cubes with coarse and fine cells, from distances or from voxels.

import { View, colors } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { DUCK_VIEW, count, percent, split, unpack } from "../mesh.js";

export function mount(root, { duck }) {
  const source = choice(root, "Input", [["field", "From distances"], ["voxels", "From voxels"]], "field", () => build());
  const { left, right } = split(root);
  const view = new View(stage(left, "A duck made of triangles"), DUCK_VIEW);
  const say = caption(left);
  const bar = controls(right);
  const cells = bar.slider("Cells along the duck", { min: 6, max: 48, value: 20 }, () => build());
  const lines = bar.toggle("Show the triangles", true, () => (dirty = true));
  const numbers = readouts(right, { triangles: "Triangles", volume: "Volume of the exact shape", open: "Open edges" });
  const model = duck(64);
  const exact = model.volume;
  let mesh = null;
  let dirty = true;

  function build() {
    if (source.value === "field") {
      mesh = unpack(duck(cells.value));
      say("Every corner knows how far away the surface is, so the points go to the right place between two corners.");
    } else {
      const shell = model.voxels(cells.value);
      const solid = shell.filled();
      mesh = unpack(solid.surface());
      shell.free();
      solid.free();
      say("Voxels are only full or empty. The points can only go halfway between two corners, which leaves steps.");
    }
    numbers.set({ triangles: count(mesh.triangles.length / 3), volume: percent(mesh.volume / exact), open: mesh.open });
    dirty = true;
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !view.dirty) return;
      view.clear();
      view.mesh(mesh.points, mesh.triangles, colors.s3, { edges: lines.checked });
      view.flush();
      dirty = view.dirty = false;
    },
  };
}
