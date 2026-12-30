// Measured curves on a canvas: a scale with powers of ten to the right, bands for the middle half of the
// measurements, and the numbers under the pointer.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot, label } from "../../demos/js/plot.js";
import { h, stage } from "../../demos/js/ui.js";

const tens = (from, to) => {
  const out = [];
  for (let e = Math.ceil(Math.log10(from) - 1e-9); e <= Math.log10(to) + 1e-9; e++) out.push(10 ** e);
  return out;
};

/** 10,000 as 10K and 1,000,000 as 1M, for the numbers at an axis. */
export const short = (n) => (n >= 1e6 ? `${n / 1e6}M` : n >= 1e4 ? `${n / 1e3}K` : n.toLocaleString("en-US"));

export class Curves {
  /**
   * @param options `x` is the range to the right and `xName` its name, `yName` the name upwards. With
   *   `logY`, the scale upwards has powers of ten too. `format` writes a value and `formatX` a place.
   *   `ticks` are the numbers at the axis, or powers of ten.
   */
  constructor(root, { title, x, xName, yName, logY = false, format, formatX = short, ticks = null }) {
    Object.assign(this, { x, xName, yName, logY, format, formatX, ticks: ticks ?? tens(...x) });
    this.keys = h("ul", { class: "legend" });
    root.append(this.keys);
    this.canvas = stage(root, title, "curves");
    this.view = new View(this.canvas, { flat: true, orbit: false });
    this.curves = [];
    this.mark = null;
    this.pointer = null;
    this.canvas.addEventListener("pointermove", (event) => {
      this.pointer = event.clientX - this.canvas.getBoundingClientRect().left;
      this.view.dirty = true;
    });
    this.canvas.addEventListener("pointerleave", () => {
      this.pointer = null;
      this.view.dirty = true;
    });
  }

  /**
   * Each curve is `{ name, color, points, dash }` with points `[x, value, low, high]`. The optional
   * `mark` is `{ x, text }`, a line across the picture.
   */
  set(curves, mark = null) {
    this.curves = curves;
    this.mark = mark;
    this.view.dirty = true;
    this.keys.replaceChildren(...curves.map(({ name, color }) =>
      h("li", {}, h("i", { style: `background: var(--${color})` }), name)));
  }

  /** Draws if something changed. */
  frame() {
    if (!this.view.dirty) return;
    this.view.dirty = false;
    this.draw();
  }

  draw() {
    const { view, curves, logY, x } = this;
    view.clear();
    const all = curves.flatMap(({ points }) => points.flatMap((p) => p.slice(1)));
    const up = logY ? Math.log10 : (v) => v;
    let y = logY ? [-3, 2] : [0, 1];
    if (all.length) y = logY ? [Math.floor(up(Math.min(...all))), Math.ceil(up(Math.max(...all)))] : [0, 1.08 * Math.max(...all)];
    const plot = new Plot(view, { x, y, log: true, box: [logY ? 58 : 40, 26, -16, -40] });
    const xs = this.ticks;
    const every = Math.ceil((xs.length * 44) / Math.max(1, plot.right - plot.left));
    const options = { x: this.xName, y: this.yName, xs: xs.filter((_, i) => i % every === 0), formatX: short };
    if (logY) Object.assign(options, { ys: Array.from({ length: y[1] - y[0] + 1 }, (_, i) => y[0] + i), formatY: (v) => this.format(10 ** v) });
    plot.axes(options);
    for (const { points, color, dash } of curves) {
      const line = points.map(([at, value]) => [at, up(value)]);
      if (points[0]?.length > 2) plot.band(points.map(([at, , low, high]) => [at, up(low), up(high)]), fade(colors[color], 0.18));
      if (line.length > 1) plot.line(line, colors[color], 2, dash ? [6, 5] : []);
      for (const point of line) plot.dot(point, 2.6, colors[color], { ring: false });
    }
    if (this.mark) this.drawMark(plot);
    if (this.pointer != null) this.drawPointer(plot, up);
  }

  drawMark(plot) {
    const at = plot.px(this.mark.x);
    plot.stroke([[at, plot.top], [at, plot.bottom]], colors.ink, 1.5, [5, 4]);
    const right = at < (plot.left + plot.right) / 2;
    plot.label(at + (right ? 7 : -7), plot.top + 13, this.mark.text, { align: right ? "left" : "right" });
  }

  /** The numbers of all curves at the measured place that is nearest to the pointer. */
  drawPointer(plot, up) {
    const places = [...new Set(this.curves.flatMap(({ points }) => points.map(([at]) => at)))];
    if (!places.length) return;
    const away = (at) => Math.abs(plot.px(at) - this.pointer);
    const at = places.reduce((a, b) => (away(b) < away(a) ? b : a));
    const px = plot.px(at);
    plot.stroke([[px, plot.top], [px, plot.bottom]], colors.muted, 1);
    const found = this.curves.flatMap(({ points, color, name }) => {
      const point = points.find((p) => p[0] === at);
      return point ? [{ value: point[1], color, name }] : [];
    });
    for (const { value, color } of found) plot.dot([at, up(value)], 5, colors[color]);
    const lines = [[this.formatX(at), colors.ink], ...found.map(({ value, color }) => [this.format(value), colors[color]])];
    const right = px < (plot.left + plot.right) / 2;
    lines.forEach(([text, color], i) => label(plot.c, px + (right ? 9 : -9), plot.top + 34 + 17 * i, text, { color, align: right ? "left" : "right" }));
  }
}
