// What the demos about firm water share: the methods, the dam, and how a tank looks.

import { View, colors, mix } from "./view.js";
import { stage } from "./ui.js";

/** Name for the program, name on the page, color. */
export const METHODS = [
  ["plain", "Plain SPH", "ink"],
  ["position", "PBF", "s2"],
  ["iisph", "IISPH", "s1"],
  ["dfsph", "DFSPH", "s3"],
];
const SPACING = 0.02;
const [WIDTH, HEIGHT] = [1.6, 0.8];
const SHADES = 24;
/** Water with this many times its energy from the start has exploded. */
const EXPLODED = 4;

/** A column of water in a tank, behind a dam that is gone. */
export function dam({ FirmWater }, method) {
  const water = new FirmWater(method, WIDTH, HEIGHT, SPACING);
  water.fill(0, 0, 0.4, 0.6);
  const start = water.energy();
  return { water, energy: () => water.energy() / start, exploded: () => !(water.energy() < EXPLODED * start) };
}

/** A tank that `draw` paints: one number for each particle, and a color for the numbers from 0 to 1. */
export function tank(root, label) {
  const canvas = stage(root, label);
  canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
  canvas.style.height = "auto";
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2, HEIGHT / 2] });
  return {
    draw(places, values, colorOf) {
      view.clear();
      const [left, floor, , scale] = view.project([0, 0, 0]);
      const radius = 0.5 * SPACING * scale;
      const paths = Array.from({ length: SHADES }, () => new Path2D());
      values.forEach((value, i) => {
        const shade = Math.max(0, Math.min(SHADES - 1, Math.floor(value * SHADES))) || 0;
        const [x, y] = [left + places[2 * i] * scale, floor - places[2 * i + 1] * scale];
        paths[shade].moveTo(x + radius, y);
        paths[shade].arc(x, y, radius, 0, 7);
      });
      paths.forEach((path, i) => {
        view.context.fillStyle = colorOf(i / (SHADES - 1));
        view.context.fill(path);
      });
    },
  };
}

/** Blue water that gets red where it is squeezed. */
export const squeezed = (t) => mix(colors.s1, colors.low, t);

export const percent = (x, n = 2) => `${(100 * x).toFixed(n)} %`;
