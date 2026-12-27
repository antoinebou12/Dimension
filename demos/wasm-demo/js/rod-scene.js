// A rod of `RodLab` as a tube with a stripe, and hands that bring its ends to a place.

import { colors } from "./view.js";
import { Tube } from "./shapes.js";
import { length, normalize, rotate, scale, sub, vectors } from "./math.js";

/** Young's modulus, Poisson's ratio, density and yield stress of rubber. */
export const RUBBER = [2e6, 0.45, 1100, Infinity];

export class RodScene {
  constructor(lab, solids, radius) {
    Object.assign(this, { lab, solids });
    this.count = lab.points().length / 3;
    this.tube = new Tube(this.count, radius, 16);
  }

  points() {
    return vectors(this.lab.points());
  }

  /** The direction of the stripe at each point: the mean of the two pieces that meet there. */
  sides() {
    const flat = this.lab.turns();
    const side = (i) => rotate([...flat.subarray(4 * i, 4 * i + 4)], [0, 1, 0]);
    const last = this.count - 2;
    return Array.from({ length: this.count }, (_, i) => {
      const [a, b] = [side(Math.max(0, i - 1)), side(Math.min(last, i))];
      return normalize([a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
    });
  }

  /** What `Solids` draws. */
  item(color = colors.s1, stripe = colors.s2) {
    this.tube.move(this.points(), null, this.sides());
    return { mesh: this.tube, color, core: stripe };
  }

  /** Moves a held point towards a place, with a largest speed, within the next `time`. */
  lead(point, target, time, fastest = 1) {
    const way = sub(target, this.points()[point]);
    const speed = Math.min(fastest, length(way) / time);
    this.lab.hold(point, scale(normalize(way), speed));
  }

  free() {
    this.solids.free(this.tube);
    this.lab.free();
  }
}
