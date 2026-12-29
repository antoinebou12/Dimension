// What both wind demos share: short lines that drift with the air, and names for the speed of the wind.

import { colors, fade } from "./view.js";
import { groups } from "./fields.js";

/** The scale of Beaufort: up to which speed in m/s each name goes. */
const NAMES = [
  [0.5, "calm"], [3.3, "a light breeze"], [7.9, "a breeze"], [13.8, "a strong breeze"], [20.7, "a gale"],
  [28.4, "a storm"], [32.6, "a violent storm"], [Infinity, "a hurricane"],
];
export const windName = (speed) => NAMES.find(([limit]) => speed < limit)[1];

/** Short lines that drift with the air inside of a box. */
export class Streaks {
  /** `low` and `high` are the corners of the box, and `seconds` is how far back in time a line goes. */
  constructor(count, low, high, seconds = 0.05) {
    Object.assign(this, { low, high, seconds });
    this.places = new Float64Array(3 * count);
    this.lives = new Float32Array(count);
    for (let i = 0; i < count; i++) this.start(i, Math.random());
  }

  start(i, life = 0) {
    for (let k = 0; k < 3; k++) this.places[3 * i + k] = this.low[k] + Math.random() * (this.high[k] - this.low[k]);
    this.lives[i] = life;
  }

  /** `air` gives the velocities of the air at places, three numbers each. */
  move(dt, air) {
    const { places, lives, low, high } = this;
    this.speeds = air(places);
    for (let i = 0; i < lives.length; i++) {
      lives[i] += dt / 1.6;
      let inside = lives[i] < 1;
      for (let k = 0; k < 3; k++) {
        const at = (places[3 * i + k] += dt * this.speeds[3 * i + k]);
        inside &&= at > low[k] - 0.3 && at < high[k] + 0.3;
      }
      if (!inside) this.start(i);
    }
  }

  draw(view, { lift = 0, color = colors.s1, strength = 0.55 } = {}) {
    if (!this.speeds) return;
    const speeds = groups(this.speeds, 3);
    groups(this.places, 3).forEach((at, i) => {
      const tail = at.map((x, k) => x - this.seconds * speeds[i][k]);
      // Each line appears and goes away slowly.
      const alpha = strength * Math.sin(Math.PI * Math.min(1, this.lives[i]));
      if (alpha > 0.02) view.line(tail, at, fade(color, alpha), 1.6, { lift });
    });
  }
}
