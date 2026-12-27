// A balloon from one picture in another one: copied as it is, and with fitting colors.

import { View, colors, draggable } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

export function mount(root, { PictureBlend }) {
  const blend = new PictureBlend();
  const { width, height } = blend;
  const grid = h("div", { class: "pair" });
  root.append(grid);
  const picture = (title, label) => {
    const cell = h("div", {}, h("h3", {}, title));
    grid.append(cell);
    return { view: new View(stage(cell, label, "photo"), { flat: true, fit: [width / 2, height / 2] }), pixels: new Pixels(width, height) };
  };
  const from = picture("A balloon on a pale day", "A striped balloon in front of a pale sky, with a circle around it");
  const to = picture("An evening", "Hills in the evening");
  const plain = picture("Copied", "The balloon in the evening picture, with a visible border");
  const fitted = picture("Blended", "The balloon in the evening picture, without a visible border");
  from.pixels.rgba(blend.patch());
  to.pixels.rgba(blend.target());

  const numbers = readouts(root, { pixels: "Unknown pixels", iterations: "Iterations for red, green and blue" });
  const bar = controls(root);
  const redo = () => (changed = true);
  const across = bar.slider("Left to right", { min: 30, max: width - 30, value: 150 }, redo);
  const down = bar.slider("Top to bottom", { min: 30, max: height - 30, value: 58 }, redo);
  const radius = bar.slider("Radius of the part", { min: 20, max: 60, value: 46, format: (r) => `${r} pixels` }, redo);
  const edge = bar.toggle("Show the border", false, () => (dirty = true));

  let changed = true;
  let dirty = true;
  const at = (x, y) => [x - width / 2, height / 2 - y, 0];
  for (const { view } of [to, plain, fitted]) {
    draggable(view, () => [{ at: at(across.value, down.value), reach: 1e4, move: ([x, y]) => {
      across.value = Math.round(x + width / 2);
      down.value = Math.round(height / 2 - y);
      changed = true;
    } }]);
  }

  function solve() {
    blend.paste(across.value, down.value, radius.value);
    plain.pixels.rgba(blend.copied());
    fitted.pixels.rgba(blend.blended());
    numbers.set({ pixels: blend.pixels.toLocaleString("en"), iterations: blend.iterations });
    changed = false;
    dirty = true;
  }

  function draw({ view, pixels }, x, y, ring) {
    view.clear();
    pixels.draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    if (ring) {
      const points = Array.from({ length: 73 }, (_, i) => at(x + radius.value * Math.cos((i * Math.PI) / 36), y + radius.value * Math.sin((i * Math.PI) / 36)));
      view.path(points, colors.s2, 2, { dash: [5, 4] });
    }
    view.flush();
    view.dirty = false;
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (changed) solve();
      const all = [from, to, plain, fitted];
      if (!dirty && !all.some(({ view }) => view.dirty)) return;
      // In its own picture, the balloon is in the middle.
      draw(from, width / 2, height / 2, true);
      for (const one of [to, plain, fitted]) draw(one, across.value, down.value, one === to || edge.checked);
      dirty = false;
    },
  };
}
