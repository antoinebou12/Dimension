// Pictures of stability regions, for the demos of the page about stable steps.

import { colors, rgb } from "./view.js";
import { Pixels } from "./pixels.js";

/** Names of the methods in Rust and on the page. */
export const METHODS = [
  ["euler", "Explicit Euler"],
  ["midpoint", "Midpoint rule"],
  ["rk4", "Runge-Kutta 4"],
  ["symplectic", "Symplectic Euler"],
  ["leapfrog", "Leapfrog"],
  ["implicit", "Implicit Euler"],
  ["trapezoidal", "Trapezoidal rule"],
];

/** Colors the plane: blue where a step makes the solution smaller, orange where it grows. */
export function paintRegion(growth, columns, rows) {
  const pixels = new Pixels(columns, rows);
  const { data } = pixels.image;
  const [stage, inside, outside, ink] = [colors.stage, colors.s1, colors.s2, colors.ink].map(rgb);
  // Rounding errors must not draw a line through methods that keep the size exactly.
  const calm = (i) => growth[i] <= 1 + 1e-5;
  for (let i = 0; i < growth.length; i++) {
    const [x, y] = [i % columns, Math.floor(i / columns)];
    const here = calm(i);
    const border = here && ((x > 0 && !calm(i - 1)) || (x + 1 < columns && !calm(i + 1)) || (y > 0 && !calm(i - columns)) || (y + 1 < rows && !calm(i + columns)));
    const [color, part] = border ? [ink, 0.75]
      : here ? [inside, 0.2 + 0.5 * (1 - growth[i])]
      : [outside, Math.min(0.4, 0.08 + 0.12 * Math.log(growth[i]))];
    for (let k = 0; k < 3; k++) data[4 * i + k] = stage[k] + (color[k] - stage[k]) * part;
    data[4 * i + 3] = 255;
  }
  pixels.context.putImageData(pixels.image, 0, 0);
  return pixels;
}
