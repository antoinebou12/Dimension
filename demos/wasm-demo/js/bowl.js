// Bowls with two unknowns, ½ x · A x − b · x, and the height lines of functions that curve upwards.

import { colors, fade } from "./view.js";
import { strokePath } from "./fields.js";
import { bowlShape } from "./ground.js";
import { landHeights } from "./relief.js";

export class Bowl {
  /** `stretch` is how much steeper the short way is than the long one, and `tilt` turns the long one, in degrees. */
  constructor(stretch, tilt, bottom) {
    const [c, s] = [Math.cos((tilt * Math.PI) / 180), Math.sin((tilt * Math.PI) / 180)];
    const table = (long, short) => [long * c * c + short * s * s, (long - short) * c * s, (long - short) * c * s, long * s * s + short * c * c];
    /** `A`, row by row. */
    this.table = table(1, stretch);
    /** The table whose square is `A`. In the picture that it makes, the bowl is round. */
    this.root = table(1, Math.sqrt(stretch));
    this.bottom = bottom;
    /** `b`. */
    this.goal = times(this.table, bottom);
  }

  /** The height above the bottom. */
  height([x, y]) {
    const away = [x - this.bottom[0], y - this.bottom[1]];
    const slope = times(this.table, away);
    return 0.5 * (away[0] * slope[0] + away[1] * slope[1]);
  }
}

/** A table with two rows, times a point. */
export const times = ([a, b, c, d], [x, y]) => [a * x + b * y, c * x + d * y];

/**
 * The points where a function has this height, all around its lowest point. It has to curve upwards
 * everywhere. `shape` is a table that turns a circle into about the same shape as the line. Then the
 * points are close together at the narrow ends.
 */
export function heightLine(height, lowest, level, { count = 96, shape = [1, 0, 0, 1] } = {}) {
  return Array.from({ length: count + 1 }, (_, i) => {
    const angle = (2 * Math.PI * i) / count;
    const [c, s] = times(shape, [Math.cos(angle), Math.sin(angle)]);
    const at = (t) => [lowest[0] + t * c, lowest[1] + t * s];
    let [low, high] = [0, 1];
    while (height(at(high)) < level && high < 1e4) high *= 2;
    for (let k = 0; k < 22; k++) {
      const middle = 0.5 * (low + high);
      if (height(at(middle)) < level) low = middle;
      else high = middle;
    }
    return at(low);
  });
}

/** Writes next to a point, on the right side, or on the left one if the text would leave the stage there. */
export function note(view, place, text, { dx = 10, ...options } = {}) {
  view.context.font = "600 13px system-ui, sans-serif";
  const fits = view.project(place)[0] + dx + view.context.measureText(text).width < view.width - 4;
  view.text(place, text, { ...options, dx: fits ? dx : -dx, align: fits ? "left" : "right" });
}

/** A table that turns a circle into an ellipse with the same width in each direction as these points. */
function shapeOf(points, [x0, y0]) {
  let [xx, xy, yy] = [0, 0, 0];
  for (const [x, y] of points) {
    xx += (x - x0) ** 2;
    xy += (x - x0) * (y - y0);
    yy += (y - y0) ** 2;
  }
  // The square root of a symmetric table, as a lower triangle, with the size of a circle.
  const a = Math.sqrt(xx);
  const d = Math.sqrt(Math.max(1e-12, yy - (xy / a) ** 2));
  const size = Math.sqrt(xx + yy);
  return [a / size, 0, xy / a / size, d / size];
}

/**
 * Draws height lines that get wider like the ones of a round bowl, and in 3D the bowl itself, up to
 * the height `most` above its lowest place. `place` can move the points, and `back` undoes that.
 */
export function drawBowl(view, height, lowest, most, { place = (p) => p, back = (p) => p, count = 9 } = {}) {
  const base = height(lowest);
  if (view.solid) {
    const up = (x, y) => (height(back([x, y])) - base) / most;
    const [x, y] = place(lowest);
    // The same numbers at a few places mean the same bowl.
    const key = [x, y, ...view.area, up(x + 1, y), up(x, y + 1), up(x + 1, y + 1), up(x - 1, y - 0.5)].join();
    view.setShape(key, () => bowlShape(view.area, [x, y], up));
    view.drawShape(landHeights());
  }
  const shape = shapeOf(heightLine(height, lowest, base + most), lowest);
  for (let i = 1; i <= count; i++) {
    const points = heightLine(height, lowest, base + most * (i / count) ** 2, { count: 120, shape }).map(place);
    strokePath(view, points, fade(colors.ink, 0.42 - 0.03 * i), 1.2, { lift: -10, cut: true });
  }
}
