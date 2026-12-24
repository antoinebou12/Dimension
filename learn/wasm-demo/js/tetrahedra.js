// Helpers for the pictures of tetrahedra.

import { vectors } from "./math.js";

/** The four corners of every tetrahedron. */
export function solids(mesh) {
  const points = vectors(mesh.positions);
  const { indices } = mesh;
  return Array.from({ length: indices.length / 4 }, (_, i) => [0, 1, 2, 3].map((k) => points[indices[4 * i + k]]));
}

export const middle = (corners) => [0, 1, 2].map((k) => corners.reduce((s, p) => s + p[k], 0) / corners.length);
