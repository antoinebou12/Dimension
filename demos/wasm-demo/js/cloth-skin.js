// Meshes for the cloth demos, which `Solids` draws.

import { solid } from "./solids.js";
import { colors, mix } from "./view.js";
import { cross, normalize } from "./math.js";

/** The colors of dry and of wet cotton, for `ClothSkin.move` with the filling as the share. */
export const COTTON = () => ({ color: mix(colors.s2, "#ffffff", 0.6), core: mix(colors.s2, "#000000", 0.45) });

/**
 * Cloth with two sides: it takes the triangles of a sheet and draws each one twice, with the second
 * color on the back. It has the fields that `Solids` needs of a mesh.
 *
 * `half` is half of the thickness that it is drawn with. With `rim`, its border is closed, so that one
 * sees how thick it is. Such a sheet can not tear.
 */
export class ClothSkin {
  constructor(triangles, positions, { half = 0.0015, rim = false } = {}) {
    const count = triangles.length / 3;
    this.half = half;
    this.rim = rim ? border(triangles) : [];
    this.triangles = new Uint32Array(6 * count);
    this.cuts = Array.from({ length: 2 * count }, (_, i) => i >= count);
    this.faces = new Float32Array(42 * (count + this.rim.length));
    this.lines = new Float32Array(0);
    this.tear(triangles, positions);
  }

  /** Takes over triangles that have other particles as corners now, but not more triangles. */
  tear(triangles, positions, shares) {
    const count = triangles.length / 3;
    this.sheet = triangles;
    this.triangles.set(triangles);
    for (let i = 0; i < count; i++) {
      const [a, b, c] = triangles.subarray(3 * i, 3 * i + 3);
      this.triangles.set([a, c, b], 3 * (count + i));
    }
    this.normals = new Float32Array(positions.length);
    this.move(positions, shares);
  }

  /**
   * Takes over new positions, three numbers for each particle. `shares` may have a number from 0 to
   * 1 for each particle, which mixes the first color with the second one on both sides.
   */
  move(positions, shares) {
    const { sheet, normals, faces } = this;
    this.positions = positions;
    normals.fill(0);
    for (let i = 0; i < sheet.length; i += 3) {
      const [a, b, c] = [3 * sheet[i], 3 * sheet[i + 1], 3 * sheet[i + 2]];
      const [ux, uy, uz] = [positions[b] - positions[a], positions[b + 1] - positions[a + 1], positions[b + 2] - positions[a + 2]];
      const [vx, vy, vz] = [positions[c] - positions[a], positions[c + 1] - positions[a + 1], positions[c + 2] - positions[a + 2]];
      const [x, y, z] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
      for (const v of [a, b, c]) {
        normals[v] += x;
        normals[v + 1] += y;
        normals[v + 2] += z;
      }
    }
    for (let v = 0; v < normals.length; v += 3) {
      const size = Math.hypot(normals[v], normals[v + 1], normals[v + 2]) || 1;
      normals[v] /= size;
      normals[v + 1] /= size;
      normals[v + 2] /= size;
    }
    // The back uses the same corners with the normal turned around. A small shift along the normal
    // keeps the two sides apart.
    const back = 7 * sheet.length;
    const shift = this.half;
    for (let k = 0; k < this.triangles.length; k++) {
      const [v, to] = [3 * this.triangles[k], 7 * k];
      const side = to < back ? 1 : -1;
      for (let c = 0; c < 3; c++) {
        faces[to + c] = positions[v + c] + shift * side * normals[v + c];
        faces[to + 3 + c] = side * normals[v + c];
      }
      faces[to + 6] = shares ? shares[v / 3] : side > 0 ? 0 : 1;
    }
    this.close(shares);
    this.moved = true;
  }

  /** Joins both sides along the border: two triangles for each edge. */
  close(shares) {
    const { positions, normals, faces, half } = this;
    let to = 7 * this.triangles.length;
    for (const [i, j] of this.rim) {
      const [a, b] = [3 * i, 3 * j];
      const along = [0, 1, 2].map((c) => positions[b + c] - positions[a + c]);
      const out = normalize(cross(along, normals.subarray(a, a + 3)));
      for (const [v, side] of [[a, 1], [a, -1], [b, 1], [b, 1], [a, -1], [b, -1]]) {
        for (let c = 0; c < 3; c++) {
          faces[to + c] = positions[v + c] + half * side * normals[v + c];
          faces[to + 3 + c] = out[c];
        }
        faces[to + 6] = shares ? shares[v / 3] : 0;
        to += 7;
      }
    }
  }

  /** Only needed without WebGL. */
  get points() {
    return Array.from({ length: this.positions.length / 3 }, (_, i) => [...this.positions.subarray(3 * i, 3 * i + 3)]);
  }
}

/** The edges that belong to a single triangle, in the direction of this triangle. */
function border(triangles) {
  const edges = new Map();
  for (let k = 0; k < triangles.length; k++) {
    const [a, b] = [triangles[k], triangles[k % 3 === 2 ? k - 2 : k + 1]];
    if (!edges.delete(`${b} ${a}`)) edges.set(`${a} ${b}`, [a, b]);
  }
  return [...edges.values()];
}

/** A ball as a mesh, with its middle at the origin. */
export function sphere(radius, rings = 20, sectors = 36) {
  const points = [];
  for (let i = 0; i <= rings; i++) {
    for (let j = 0; j < sectors; j++) {
      const [a, b] = [(Math.PI * i) / rings, (2 * Math.PI * j) / sectors];
      points.push([radius * Math.sin(a) * Math.cos(b), radius * Math.cos(a), radius * Math.sin(a) * Math.sin(b)]);
    }
  }
  const triangles = [];
  for (let i = 0; i < rings; i++) {
    for (let j = 0; j < sectors; j++) {
      const [a, b] = [i * sectors + j, i * sectors + ((j + 1) % sectors)];
      const [c, d] = [a + sectors, b + sectors];
      if (i > 0) triangles.push(a, b, c);
      if (i + 1 < rings) triangles.push(b, d, c);
    }
  }
  return solid(points, triangles);
}
