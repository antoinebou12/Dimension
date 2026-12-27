// The same loss twice: once only in the colors, and once only in the brightness.

import { View } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [WIDTH, HEIGHT] = [256, 192];

export function mount(root, { testPicture, shrinkChannels, jpegSimilarity }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const views = [["Only the colors are coarse", "color"], ["Only the brightness is coarse", "light"]].map(([title, name]) => {
    const box = h("div");
    pair.append(box);
    box.append(h("h3", {}, title));
    const view = new View(stage(box, title), { flat: true });
    return { view, numbers: readouts(box, { [`kept-${name}`]: "Numbers that are left", [`similar-${name}`]: "Similarity (PSNR)" }), name };
  });
  const bar = controls(root);
  const factor = bar.slider("One value for", { min: 0, max: 4, value: 3, format: (v) => (v ? `${2 ** v} × ${2 ** v} pixels` : "each pixel") }, () => update());

  const original = testPicture(WIDTH, HEIGHT);
  const images = views.map(() => new Pixels(WIDTH, HEIGHT));

  function update() {
    const f = 2 ** factor.value;
    [[1, f], [f, 1]].forEach(([light, color], i) => {
      const result = shrinkChannels(original, WIDTH, light, color);
      images[i].rgb(result);
      const { view, numbers, name } = views[i];
      // One brightness and two colors for each pixel make three numbers.
      const kept = (1 / light ** 2 + 2 / color ** 2) / 3;
      const similar = jpegSimilarity(original, result);
      numbers.set({ [`kept-${name}`]: `${Math.round(100 * kept)}%`, [`similar-${name}`]: Number.isFinite(similar) ? `${similar.toFixed(1)} dB` : "the same" });
      view.dirty = true;
    });
  }

  update();
  return {
    redraw: () => views.forEach(({ view }) => (view.dirty = true)),
    frame() {
      views.forEach(({ view }, i) => {
        if (!view.dirty) return;
        view.clear();
        images[i].fit(view);
        view.dirty = false;
      });
    },
  };
}
