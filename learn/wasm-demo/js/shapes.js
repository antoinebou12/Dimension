// Meshes for `Solids`: boxes, rods with round ends, wheels with teeth, bolts, and tubes that move.

import { solid } from "./solids.js";
import { add, cross, dot, normalize, scale, sub } from "./math.js";

const TURN = 2 * Math.PI;

/** A box around the origin, given by half of its sides. */
export function boxShape([x, y, z]) {
  const points = Array.from({ length: 8 }, (_, i) => [i & 1 ? x : -x, i & 2 ? y : -y, i & 4 ? z : -z]);
  const faces = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
  return solid(points, faces.flatMap(([a, b, c, d]) => [a, b, c, a, c, d]));
}

/** A rod with round ends along the x axis. `half` is half of the distance between both ends. */
export function rodShape(half, radius, rings = 8, sectors = 20) {
  const points = [];
  for (let i = 0; i <= 2 * rings + 1; i++) {
    const second = i > rings;
    const a = (Math.PI * (second ? i - 1 : i)) / (2 * rings);
    for (let j = 0; j < sectors; j++) {
      const b = (TURN * j) / sectors;
      points.push([
        (second ? half : -half) - radius * Math.cos(a),
        radius * Math.sin(a) * Math.cos(b),
        radius * Math.sin(a) * Math.sin(b),
      ]);
    }
  }
  return solid(points, between(2 * rings + 1, sectors));
}

/** The triangles between rings of points that follow each other. */
function between(rings, sectors) {
  const triangles = [];
  for (let i = 0; i < rings; i++) {
    for (let j = 0; j < sectors; j++) {
      const [a, b] = [i * sectors + j, i * sectors + ((j + 1) % sectors)];
      const [c, d] = [a + sectors, b + sectors];
      triangles.push(a, c, b, b, c, d);
    }
  }
  return triangles;
}

/** A disk of any outline around the z axis: `outline` has points [x, y], counterclockwise. */
export function diskShape(outline, half) {
  const n = outline.length;
  const points = [...outline.map(([x, y]) => [x, y, -half]), ...outline.map(([x, y]) => [x, y, half]), [0, 0, -half], [0, 0, half]];
  const triangles = [];
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    triangles.push(i, j, n + j, i, n + j, n + i, 2 * n, j, i, 2 * n + 1, n + i, n + j);
  }
  return solid(points, triangles);
}

/** Points on a circle. Six of them make a nut. */
export const circle = (radius, count = 32) =>
  Array.from({ length: count }, (_, i) => [radius * Math.cos((TURN * i) / count), radius * Math.sin((TURN * i) / count)]);

/** The outline of a wheel with teeth. `radius` is where it touches the next wheel. */
export function gearOutline(teeth, radius, height) {
  const profile = [[0, -1], [0.18, -1], [0.32, 1], [0.6, 1], [0.74, -1]];
  return Array.from({ length: teeth }, (_, i) => i).flatMap((i) =>
    profile.map(([part, side]) => {
      const angle = (TURN * (i + part - 0.46)) / teeth;
      const r = radius + 0.5 * height * side;
      return [r * Math.cos(angle), r * Math.sin(angle)];
    }),
  );
}

/** A bolt along the z axis, with a thread that rises by `lead` in each turn. */
export function boltShape(radius, half, lead) {
  const mesh = diskShape(circle(radius, 24), half);
  const lines = [];
  const steps = Math.ceil((2 * half) / Math.abs(lead)) * 24;
  for (let i = 0; i < steps; i++) {
    for (const k of [i, i + 1]) {
      const z = Math.min(half, -half + (Math.abs(lead) * k) / 24);
      const angle = Math.sign(lead) * ((z / Math.abs(lead)) * TURN);
      lines.push(1.01 * radius * Math.cos(angle), 1.01 * radius * Math.sin(angle), z);
    }
  }
  mesh.lines = new Float32Array([...mesh.lines, ...lines]);
  return mesh;
}

/**
 * A tube through points that move, with round ends. It has the fields that `Solids` needs of a mesh.
 */
export class Tube {
  /** `count` is the number of points. */
  constructor(count, radius, sectors = 12) {
    // Three small rings close each end.
    this.caps = [[1, 0], [0.7, 0.7], [0, 1]];
    this.rings = count + 2 * this.caps.length;
    Object.assign(this, { count, radius, sectors, lines: new Float32Array(0) });
    this.triangles = between(this.rings - 1, sectors);
    this.cuts = [];
    this.places = new Float64Array(3 * this.rings * sectors);
    this.normals = new Float64Array(3 * this.rings * sectors);
    this.faces = new Float32Array(7 * this.triangles.length);
  }

  /**
   * Takes over new points as vectors. `shares` may mix in the second color, from 0 to 1 for each.
   * With `sides`, a direction across the tube for each point, it shows how it is twisted: it gets a
   * stripe on this side.
   */
  move(points, shares, sides) {
    const { count, radius, sectors, caps } = this;
    const way = (i) => normalize(sub(points[Math.min(i + 1, count - 1)], points[Math.max(i - 1, 0)]));
    let side = null;
    let ring = 0;
    const put = (at, along, out, tilt) => {
      const other = cross(along, side);
      for (let j = 0; j < sectors; j++) {
        const [c, s] = [Math.cos((TURN * j) / sectors), Math.sin((TURN * j) / sectors)];
        const v = 3 * (ring * sectors + j);
        for (let k = 0; k < 3; k++) {
          const n = c * side[k] + s * other[k];
          this.places[v + k] = at[k] + out * radius * n;
          this.normals[v + k] = out * n + tilt * along[k];
        }
      }
      ring++;
    };
    for (let i = 0; i < count; i++) {
      const along = way(i);
      // The direction to the side follows the curve without turning around it.
      const last = sides?.[i] ?? side ?? (Math.abs(along[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]);
      side = normalize(sub(last, scale(along, dot(last, along))));
      if (i === 0) for (const [t, o] of [...caps].reverse()) put(add(points[0], scale(along, -t * radius)), along, o, -t);
      put(points[i], along, 1, 0);
      if (i === count - 1) for (const [t, o] of caps.map(([a, b]) => [b, a])) put(add(points[i], scale(along, t * radius)), along, o, t);
    }
    const { triangles, faces, places, normals } = this;
    const last = this.rings - 1;
    for (let k = 0; k < triangles.length; k++) {
      const [v, to] = [3 * triangles[k], 7 * k];
      for (let c = 0; c < 3; c++) {
        faces[to + c] = places[v + c];
        faces[to + 3 + c] = normals[v + c];
      }
      const at = Math.floor(triangles[k] / sectors) - caps.length;
      const share = shares ? shares[Math.max(0, Math.min(at, last - 2 * caps.length))] : 0;
      // Two of the stripes around the tube, where the number of the square tells the stripe.
      faces[to + 6] = sides && (Math.floor(k / 6) + 1) % sectors < 2 ? 1 : share;
    }
    this.moved = true;
  }

  /** Only needed without WebGL. */
  get points() {
    return Array.from({ length: this.places.length / 3 }, (_, i) => [...this.places.subarray(3 * i, 3 * i + 3)]);
  }
}
