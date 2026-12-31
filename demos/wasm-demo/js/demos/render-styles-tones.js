// The same strip from dark to bright in each style, to see how marks replace shades.

import { Pixels } from "../pixels.js";
import { STYLES } from "../styles.js";
import { controls, h, stage } from "../ui.js";
import { View } from "../view.js";

export function mount(root, { styleRamp }) {
  const bar = controls(root);
  const scale = bar.slider("Size of the marks", { min: -1, max: 1.5, step: 0.25, value: 0, format: (v) => `× ${(2 ** v).toFixed(1)}` }, () => (dirty = true));
  const table = h("div", { class: "triple" });
  root.append(table);
  const photo = { id: "photo", name: "Photo", marks: { value: 0 }, tones: "All shades, to compare" };
  const strips = [photo, ...STYLES].map((style) => {
    const part = h("div", {}, h("h3", {}, style.name));
    if (style === photo) table.before(part);
    else table.append(part);
    const canvas = stage(part, `${style.name} from dark to bright`, "lane");
    canvas.style.height = "4.5rem";
    part.append(h("p", { class: "note" }, style.tones));
    return { ...style, view: new View(canvas, { flat: true }), picture: null };
  });
  let dirty = true;

  function draw({ id, marks, view, picture }, strip) {
    const [width, height] = [view.canvas.width, view.canvas.height];
    if (picture?.width !== width || picture?.height !== height) strip.picture = new Pixels(width, height);
    // One pixel of the strip is one pixel of the screen, so that the marks stay sharp.
    const sharp = width / view.width;
    const factor = marks.pixels ? sharp * 2 ** scale.value : 1;
    strip.picture.rgb(styleRamp(width, height, id, marks.value * factor));
    view.clear();
    view.context.drawImage(strip.picture.canvas, 0, 0, view.width, view.height);
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      for (const strip of strips) {
        if (!dirty && !strip.view.dirty) continue;
        strip.view.dirty = false;
        draw(strip, strip);
      }
      dirty = false;
    },
  };
}
