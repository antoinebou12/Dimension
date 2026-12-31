// What the demos about convex pieces share: colors for many pieces, and the pieces as bodies to draw.

import { colors, mix } from "./view.js";
import { solid } from "./solids.js";
import { unpack } from "./mesh.js";
import { add, scale } from "./math.js";

/** How to look at each solid so that it fills the stage. */
export const SOLIDS = {
  mug: { name: "Mug", target: [0, 0, 0], fit: [1.75, 1.2], yaw: 0.45, pitch: 0.5 },
  ring: { name: "Ring", target: [0, 0, 0], fit: [1.5, 1.15], yaw: 0.45, pitch: 0.75 },
  duck: { name: "Duck", target: [0, 0.3, 0], fit: [1.95, 1.35], yaw: 0.45, pitch: 0.25 },
  corner: { name: "Corner", target: [0, 0, 0], fit: [1.45, 1.15], yaw: -0.5, pitch: 0.35 },
};
export const NAMES = Object.entries(SOLIDS).map(([id, { name }]) => [id, name]);

/** Six tones of the theme, so that neighbors rarely look the same. */
export function tone(i) {
  const { s1, s2, s3 } = colors;
  return [s1, s2, s3, mix(s1, s3, 0.5), mix(s2, "#ffffff", 0.4), mix(s1, "#ffffff", 0.45)][i % 6];
}

/** A share as text, with one more digit where it is small. */
export const share = (x) => `${(100 * x).toFixed(Math.abs(x) < 0.0995 ? 1 : 0)} %`;

/** A mesh without lines at its edges, for solids whose triangles are not even. */
export const plain = (mesh) => ({ ...mesh, lines: new Float32Array(0) });

/** A mesh from WebAssembly, ready for `Solids`, with its middle. */
export function look(mesh) {
  const { points, triangles, volume } = unpack(mesh);
  const middle = scale(points.reduce(add, [0, 0, 0]), 1 / Math.max(1, points.length));
  return { mesh: solid(points, triangles), middle, volume, points };
}
