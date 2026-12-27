// Drag the corner of a filter: its curve, its poles and zeros, and a wave before and after.

import { View, colors, draggable, fade } from "../view.js";
import { Plot, label } from "../plot.js";
import { choice, controls, h, legend, readouts, stage } from "../ui.js";
import { play } from "../speaker.js";

const RATE = 16_000;
const SHOWN = 480; // samples in the picture, for 30 ms
const START = 800; // the filter has settled by then
const KINDS = [["low", "Low-pass"], ["high", "High-pass"], ["band", "Band-pass"], ["peak", "Peak"], ["sinc", "Windowed sinc"]];
const [LOWEST, HIGHEST] = [50, 7900];
const TONES = Float64Array.from({ length: 400 }, (_, i) => LOWEST * (8000 / LOWEST) ** (i / 400));
const hertz = (f) => `${Math.round(f).toLocaleString("en-US")} Hz`;
const decibels = (v) => `${v.toFixed(1).replace(/^-0\.0$/, "0.0").replace("-", "−")} dB`;
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

export function mount(root, wasm) {
  const kind = choice(root, "Filter", KINDS, "low", () => change());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const curve = new View(stage(left, "How loud each tone is after the filter. The corner can be moved", "low grab"), { flat: true });
  const plane = new View(stage(right, "The poles and zeros of the filter in the plane, with the unit circle", "low"), { flat: true, fit: [1.3, 1.2] });
  const wave = new View(stage(root, "The sound before and after the filter", "low"), { flat: true });
  legend(root, [["s1", "Before the filter"], ["s2", "After the filter"]]);
  const bar = controls(root);
  const corner = bar.slider("Frequency", { min: LOWEST, max: HIGHEST, step: 10, value: 1000, format: hertz }, () => change());
  const q = bar.slider("Quality q", { min: 0.2, max: 10, step: 0.05, value: 0.7, format: (v) => v.toFixed(2) }, () => change());
  const height = bar.slider("Height of the peak", { min: -24, max: 24, step: 0.5, value: 12, format: (v) => `${v} dB` }, () => change());
  const taps = bar.slider("Factors", { min: 11, max: 301, step: 10, value: 101 }, () => change());
  const source = bar.select("Sound", [["tones", "200 Hz and 3,000 Hz"], ["saw", "Sawtooth"], ["noise", "Noise"]], "tones", () => change());
  bar.button("Listen before", () => play(sound(2 * RATE), RATE));
  bar.button("Listen after", () => play(tool.apply(sound(2 * RATE)), RATE));
  const numbers = readouts(root, { corner: "At this frequency", low: "At 200 Hz", high: "At 3,000 Hz", work: "Factors for each sample" });
  const [forQ, forHeight, forTaps] = [1, 2, 3].map((i) => bar.row.children[i]);

  const sound = (count) => wasm.filtersSource(source.value, RATE, count);
  let tool = null;
  let plot = null;
  let dirty = true;

  function change() {
    forQ.hidden = kind.value === "sinc";
    forHeight.hidden = kind.value !== "peak";
    forTaps.hidden = kind.value !== "sinc";
    tool?.free();
    tool = new wasm.FiltersTool(kind.value, corner.value, RATE, q.value, height.value, taps.value);
    dirty = true;
  }
  change();

  // Sideways moves the corner. Upward changes the quality, or the height of a peak.
  draggable(curve, () => (plot ? [plot.handle([corner.value, tool.gains([corner.value])[0]], (x, y) => {
    corner.value = clamp(x, LOWEST, HIGHEST);
    if (kind.value === "peak") height.value = clamp(y, -24, 24);
    if (kind.value === "low" || kind.value === "high") q.value = clamp(10 ** (y / 20), 0.2, 10);
    change();
  }, 60)] : []));

  function drawCurve() {
    curve.clear();
    plot = new Plot(curve, { x: [LOWEST, 8000], y: [-80, 30], box: [44, 24, -14, -36], log: true });
    plot.axes({ xs: [100, 300, 1000, 3000], ys: [-80, -60, -40, -20, 0, 20], formatX: (v) => v.toLocaleString("en-US"), x: "Hertz", y: "Decibels" });
    const gains = tool.gains(TONES);
    plot.clip(() => {
      plot.band(Array.from(TONES, (f, i) => [f, -80, Math.max(-80, gains[i])]), fade(colors.s3, 0.15));
      plot.line(Array.from(TONES, (f, i) => [f, gains[i]]), colors.s3, 2.5);
    });
    const [here, low, high] = tool.gains([corner.value, 200, 3000]);
    plot.dot([corner.value, here], 9, colors.s3);
    numbers.set({ corner: decibels(here), low: decibels(low), high: decibels(high), work: tool.factors().length });
  }

  function drawRoots(roots) {
    const c = plane.context;
    const pixel = (x, y) => plane.project([x, y, 0]);
    const line = (from, to, color, width = 1.5) => {
      c.beginPath();
      c.moveTo(...from);
      c.lineTo(...to);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.stroke();
    };
    const [x0, y0] = pixel(0, 0);
    line([0, y0], [plane.width, y0], colors.line, 1);
    line([x0, 0], [x0, plane.height], colors.line, 1);
    c.beginPath();
    c.arc(x0, y0, plane.scale, 0, 7);
    c.strokeStyle = colors.muted;
    c.stroke();
    // Each tone is a point on the circle. This is the one of the corner.
    const angle = (2 * Math.PI * corner.value) / RATE;
    const [x1, y1] = pixel(Math.cos(angle), Math.sin(angle));
    line([x0, y0], [x1, y1], fade(colors.s3, 0.6));
    c.beginPath();
    c.arc(x1, y1, 5, 0, 7);
    c.fillStyle = colors.s3;
    c.fill();
    for (let i = 0; i < 8; i += 2) {
      const [x, y] = pixel(clamp(roots[i], -1.2, 1.2), roots[i + 1]);
      if (i < 4) {
        line([x - 6, y - 6], [x + 6, y + 6], colors.s2, 2.5);
        line([x - 6, y + 6], [x + 6, y - 6], colors.s2, 2.5);
      } else {
        c.beginPath();
        c.arc(x, y, 6.5, 0, 7);
        c.strokeStyle = colors.s1;
        c.lineWidth = 2.5;
        c.stroke();
      }
    }
    label(c, 10, 20, "× pole", { color: colors.s2 });
    label(c, 10, 38, "○ zero", { color: colors.s1 });
    label(c, plane.width - 8, 20, "the corner", { color: colors.s3, align: "right" });
  }

  function drawFactors(factors) {
    const highest = Math.max(...factors);
    const bars = new Plot(plane, { x: [0, factors.length], y: [-0.3 * highest, 1.1 * highest], box: [12, 28, -12, -12] });
    factors.forEach((f, i) => bars.bar(i + 0.1, i + 0.9, Math.min(0, f), Math.max(0, f), colors.s3));
    label(plane.context, 12, 20, "The factors of the last samples", { light: true, color: colors.muted });
  }

  function drawWave() {
    wave.clear();
    const before = sound(START + SHOWN);
    const after = tool.apply(before);
    const time = new Plot(wave, { x: [0, (1000 * SHOWN) / RATE], y: [-1.1, 1.1], box: [34, 14, -14, -36] });
    time.axes({ ys: [-1, 0, 1], x: "Milliseconds" });
    const points = (list) => Array.from(list.subarray(START), (y, i) => [(1000 * i) / RATE, y]);
    time.clip(() => {
      time.line(points(before), fade(colors.s1, 0.6), 1.5);
      time.line(points(after), colors.s2, 2.5);
    });
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (!(dirty || curve.dirty || plane.dirty || wave.dirty)) return;
      drawCurve();
      plane.clear();
      const roots = tool.roots();
      if (roots.length) drawRoots(roots);
      else drawFactors(tool.factors());
      drawWave();
      dirty = curve.dirty = plane.dirty = wave.dirty = false;
    },
  };
}
