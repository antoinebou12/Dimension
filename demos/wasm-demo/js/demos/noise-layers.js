// The layers of a mountain, one below the other, and their sum.

import { View, colors, fade, mix } from "../view.js";
import { controls, stage } from "../ui.js";

export function mount(root, { noiseLayers }) {
  const canvas = stage(root, "The outline of a mountain, and below it the layers that it is made of", "tall");
  const bar = controls(root);
  const layers = bar.slider("Layers", { min: 1, max: 8, value: 5 }, () => (dirty = true));
  const gain = bar.slider("Strength of the next layer", { min: 0.2, max: 0.9, step: 0.05, value: 0.5, format: (v) => `× ${v}` }, () => (dirty = true));
  bar.button("Another mountain", () => {
    seed += 1;
    dirty = true;
  });
  const view = new View(canvas, { flat: true });
  let seed = 11;
  let dirty = true;

  function draw() {
    const count = Math.round(view.width);
    const n = layers.value;
    const all = noiseLayers(count, 3, seed, n, gain.value);
    const c = view.context;
    view.clear();
    // The sum gets the upper half, and the layers share the rest.
    const half = 0.5 * view.height;
    const sum = all.subarray(n * count);
    const [low, high] = [Math.min(...sum), Math.max(...sum)];
    const scale = Math.min((0.8 * half) / (high - low), 0.45 * half);
    const base = half - 0.08 * half + low * scale;
    c.beginPath();
    c.moveTo(0, half);
    sum.forEach((y, x) => c.lineTo(x, base - y * scale));
    c.lineTo(count, half);
    c.fillStyle = mix(colors.stage, colors.s1, 0.3);
    c.fill();
    c.beginPath();
    sum.forEach((y, x) => (x ? c.lineTo(x, base - y * scale) : c.moveTo(x, base - y * scale)));
    c.strokeStyle = colors.s1;
    c.lineWidth = 2.5;
    c.lineJoin = "round";
    c.stroke();
    // All layers have the same scale, so the weak ones look flat.
    const strength = Array.from({ length: n }, (_, k) => gain.value ** k);
    const room = strength.map((s) => Math.max(0.2, s));
    const unit = (half - 14) / room.reduce((a, b) => a + b, 0);
    let top = half + 10;
    c.font = "600 13px system-ui, sans-serif";
    for (let k = 0; k < n; k++) {
      const middle = top + (room[k] * unit) / 2;
      const layer = all.subarray(k * count, (k + 1) * count);
      c.beginPath();
      c.moveTo(0, middle);
      c.lineTo(count, middle);
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.stroke();
      c.beginPath();
      layer.forEach((y, x) => (x ? c.lineTo(x, middle - 0.62 * unit * y) : c.moveTo(x, middle - 0.62 * unit * y)));
      c.strokeStyle = fade(colors.s2, 1 - 0.07 * k);
      c.lineWidth = 1.8;
      c.stroke();
      top += room[k] * unit;
    }
    const label = (text, y) => {
      c.lineWidth = 4;
      c.strokeStyle = colors.stage;
      c.strokeText(text, 10, y);
      c.fillStyle = colors.ink;
      c.fillText(text, 10, y);
    };
    label("Sum", 22);
    label(n === 1 ? "The only layer" : "The layers, all with the same scale", half + 22);
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
