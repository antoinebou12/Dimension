// Interactive multi-pass stencil buffer demo (color buffer beside live 8-bit stencil buffer).

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const SCENES = [
  ["outline", "Selection outline"],
  ["portal", "Doorway portal"],
  ["mirror", "Planar mirror"],
  ["shadow", "Shadow volume"],
];

const STAGES = [
  ["pass1", "Pass 1 (write mask)"],
  ["pass2", "Pass 2 (masked draw)"],
  ["final", "Final composite"],
];

export function mount(root, { renderStencil }) {
  const scenePick = choice(root, "Effect", SCENES, "portal", () => draw());
  const stagePick = choice(root, "Pipeline stage", STAGES, "final", () => draw());

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const pair = h("div", { class: "pair" });
  const colorCanvas = stage(pair, "Color framebuffer output for the active stencil pass.", "square");
  const maskCanvas = stage(pair, "Live 8-bit stencil buffer (dark = 0, cyan = 1, purple = 2).", "square");
  left.append(pair);

  const say = caption(right);
  const stats = readouts(right, {
    nonzero: "Stencil != 0",
    passed: "Passed Pass 2",
  });
  const bar = controls(right);
  const shift = bar.slider("Object shift X", { min: -50, max: 50, value: 0, format: (v) => (v / 100).toFixed(2) }, () => draw());
  const anim = bar.toggle("Animate", true);

  const cView = new View(colorCanvas, { flat: true });
  const mView = new View(maskCanvas, { flat: true });
  let phase = 0.4;

  function blit(view, rgba, w, ht, label) {
    const off = document.createElement("canvas");
    off.width = w; off.height = ht;
    const octx = off.getContext("2d");
    const img = octx.createImageData(w, ht);
    img.data.set(rgba);
    octx.putImageData(img, 0, 0);
    view.clear();
    view.context.imageSmoothingEnabled = false;
    view.context.drawImage(off, 0, 0, view.width, view.height);
    view.context.fillStyle = "rgba(15, 23, 42, 0.72)";
    view.context.fillRect(6, 6, 148, 20);
    view.context.fillStyle = "#f8fafc";
    view.context.font = "600 10.5px system-ui, sans-serif";
    view.context.fillText(label, 12, 19);
  }

  function draw() {
    cView.dirty = false;
    mView.dirty = false;
    const w = 180, ht = 140;
    const res = renderStencil(scenePick.value, stagePick.value, w, ht, shift.value / 100, phase);
    blit(cView, res.rgba, w, ht, "Color buffer");
    blit(mView, res.stencilRgba, w, ht, "Stencil buffer (0..255)");
    stats.set({ nonzero: `${res.nonzero} px`, passed: `${res.passed} px` });
    res.free();
    say(`Viewing ${scenePick.value} at ${stagePick.value}. Cyan pixels hold stencil = 1; Pass 2 tests Equal or NotEqual before writing color.`);
  }

  draw();
  return {
    redraw: draw,
    frame(dt) {
      if (cView.dirty || mView.dirty) draw();
      else if (anim.checked) {
        phase += dt * 1.1;
        draw();
      }
    },
  };
}
