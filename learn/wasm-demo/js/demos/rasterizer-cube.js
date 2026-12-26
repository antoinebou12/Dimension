// A turning cube with a checkerboard, drawn triangle by triangle, next to its z-buffer.

import { View, rgb, colors } from "../view.js";
import { choice, controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const FACTS = "14 (12 for the cube, 2 for the floor)";

export function mount(root, { RasterScene }) {
  const how = choice(root, "Texture", [["right", "With perspective"], ["wrong", "Without perspective"]], "right", () => (dirty = true));
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  left.append(h("h3", {}, "Picture"));
  const picture = new View(stage(left, "A cube with a checkerboard on a floor", "low"), { flat: true });
  right.append(h("h3", {}, "Its z-buffer: dark is close"));
  const depth = new View(stage(right, "The depth of each pixel", "low"), { flat: true });
  const numbers = readouts(root, { triangles: "Triangles", near: "Smallest depth", far: "Largest depth" });
  const bar = controls(root);
  const turning = bar.toggle("Turn", true);
  const angle = bar.slider("Angle", { min: 0, max: 360, value: 25, format: (v) => `${v}°` }, () => {
    turning.checked = false;
    turn = angle.value;
    dirty = true;
  });
  const size = bar.slider("Pixels across", { min: 40, max: 320, step: 40, value: 160 }, () => build());
  const points = bar.select("Points per pixel", [["1", "1"], ["4", "4"], ["8", "8"]], "1", () => build());

  let scene = null;
  let images = [];
  let turn = angle.value;
  let dirty = true;

  function build() {
    scene?.free();
    const [w, high] = [size.value, (size.value * 9) / 16];
    // A height with a half pixel does not exist, so round it.
    const shape = [w, Math.round(high)];
    scene = new RasterScene(...shape, Number(points.value));
    images = [new Pixels(...shape), new Pixels(...shape)];
    dirty = true;
  }

  function draw() {
    scene.draw((turn * Math.PI) / 180, how.value === "right");
    const depths = scene.depths();
    let [near, far] = [Infinity, 0];
    for (const d of depths) {
      if (d < near) near = d;
      if (d > far && d < Infinity) far = d;
    }
    const [dark, light, empty] = [[13, 26, 56], [224, 234, 250], rgb(colors.stage)];
    images[0].rgb(scene.pixels());
    images[1].paint((i) => {
      if (depths[i] === Infinity) return empty;
      const t = (depths[i] - near) / (far - near);
      return dark.map((v, k) => v + (light[k] - v) * t);
    });
    [picture, depth].forEach((view, i) => {
      view.clear();
      images[i].fit(view);
    });
    numbers.set({ triangles: FACTS, near: near.toFixed(3), far: far.toFixed(3) });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (turning.checked) {
        turn = (turn + 14 * dt) % 360;
        angle.value = Math.round(turn);
        dirty = true;
      }
      if (!dirty && !picture.dirty && !depth.dirty) return;
      draw();
      dirty = picture.dirty = depth.dirty = false;
    },
  };
}
