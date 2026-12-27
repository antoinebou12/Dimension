// Meshes for the page about sewn clothes, which `Solids` draws: the cloth with its threads, and the
// dress form.

import { ClothSkin } from "./cloth-skin.js";
import { solid } from "./solids.js";

/** Meters from one drawn thread to the next one. Real threads are a hundred times closer. */
const GRID = 0.03;

/**
 * Where the drawn threads cross the triangles. Each piece of a thread has two ends, and each end lies
 * on a side of a triangle: two particles and the way between them from 0 to 1.
 */
function threads(triangles, flat, grain) {
  const [sin, cos] = [Math.sin(grain), Math.cos(grain)];
  const ends = [];
  for (const [x, y] of [[cos, sin], [-sin, cos]]) {
    const at = (i) => (x * flat[2 * i] + y * flat[2 * i + 1]) / GRID;
    for (let i = 0; i < triangles.length; i += 3) {
      const corners = [triangles[i], triangles[i + 1], triangles[i + 2]];
      const values = corners.map(at);
      for (let line = Math.ceil(Math.min(...values)); line <= Math.max(...values); line++) {
        const found = [];
        for (let k = 0; k < 3; k++) {
          const [a, b] = [values[k], values[(k + 1) % 3]];
          if (a <= line !== b <= line) found.push(corners[k], corners[(k + 1) % 3], (line - a) / (b - a));
        }
        if (found.length === 6) ends.push(...found);
      }
    }
  }
  return ends;
}

/** Cloth with two sides and lines along its threads. */
export class GarmentSkin extends ClothSkin {
  constructor(triangles, flat, grain, positions) {
    super(triangles, positions);
    this.ends = threads(triangles, flat, grain);
    this.move(positions);
  }

  show(on) {
    this.hidden = !on;
    this.move(this.positions);
  }

  move(positions, shares) {
    super.move(positions, shares);
    if (!this.ends) return;
    if (this.hidden) {
      this.lines = new Float32Array(0);
      return;
    }
    // Each line is drawn on both sides of the cloth.
    const { ends, normals } = this;
    const size = ends.length;
    if (this.lines.length !== 2 * size) this.lines = new Float32Array(2 * size);
    for (let k = 0; k < size; k += 3) {
      const [a, b, t] = [3 * ends[k], 3 * ends[k + 1], ends[k + 2]];
      for (let c = 0; c < 3; c++) {
        const place = positions[a + c] + t * (positions[b + c] - positions[a + c]);
        const out = 0.0018 * (normals[a + c] + t * (normals[b + c] - normals[a + c]));
        this.lines[k + c] = place + out;
        this.lines[size + k + c] = place - out;
      }
    }
  }
}

/** The stand of the dress form, a round pole around the middle. */
export function pole([low, high], radius, around = 16) {
  const points = [];
  for (const y of [low, high]) {
    for (let k = 0; k < around; k++) {
      const angle = (2 * Math.PI * k) / around;
      points.push([radius * Math.cos(angle), y, -radius * Math.sin(angle)]);
    }
  }
  const triangles = [];
  for (let k = 0; k < around; k++) {
    const [a, b] = [k, (k + 1) % around];
    triangles.push(a, b, b + around, a, b + around, a + around);
  }
  return solid(points, triangles);
}

/** The dress form from its outlines. `outline(height)` gives half of the straight part and the radius. */
export function dressForm([low, high], outline, rows = 44, around = 24) {
  const points = [];
  const ring = (y, [half, radius], scale = 1) => {
    // Two half circles with a straight part between them, counterclockwise seen from above.
    for (const side of [1, -1]) {
      for (let k = 0; k <= around; k++) {
        const angle = Math.PI * (k / around - 0.5) + (side > 0 ? 0 : Math.PI);
        points.push([scale * (side * half + radius * Math.cos(angle)), y, -scale * radius * Math.sin(angle)]);
      }
    }
  };
  const wide = 2 * (around + 1);
  ring(low, outline(low), 0.86);
  for (let i = 0; i <= rows; i++) {
    const y = low + ((high - low) * i) / rows;
    ring(i ? y : low + 0.008, outline(y));
  }
  ring(high + 0.012, outline(high), 0.75);
  const triangles = [];
  const count = rows + 3;
  for (let i = 0; i + 1 < count; i++) {
    for (let j = 0; j < wide; j++) {
      const [a, b] = [i * wide + j, i * wide + ((j + 1) % wide)];
      triangles.push(a, b, b + wide, a, b + wide, a + wide);
    }
  }
  // Lids at both ends.
  for (const [row, flip] of [[0, true], [count - 1, false]]) {
    for (let j = 1; j + 1 < wide; j++) {
      const [a, b, c] = [row * wide, row * wide + j, row * wide + j + 1];
      triangles.push(...(flip ? [a, c, b] : [a, b, c]));
    }
  }
  // The straight parts can have no length, and then two points are the same. Leave out what has no area.
  const area = (a, b, c) => {
    const [u, v] = [b, c].map((p) => points[p].map((x, k) => x - points[a][k]));
    return Math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]);
  };
  const kept = [];
  for (let i = 0; i < triangles.length; i += 3) {
    const t = triangles.slice(i, i + 3);
    if (area(...t) > 1e-9) kept.push(...t);
  }
  return solid(points, kept);
}
