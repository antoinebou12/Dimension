// Round shapes and colors for the pages about muscles.

import { colors, mix } from "./view.js";
import { add, clamp, scale, sub } from "./math.js";

/** A profile with a round end at both sides, as pairs of a distance and a radius. */
export const ball = (radius, middle = 0, steps = 10) =>
  Array.from({ length: steps + 1 }, (_, i) => {
    const angle = (Math.PI * i) / steps;
    return [middle - radius * Math.cos(angle), Math.max(1e-5, radius * Math.sin(angle))];
  });

export const tendon = () => mix("#f1e7cf", colors.stage, 0.1);
/** Light when it rests, and dark red when it is fully active. */
export const flesh = (active) => mix(mix(colors.bad, colors.stage, 0.55), mix(colors.bad, "#000000", 0.12), clamp(active, 0, 1));

/** Splits a flat array into points in the plane of the arm. */
export const places = (flat, z = 0) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], z]);

/** Places at even distances along a line, with softer corners. */
export function even(points, count) {
  const ends = [0];
  for (let i = 1; i < points.length; i++) ends.push(ends[i - 1] + Math.hypot(...sub(points[i], points[i - 1])));
  const all = ends.at(-1);
  const out = [];
  let k = 1;
  for (let i = 0; i < count; i++) {
    const at = (all * i) / (count - 1);
    while (k < points.length - 1 && ends[k] < at) k++;
    const part = (at - ends[k - 1]) / (ends[k] - ends[k - 1] || 1);
    out.push(add(scale(points[k - 1], 1 - part), scale(points[k], part)));
  }
  for (let round = 0; round < 4; round++) {
    const old = out.map((p) => [...p]);
    for (let i = 1; i + 1 < count; i++) out[i] = [0, 1, 2].map((d) => (old[i - 1][d] + 2 * old[i][d] + old[i + 1][d]) / 4);
  }
  return { points: out, all };
}
