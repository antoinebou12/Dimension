// What happens to a tone that does not fit into the piece, and how a window helps.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, controls, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { bars, heading, num } from "./signals.js";

const N = 64;
const HALF = N / 2;
/** The lowest level in the picture, in decibels. */
const FLOOR = -90;
const WINDOWS = [["none", "None"], ["hann", "Hann"], ["hamming", "Hamming"], ["blackman", "Blackman"], ["tukey", "Tukey"]];

export function mount(root, { applyWindow, blackman, fftForwardReal, hamming, hann, tukey }) {
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const wave = new View(stage(left, "The piece of the tone, repeated once, as the transform sees it", "photo-low"), { flat: true });
  const levels = new View(stage(right, "The level of each frequency in decibels", "photo-low"), { flat: true });
  legend(root, [["s1", "The piece of the tone"], ["muted", "The window, and the repetition"], ["bad", "The seam"], ["s2", "Level of each frequency"]]);
  const row = controls(root);
  const turns = row.slider("Turns in the piece", { min: 4, max: 9, step: 0.05, value: 6.5, format: (v) => v.toFixed(2) }, () => (dirty = true));
  const which = row.select("Window", WINDOWS, "none", () => (dirty = true));
  const out = readouts(root, { jump: "Jump at the seam", far: "Level far away from the tone" });
  const say = caption(root);
  let dirty = true;

  const factors = () => ({
    none: () => new Float64Array(N).fill(1),
    hann: () => hann(N),
    hamming: () => hamming(N),
    blackman: () => blackman(N),
    tukey: () => tukey(N, 0.5),
  })[which.value]();

  function draw() {
    const f = turns.value;
    const tone = Float64Array.from({ length: N }, (_, i) => Math.cos((2 * Math.PI * f * i) / N));
    const window = factors();
    const piece = applyWindow(tone, window);
    const spectrum = fftForwardReal(piece);
    const size = Array.from({ length: HALF + 1 }, (_, k) => Math.hypot(spectrum[2 * k], spectrum[2 * k + 1]));
    const most = Math.max(...size);
    const level = size.map((v) => Math.max(FLOOR, 20 * Math.log10(v / most + 1e-12)));

    wave.clear();
    const p = new Plot(wave, { x: [0, 2 * N], y: [-1.25, 1.25], box: [12, 28, -12, -12] });
    p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
    if (which.value !== "none")
      for (const sign of [1, -1]) p.line(Array.from(window, (v, i) => [i, sign * v]), colors.muted, 1.5, [5, 5]);
    p.line(Array.from(piece, (v, i) => [N + i, v]), colors.muted, 2);
    p.line(Array.from(piece, (v, i) => [i, v]), colors.s1, 3);
    p.line([[N - 1, piece[N - 1]], [N, piece[0]]], colors.bad, 4);
    p.dot([N - 1, piece[N - 1]], 4, colors.bad);
    p.dot([N, piece[0]], 4, colors.bad);
    heading(p, p.left, 18, "The piece");
    p.label(p.px(N) + 10, 18, p.right - p.left < 320 ? "and again" : "and again from the start", { color: colors.muted });

    levels.clear();
    const q = new Plot(levels, { x: [-0.7, HALF + 0.7], y: [FLOOR, 4], box: [40, 28, -10, -40] });
    q.axes({ x: "Turns in the piece (frequency)", xs: [0, 8, 16, 24, 32], ys: [0, -30, -60, -90], formatY: (v) => num(v) });
    const zero = q.py(FLOOR);
    level.forEach((v, k) => {
      const [x0, x1] = [q.px(k - 0.5) + 1.5, q.px(k + 0.5) - 1.5];
      q.c.fillStyle = Math.abs(k - f) < 1 ? colors.s2 : fade(colors.s2, 0.5);
      q.c.fillRect(x0, q.py(v), x1 - x0, zero - q.py(v));
    });
    heading(q, q.left, 18, "Level in decibels");

    // The jump that is left when the last step would be as long as its neighbor.
    const smooth = 2 * piece[N - 1] - piece[N - 2];
    const jump = Math.abs(piece[0] - smooth);
    const far = Math.max(...level.filter((_, k) => Math.abs(k - f) > 8));
    out.set({ jump: num(jump, 2), far: far <= FLOOR ? `below ${num(FLOOR)} dB` : `${num(Math.round(far))} dB` });
    const fits = Math.abs(f - Math.round(f)) < 0.01;
    if (which.value !== "none") say("The window fades both ends to zero or close to it, so the seam is gone. The peak gets a little wider, but far away from it the spectrum is much quieter.");
    else if (fits) say("The tone fits exactly, so the repetition goes on without a seam. All of it lands in one frequency.");
    else say("The tone does not fit. The transform acts as if the piece repeats forever, and at the seam the wave jumps. A jump needs all frequencies, so the tone leaks into every bar.");
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || wave.dirty || levels.dirty) draw();
      dirty = wave.dirty = levels.dirty = false;
    },
  };
}
