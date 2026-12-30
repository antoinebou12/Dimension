// The signals that the three transforms take apart, and what their pictures share.

import { colors } from "../../demos/js/view.js";
import { digits } from "../../demos/js/ui.js";

/** Random numbers from 0 to 1 that are the same on every visit. */
function random(seed) {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return (seed + 0.5) / 2 ** 32;
  };
}

/** Noise with a bell curve and the standard deviation 1 (Box and Muller). */
export function bell(count, seed = 1337) {
  const next = random(seed);
  return Float64Array.from({ length: count }, () => Math.sqrt(-2 * Math.log(next())) * Math.cos(2 * Math.PI * next()));
}

const TURN = 2 * Math.PI;
/** Name and height for a time `t` from 0 to 1. */
const SHAPES = {
  waves: ["Two waves", (t) => 0.9 * Math.sin(3 * TURN * t) + 0.5 * Math.cos(9 * TURN * t)],
  square: ["Square wave", (t) => (Math.sin(2 * TURN * t + 1e-9) >= 0 ? 0.9 : -0.9)],
  steps: ["Step and spike", (t) => (t >= 0.28 && t < 0.65 ? 1 : -0.4) + (t === 0.8125 ? 1.4 : 0)],
  rising: ["Rising tone", (t) => Math.sin(TURN * (2 * t + 10 * t * t))],
  noisy: ["Noisy wave", (t) => Math.sin(4 * TURN * t)],
  click: ["One click", (t) => (t === 0.1875 ? 1 : 0)],
  slope: ["Slope", (t) => 1.7 * t - 0.8],
  hill: ["Hill", (t) => 1.5 * Math.exp(-(((t - 0.62) / 0.2) ** 2)) - 0.5],
};

/** The list for a menu: some of the signals with their names. */
export const names = (...ids) => ids.map((id) => [id, SHAPES[id][0]]);

/** `count` samples of a signal. */
export function samples(id, count) {
  const noise = id === "noisy" ? bell(count) : null;
  return Float64Array.from({ length: count }, (_, i) => SHAPES[id][1](i / count) + (noise ? 0.3 * noise[i] : 0));
}

/** A number for people, with a real minus sign. */
export const num = (v, n = 3) => digits(Math.abs(v) < 1e-9 ? 0 : v, n).replace("-", "−");

/** Root of the mean square difference of two lists. */
export const rootMeanSquare = (a, b) => Math.sqrt(a.reduce((s, v, i) => s + (v - (b?.[i] ?? 0)) ** 2, 0) / a.length);

export const largest = (list) => list.reduce((m, v) => Math.max(m, Math.abs(v)), 0);

/** Lets the pointer draw a signal into a plot. `plot()` returns the plot, `set(i, height)` takes the new samples. */
export function drawInto(view, plot, count, set) {
  const { canvas } = view;
  let before = null;
  const place = (e) => {
    const box = canvas.getBoundingClientRect();
    return [e.clientX - box.left, e.clientY - box.top];
  };
  const inside = ([x, y], p) => x > p.left - 8 && x < p.right + 8 && y > p.top - 8 && y < p.bottom + 8;
  const put = (e) => {
    const p = plot();
    const [x, y] = p.at(...place(e));
    const now = [Math.max(0, Math.min(count - 1, Math.round(x))), Math.max(p.y[0], Math.min(p.y[1], y))];
    const [i0, y0] = before ?? now;
    const steps = Math.max(1, Math.abs(now[0] - i0));
    // A fast pointer jumps over samples, so fill the ones in between.
    for (let s = before ? 1 : 0; s <= steps; s++) set(Math.round(i0 + ((now[0] - i0) * s) / steps), y0 + ((now[1] - y0) * s) / steps);
    before = now;
  };
  canvas.addEventListener("pointerdown", (e) => {
    if (!plot() || !inside(place(e), plot())) return;
    before = null;
    put(e);
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (before) put(e);
    else canvas.style.cursor = plot() && inside(place(e), plot()) ? "crosshair" : "";
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (before = null));
}

/** Bars from zero, one for each value, `gap` pixels apart. `paint(i)` gives the color. */
export function bars(plot, values, paint, gap = 1) {
  const { c } = plot;
  const zero = plot.py(0);
  values.forEach((v, i) => {
    const [x0, x1] = [plot.px(i - 0.5) + gap, plot.px(i + 0.5) - gap];
    const y = plot.py(v);
    c.fillStyle = paint(i);
    c.fillRect(x0, Math.min(y, zero), Math.max(1, x1 - x0), Math.max(1, Math.abs(y - zero)));
  });
}

/** A straight arrow between two pixels, with a head that fits to its length. */
export function arrow(c, [x0, y0], [x1, y1], color, width = 2.5) {
  const size = Math.hypot(x1 - x0, y1 - y0);
  if (size < 0.5) return;
  const head = Math.min(4 * width, 0.5 * size);
  const [u, v] = [(x1 - x0) / size, (y1 - y0) / size];
  c.strokeStyle = c.fillStyle = color;
  c.lineWidth = width;
  c.lineCap = "round";
  c.beginPath();
  c.moveTo(x0, y0);
  c.lineTo(x1 - u * head * 0.8, y1 - v * head * 0.8);
  c.stroke();
  c.beginPath();
  c.moveTo(x1, y1);
  c.lineTo(x1 - u * head - v * head * 0.45, y1 - v * head + u * head * 0.45);
  c.lineTo(x1 - u * head + v * head * 0.45, y1 - v * head - u * head * 0.45);
  c.fill();
}

export function circle(c, x, y, r, { stroke, fill, width = 1 }) {
  c.beginPath();
  c.arc(x, y, r, 0, 7);
  if (fill) {
    c.fillStyle = fill;
    c.fill();
  }
  if (stroke) {
    c.strokeStyle = stroke;
    c.lineWidth = width;
    c.stroke();
  }
}

/** A small headline inside of a canvas. */
export const heading = (plot, x, y, text, color = colors.muted) => plot.label(x, y, text, { color, size: 13 });

export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
