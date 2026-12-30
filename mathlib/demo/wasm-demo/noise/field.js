// A part of the endless noise, as a map or in 3D. In 3D, it is a block of whole squares.

import { View, colors } from "../../demos/js/view.js";
import { Ground, blockShape } from "../../demos/js/ground.js";
import { Pixels } from "../../demos/js/pixels.js";

export const [COLUMNS, ROWS] = [4, 3];
/** Half of what the map shows, with a little more than the squares of the block. */
const HALF = [2.3, 1.72];
/** Pixels of the page for each pixel of the map. */
const COARSE = 2;

/** A number with its sign, and with a real minus. */
export const signed = (v, digits = 2) => {
  const text = Math.abs(v).toFixed(digits);
  return Number(text) === 0 ? text : `${v < 0 ? "−" : "+"}${text}`;
};

export class Field extends Ground {
  /** `steep` is the height in the picture, from 0 to 1, for one more unit of noise. `fine` is the number of cells for each square. */
  constructor(root, label, { steep, fine, ...options }) {
    super(root, label, { className: "tall", tall: ROWS / 2 / HALF[1], yaw: 0.42, pitch: 0.72, fit: HALF, ...options });
    Object.assign(this, { steep, fine });
    this.go([0, 0]);
    // A finger on a handle moves it, and elsewhere it scrolls the page.
    this.canvas.addEventListener("touchstart", (e) => this.busy && e.preventDefault(), { passive: false });
  }

  /** Shows the squares from this corner on. */
  go(corner) {
    this.corner = corner;
    this.target = [corner[0] + COLUMNS / 2, corner[1] + ROWS / 2, 0];
    this.resize();
  }

  get land() {
    const [x, y] = this.corner;
    return new Float64Array([x, y, x + COLUMNS, y + ROWS]);
  }

  /** The corners of the grid that the picture shows. */
  get corners() {
    const [left, bottom, right, top] = this.flat ? this.area : this.land;
    const out = [];
    for (let j = Math.ceil(bottom); j <= top; j++) for (let i = Math.ceil(left); i <= right; i++) out.push([i, j]);
    return out;
  }

  /** Keeps a place inside of the picture. */
  inside([x, y]) {
    const [left, bottom, right, top] = this.solid ? this.land : this.area.map((v, i) => (i < 2 ? Math.max : Math.min)(v, this.land[i]));
    return [Math.max(left + 0.02, Math.min(right - 0.02, x)), Math.max(bottom + 0.02, Math.min(top - 0.02, y))];
  }

  /** A place in the air where the noise would have this value. */
  at(x, y, value) {
    return this.above(x, y, 0.5 + this.steep * value);
  }

  /** The camera keeps its distance when the hills change. */
  get ends() {
    const [left, bottom, right, top] = this.land;
    return [[left, bottom], [right, bottom], [right, top], [left, top]].flatMap(([x, y]) => [[x, y, -0.08], [x, y, 0.72]]);
  }

  /** The level of 0 without any hills. */
  plate() {
    const { land } = this;
    const covers = (x, y) => x >= land[0] && x <= land[2] && y >= land[1] && y <= land[3];
    this.setShape(["plate", ...land].join(), () => ({ height: () => 0.5, covers, ends: this.ends }));
  }

  /** `picture(area, columns, rows)` gives the values, `palette` the colors, and `seen` how much of them is there. */
  hills(key, picture, palette, seen = 1) {
    if (this.flat) {
      const [w, high] = [this.width, this.height].map((v) => Math.round(v / COARSE));
      const now = [key, w, high, colors.stage, ...this.area].join();
      if (now !== this.painted) {
        this.painted = now;
        const values = picture(this.area, w, high);
        this.pixels = new Pixels(w, high).paint((i) => this.colorOf(palette, values[i]));
      }
      this.push(-1e5, (c) => {
        c.globalAlpha = seen;
        this.pixels.draw(c, 0, 0, this.width, this.height, { smooth: true });
        c.globalAlpha = 1;
      });
      return;
    }
    const { land, fine } = this;
    this.setShape([key, seen, ...land].join(), () => {
      const [columns, rows] = [COLUMNS * fine + 1, ROWS * fine + 1];
      const half = 0.5 / fine;
      const values = picture(land.map((v, i) => v + (i < 2 ? -half : half)), columns, rows);
      return { ...blockShape(land, columns, rows, values.map((v) => 0.5 + seen * this.steep * v)), ends: this.ends };
    });
    this.drawShape(palette);
  }

  /** Red, green and blue of a value. */
  colorOf(palette, value) {
    const i = 3 * Math.max(0, Math.min(255, Math.round(255 * (0.5 + this.steep * value))));
    return palette.subarray(i, i + 3);
  }

  /** The lines of the grid. */
  grid(color, width = 1) {
    const [left, bottom, right, top] = this.flat ? this.area : this.land;
    for (let i = Math.ceil(left); i <= right; i++) this.line([i, bottom, 0], [i, top, 0], color, width);
    for (let j = Math.ceil(bottom); j <= top; j++) this.line([left, j, 0], [right, j, 0], color, width);
  }

  /** A line or an arrow straight through the air, between two places from `at`. */
  straight(a, b, color, width, options) {
    View.prototype.line.call(this, a, b, color, width, options);
  }
  dart(a, b, color, width, lift) {
    View.prototype.arrow.call(this, a, b.map((v, i) => v - a[i]), color, width, lift);
  }
}
