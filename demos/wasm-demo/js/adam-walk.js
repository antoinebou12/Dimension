// What the demos about Adam share: a walk through the long valley, and its way on the ground.

import { colors, fade } from "./view.js";
import { groups, strokePath } from "./fields.js";

export const USUAL = { keepSlope: 0.9, keepSquare: 0.999, measure: true, correct: true };

/** A number with a real minus sign and without a tail of digits. */
export const plain = (v, n = 2) => (Math.abs(v) < 0.005 ? "0" : String(Number(v.toPrecision(Math.abs(v) >= 10 ** n ? 3 : n)))).replace("-", "−");
/** A part from 0 to 1. */
export const percent = (v) => `${Number((100 * v).toFixed(2))}%`;

/** All stops of a walk. For two axes, there is a list with one number for each. */
export function walk({ adamWalk }, { narrow, start, rate, keepSlope, keepSquare, measure, correct, noise = 0, seed = 1, steps }) {
  const rule = Float64Array.of(rate, keepSlope, keepSquare, Number(measure), Number(correct));
  return groups(adamWalk("valley", narrow, Float64Array.from(start), rule, noise, seed, steps), 15)
    .map(([x, y, height, g0, g1, , , , , m0, m1, s0, s1, dx, dy]) =>
      ({ place: [x, y], height, slope: [g0, g1], mean: [m0, m1], size: [s0, s1], step: [dx, dy] }));
}

/** The way until now, faintly the rest of it, and a dot at the present place. */
export function drawWay(view, stops, now, color, { lift = 0, width = 2.5, dots = 40 } = {}) {
  const places = stops.map(({ place }) => place);
  const at = Math.min(now, places.length - 1);
  strokePath(view, places.slice(at), fade(color, 0.22), 1.5, { lift, cut: true });
  strokePath(view, places.slice(0, at + 1), color, width, { lift: lift + 1, cut: true });
  places.slice(1, Math.min(at, dots)).forEach((p) => view.dot([...p, 0], 3, color, { lift: lift + 2 }));
  view.dot([...places[at], 0], 7, color, { lift: lift + 3 });
}

/** The lowest point as a cross with its name. */
export function drawGoal(view) {
  const [x, y] = view.project([0, 0, 0]);
  view.push(9e2, (c) => {
    for (const [color, width] of [[colors.stage, 6], [colors.ink, 2.5]]) {
      c.beginPath();
      c.moveTo(x - 5, y - 5);
      c.lineTo(x + 5, y + 5);
      c.moveTo(x - 5, y + 5);
      c.lineTo(x + 5, y - 5);
      c.lineCap = "round";
      c.strokeStyle = color;
      c.lineWidth = width;
      c.stroke();
    }
  });
  view.text([0, 0, 0], "Lowest point", { dx: 11, dy: 19 });
}
