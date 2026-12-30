// A landscape seen from above, with bands of equal height. For the pages about optimization.

import { colors, mix, rgb } from "./view.js";
import { table } from "./fields.js";
import { Pixels } from "./pixels.js";
import { banded, blockShape } from "./ground.js";

const BANDS = 16;
/** Corners of the ground in 3D along its longer side. */
const CORNERS = 120;

/** What each landscape shows: its middle, and how far the picture goes at least. */
export const LANDS = {
  banana: { name: "Banana valley", target: [0, 1, 0], fit: [2, 1.45] },
  four: { name: "Four valleys", target: [0, 0, 0], fit: [5.2, 5.2] },
  valley: { name: "Long valley", target: [0, 0, 0], fit: [5, 2.1] },
  hills: { name: "Hills and dips", target: [0, 0, 0], fit: [2.6, 1.9] },
};
export const landOptions = (...names) => names.map((name) => [name, LANDS[name].name]);

/** Colors from the lowest to the highest place. */
export const heights = () => table(mix(colors.stage, colors.s1, 0.5), mix(colors.stage, colors.s1, 0.14), colors.stage);

/** The same for the ground in 3D, which has to stand out from the page also at its highest places. */
export function landHeights() {
  // Blue lines have to stay visible on it.
  const dark = rgb(colors.stage)[1] < 128;
  return table(...(dark ? [0.52, 0.32, 0.18] : [0.72, 0.42, 0.2]).map((part) => mix(colors.stage, colors.s1, part)));
}

export class Relief {
  /** `landscapeShades` is only for `sheet`, and `palette()` for other colors. */
  constructor(view, landscapePicture, { landscapeShades, palette } = {}) {
    Object.assign(this, { view, landscapePicture, landscapeShades, palette, known: "" });
  }

  /** Changes the landscape and moves the view there. `narrow` only matters for the long valley. */
  show(name, narrow = 1, { target, fit } = LANDS[name]) {
    Object.assign(this, { name, narrow });
    Object.assign(this.view, { target, fit });
    this.view.resize();
  }

  /** Left, lower, right and upper end of what the view shows. */
  get area() {
    const { width, height, scale, target } = this.view;
    const [x, y] = [width / 2 / scale, height / 2 / scale];
    return new Float64Array([target[0] - x, target[1] - y, target[0] + x, target[1] + y]);
  }

  /** The cells of the ground in 3D: their area, columns and rows. Their middles reach the edge. */
  get grid() {
    const [left, bottom, right, top] = this.view.land;
    const [wide, high] = [right - left, top - bottom];
    const [columns, rows] = [wide, high].map((v) => Math.max(8, Math.round((CORNERS * v) / Math.max(wide, high))));
    const [dx, dy] = [wide / (columns - 1) / 2, high / (rows - 1) / 2];
    return [new Float64Array([left - dx, bottom - dy, right + dx, top + dy]), columns, rows];
  }

  draw() {
    const { view, name, narrow } = this;
    if (view.solid) {
      view.setShape([name, narrow, ...view.land].join(), () => {
        const [area, columns, rows] = this.grid;
        return blockShape(view.land, columns, rows, this.landscapePicture(name, narrow, area, columns, rows));
      });
      view.drawShape(banded((this.palette ?? landHeights)(), BANDS));
      return;
    }
    const [columns, rows] = [Math.min(1000, Math.round(view.width)), Math.min(1000, Math.round(view.height))];
    const key = [name, narrow, columns, rows, colors.stage].join();
    if (key !== this.known) {
      this.known = key;
      const values = this.landscapePicture(name, narrow, this.area, columns, rows);
      const palette = (this.palette ?? heights)();
      this.pixels = new Pixels(columns, rows).paint((i) => {
        const band = Math.min(BANDS - 1, Math.floor(values[i] * BANDS)) / (BANDS - 1);
        return palette.subarray(3 * Math.round(255 * band), 3 * Math.round(255 * band) + 3);
      });
    }
    view.push(-1e5, (c) => this.pixels.draw(c, 0, 0, view.width, view.height, { smooth: true }));
  }

  /** Draws a second function above the ground in 3D, from `rows` rows of places with x, y and height. */
  sheet(numbers, rows, color, options) {
    const { view, name, narrow } = this;
    if (!view.solid) return;
    const places = Array.from({ length: numbers.length / 3 }, (_, i) => numbers.subarray(3 * i, 3 * i + 3));
    const shades = this.landscapeShades(name, narrow, ...this.grid, Float64Array.from(places, ([, , height]) => height));
    view.sheet(places.map(([x, y], i) => view.above(x, y, Math.max(-0.12, Math.min(1.25, shades[i])))), rows, color, options);
  }

  /** Keeps a place inside of the picture. */
  inside([x, y]) {
    const [left, bottom, right, top] = this.view.solid ? this.view.land : this.area;
    const near = (v, a, b) => Math.max(a + 0.02 * (b - a), Math.min(b - 0.02 * (b - a), v));
    return [near(x, left, right), near(y, bottom, top)];
  }
}
