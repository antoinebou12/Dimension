// A plot on a canvas: a rectangle with its own scale for x and y, for curves, bars and handles.

import { colors } from "./view.js";
import { digits } from "./ui.js";

/** Round numbers between two values. */
export function ticks(lo, hi, count = 5) {
  const raw = (hi - lo) / count;
  const base = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((m) => m * base).find((v) => v >= raw * 0.999);
  const out = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + 1e-9 * step; v += step) out.push(Number(v.toFixed(12)));
  return out;
}

export class Plot {
  /**
   * @param view the `View` of the canvas. Make a new plot for each picture, because its size changes.
   * @param x the values at the left and at the right end
   * @param y the values at the lower and at the upper end
   * @param box left, top, right and bottom in pixels. Negative numbers count from the other side.
   */
  constructor(view, { x, y, box = [44, 14, -14, -34], log = false }) {
    const [left, top, right, bottom] = box;
    const from = (v, size) => (v <= 0 ? size + v : v);
    Object.assign(this, { view, c: view.context, x, y, log, left, top });
    this.right = from(right, view.width);
    this.bottom = from(bottom, view.height);
    this.ends = log ? x.map(Math.log10) : x;
  }

  /** Pixels from a value. */
  px(v) {
    const [a, b] = this.ends;
    return this.left + (((this.log ? Math.log10(v) : v) - a) / (b - a)) * (this.right - this.left);
  }

  py(v) {
    return this.bottom - ((v - this.y[0]) / (this.y[1] - this.y[0])) * (this.bottom - this.top);
  }

  /** Values from pixels. */
  at(px, py) {
    const [a, b] = this.ends;
    const x = a + ((px - this.left) / (this.right - this.left)) * (b - a);
    return [this.log ? 10 ** x : x, this.y[0] + ((this.bottom - py) / (this.bottom - this.top)) * (this.y[1] - this.y[0])];
  }

  /** Grid lines with numbers, and names for both directions. */
  axes({ x = "", y = "", xs, ys, formatX = digits, formatY = digits, grid = true } = {}) {
    const { c, left, right, top, bottom } = this;
    const wide = right - left;
    for (const v of ys ?? ticks(...this.y, Math.max(2, Math.min(5, (bottom - top) / 45)))) {
      const at = this.py(v);
      if (grid) this.stroke([[left, at], [right, at]], colors.line, 1);
      this.label(left - 7, at + 4, formatY(v), { align: "right", color: colors.muted, light: true });
    }
    const all = xs ?? ticks(...this.x, Math.max(2, Math.min(8, wide / 70)));
    for (const v of all) this.label(this.px(v), bottom + 16, formatX(v), { align: "center", color: colors.muted, light: true });
    this.stroke([[left, bottom], [right, bottom]], colors.muted, 1);
    if (x) this.label((left + right) / 2, bottom + 32, x, { align: "center", color: colors.muted, light: true });
    if (y) this.label(left, top - 6, y, { color: colors.muted, light: true });
    c.setLineDash([]);
  }

  /** A line through pixels. */
  stroke(pixels, color, width = 2, dash = []) {
    const { c } = this;
    c.beginPath();
    pixels.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.setLineDash(dash);
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = c.lineCap = "round";
    c.stroke();
    c.setLineDash([]);
  }

  /** A line through values. */
  line(points, color, width = 2, dash = []) {
    this.stroke(points.map(([x, y]) => [this.px(x), this.py(y)]), color, width, dash);
  }

  /** The area between two curves with the same x, given as [x, low, high]. */
  band(points, fill) {
    const { c } = this;
    c.beginPath();
    points.forEach(([x, , high], i) => (i ? c.lineTo(this.px(x), this.py(high)) : c.moveTo(this.px(x), this.py(high))));
    for (const [x, low] of [...points].reverse()) c.lineTo(this.px(x), this.py(low));
    c.closePath();
    c.fillStyle = fill;
    c.fill();
  }

  bar(x0, x1, low, high, fill) {
    const { c } = this;
    c.fillStyle = fill;
    c.fillRect(this.px(x0), this.py(high), Math.max(0.5, this.px(x1) - this.px(x0)), this.py(low) - this.py(high));
  }

  dot([x, y], radius, color, { ring = true } = {}) {
    const { c } = this;
    c.beginPath();
    c.arc(this.px(x), this.py(y), radius, 0, 7);
    if (ring) {
      c.strokeStyle = colors.stage;
      c.lineWidth = 3;
      c.stroke();
    }
    c.fillStyle = color;
    c.fill();
  }

  /** Text at a pixel, with an edge in the color of the background. */
  label(x, y, text, options) {
    label(this.c, x, y, text, options);
  }

  /** Draws only inside of the plot. */
  clip(draw) {
    const { c, left, right, top, bottom } = this;
    c.save();
    c.beginPath();
    c.rect(left, top, right - left, bottom - top);
    c.clip();
    draw();
    c.restore();
  }

  /** A handle for `draggable` of view.js. `move` gets the new values. */
  handle([x, y], move, reach = 40) {
    const { view } = this;
    const world = (px, py) => [(px - view.width / 2) / view.scale, (view.height / 2 - py) / view.scale, 0];
    return {
      at: world(this.px(x), this.py(y)),
      reach,
      move: ([wx, wy]) => move(...this.at(view.width / 2 + wx * view.scale, view.height / 2 - wy * view.scale)),
    };
  }
}

/** Text with an edge in the color of the background, so that it stays readable on lines. */
export function label(c, x, y, text, { color = colors.ink, align = "left", light = false, size = 13 } = {}) {
  c.font = `${light ? 400 : 600} ${light ? 12 : size}px system-ui, sans-serif`;
  c.textAlign = align;
  c.lineWidth = 4;
  c.lineJoin = "round";
  c.strokeStyle = colors.stage;
  c.strokeText(text, x, y);
  c.fillStyle = color;
  c.fillText(text, x, y);
}
