// One step of the wavelet transform on 16 samples that can be dragged.

import { onDrag, write } from "../language.js";
import { caption, choice, digits, legend, stage } from "../ui.js";
import { View, colors } from "../view.js";

const COUNT = 16;

export function mount(root, { waveletStep }) {
  const START = {
    line: Float64Array.from({ length: COUNT }, (_, i) => -0.7 + 0.09 * i),
    click: Float64Array.from({ length: COUNT }, (_, i) => (i === 7 ? 0.9 : 0.2)),
    wave: Float64Array.from({ length: COUNT }, (_, i) => 0.7 * Math.sin((2 * Math.PI * i) / COUNT)),
  };
  let samples = START.line.slice();
  choice(root, "Samples", [["line", "Line"], ["click", "Click"], ["wave", "Wave"]], "line", (name) => ((samples = START[name].slice()), update()));
  const wavelet = choice(root, "Wavelet", [["haar", "Haar"], ["daubechies", "Daubechies 4"]], "haar", () => update());
  const canvas = stage(root, "16 samples as bars, which you can drag, and below them 8 rough values and 8 details");
  const view = new View(canvas, { flat: true });
  legend(root, [["s2", "Samples, drag them"], ["s1", "Rough half"], ["s3", "Details"]]);
  const say = caption(root);
  let result = [];
  let dirty = true;

  function update() {
    result = waveletStep(samples, wavelet.value);
    const small = result.slice(COUNT / 2).filter((d) => Math.abs(d) < 0.005).length;
    say(`${digits(small)} of 8 details are nearly 0. Together, the rough half and the details still have everything: 16 numbers in, 16 numbers out.`);
    dirty = true;
  }

  const places = () => ({ x0: 12, wide: (view.width - 24) / COUNT, rows: [0.2, 0.55, 0.85].map((part) => part * view.height), tall: [0.15, 0.12, 0.12].map((part) => part * view.height) });

  function draw() {
    const { context: c } = view;
    const { x0, wide, rows, tall } = places();
    view.clear();
    const bars = (values, row, width, color) => {
      c.fillStyle = colors.line;
      c.fillRect(x0, rows[row] - 0.5, COUNT * wide, 1);
      c.fillStyle = color;
      values.forEach((v, i) => c.fillRect(x0 + i * width + 2, rows[row] - Math.max(0, v) * tall[row], width - 4, Math.max(2, Math.abs(v) * tall[row])));
    };
    bars([...samples], 0, wide, colors.s2);
    bars([...result.slice(0, COUNT / 2)], 1, 2 * wide, colors.s1);
    bars([...result.slice(COUNT / 2)], 2, 2 * wide, colors.s3);
    result.slice(COUNT / 2).forEach((d, i) => write(c, d.toFixed(2).replace("-", "−"), x0 + (2 * i + 1) * wide, rows[2] + (d < 0 ? -6 : 15), { align: "center", color: colors.ink, font: "11px system-ui, sans-serif" }));
  }

  onDrag(canvas, (x, y, first) => {
    const { x0, wide, rows, tall } = places();
    const i = Math.floor((x - x0) / wide);
    if (first && y > rows[0] + tall[0] + 12) return false;
    if (i >= 0 && i < COUNT) samples[i] = Math.max(-1, Math.min(1, (rows[0] - y) / tall[0]));
    update();
    return true;
  });

  update();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
