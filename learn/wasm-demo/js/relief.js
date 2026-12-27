// A landscape seen from above, with bands of equal height. For the pages about optimization.

import { colors, mix } from "./view.js";
import { table } from "./fields.js";
import { Pixels } from "./pixels.js";

const BANDS = 16;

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

export class Relief {
  constructor(view, landscapePicture) {
    Object.assign(this, { view, landscapePicture, known: "" });
  }

  /** Changes the landscape and moves the view there. `narrow` only matters for the long valley. */
  show(name, narrow = 1) {
    Object.assign(this, { name, narrow });
    const { target, fit } = LANDS[name];
    Object.assign(this.view, { target, fit });
    this.view.resize();
  }

  /** Left, lower, right and upper end of what the view shows. */
  get area() {
    const { width, height, scale, target } = this.view;
    const [x, y] = [width / 2 / scale, height / 2 / scale];
    return new Float64Array([target[0] - x, target[1] - y, target[0] + x, target[1] + y]);
  }

  draw() {
    const { view, name, narrow } = this;
    const [columns, rows] = [Math.min(1000, Math.round(view.width)), Math.min(1000, Math.round(view.height))];
    const key = [name, narrow, columns, rows, colors.stage].join();
    if (key !== this.known) {
      this.known = key;
      const values = this.landscapePicture(name, narrow, this.area, columns, rows);
      const palette = heights();
      this.pixels = new Pixels(columns, rows).paint((i) => {
        const band = Math.min(BANDS - 1, Math.floor(values[i] * BANDS)) / (BANDS - 1);
        return palette.subarray(3 * Math.round(255 * band), 3 * Math.round(255 * band) + 3);
      });
    }
    view.push(-1e5, (c) => this.pixels.draw(c, 0, 0, view.width, view.height, { smooth: true }));
  }

  /** Keeps a place inside of the picture. */
  inside([x, y]) {
    const [left, bottom, right, top] = this.area;
    const near = (v, a, b) => Math.max(a + 0.02 * (b - a), Math.min(b - 0.02 * (b - a), v));
    return [near(x, left, right), near(y, bottom, top)];
  }
}
