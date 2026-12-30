// What the demos about surfaces from points share: the places of the scanner, clouds of points, and a
// picture of a function in space, cut open at some height, with the triangles below the cut.

import { colors, diverging, mix } from "./view.js";
import { table } from "./fields.js";
import { skin } from "./surface.js";
import { clamp } from "./math.js";

/** Where the scanner stands, one place after the other. The first one is next to the reader. */
const PLACES = [[3, 2, 5], [-3.6, 2.2, -4.6], [-5.2, 1, 2.8], [5.2, 1.2, -2.8], [0.4, -6, 0.6], [0.4, 6, 0.6]];
export const MOST_PLACES = PLACES.length;
export const place = (i) => PLACES[i];

/** Scans a mesh from the first places. `noise` is a part of its length. */
export function scanFrom({ scanMesh }, mesh, places, count, noise) {
  return scanMesh(mesh, new Float32Array(PLACES.slice(0, places).flat()), count, noise * lengthOf(mesh.positions));
}

/** The longest side of the box around some points. */
export function lengthOf(flat) {
  let longest = 0;
  for (let k = 0; k < 3; k++) {
    let [low, high] = [Infinity, -Infinity];
    for (let i = k; i < flat.length; i += 3) [low, high] = [Math.min(low, flat[i]), Math.max(high, flat[i])];
    longest = Math.max(longest, high - low);
  }
  return longest;
}

const SHADES = 7;

/** Points on the screen, sorted into groups from far to near. */
function byDepth(view, flat, wanted) {
  const all = [];
  let [low, high] = [Infinity, -Infinity];
  for (let i = 0; i < flat.length / 3; i++) {
    if (!wanted(i)) continue;
    const p = view.project([flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]]);
    p.push(i);
    all.push(p);
    [low, high] = [Math.min(low, p[2]), Math.max(high, p[2])];
  }
  const groups = Array.from({ length: SHADES }, () => []);
  for (const p of all) groups[Math.min(SHADES - 1, Math.floor((SHADES * (p[2] - low)) / (high - low + 1e-9)))].push(p);
  return groups;
}

/** Draws many points at once, the far ones smaller and paler. */
export function drawDots(view, flat, color, { radius = 2.3, wanted = () => true, lift = 0 } = {}) {
  byDepth(view, flat, wanted).forEach((group, k) => {
    const near = (k + 1) / SHADES;
    view.push(lift + 0.01 * k, (c) => {
      c.beginPath();
      for (const [x, y] of group) {
        const r = radius * (0.6 + 0.4 * near);
        c.moveTo(x + r, y);
        c.arc(x, y, r, 0, 7);
      }
      c.fillStyle = mix(color, colors.stage, 0.72 * (1 - near));
      c.fill();
    });
  });
}

/**
 * Draws a small round plane at each point that faces the reader. `colorOf(i)` is its color, and
 * `spike(i)` the length of the line along its normal: only outward, or to both sides if `loose(i)`.
 */
export function drawPlanes(view, flat, normals, size, { colorOf, spike, loose }) {
  for (let i = 0; i < flat.length / 3; i++) {
    const p = [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
    const n = [normals[3 * i], normals[3 * i + 1], normals[3 * i + 2]];
    const facing = view.toView(p.map((v, k) => v + n[k])).map((v, k) => v - view.toView(p)[k]);
    if (facing[2] < 0.05) continue;
    const [x, y, z, scale] = view.project(p);
    const color = colorOf(i);
    const fill = view.shade(color, n);
    view.push(z, (c) => {
      c.beginPath();
      c.ellipse(x, y, size * scale, size * scale * facing[2], Math.atan2(-facing[1], facing[0]) + Math.PI / 2, 0, 7);
      c.fillStyle = fill;
      c.fill();
      c.strokeStyle = mix(fill, colors.stage, 0.45);
      c.lineWidth = 0.8;
      c.stroke();
    });
    const long = spike(i);
    if (!long) continue;
    const from = loose(i) ? p.map((v, k) => v - long * n[k]) : p;
    view.line(from, p.map((v, k) => v + long * n[k]), mix(color, colors.ink, 0.6), 1.3, { lift: 0.5 * size });
  }
}

/** Colors for a function, from outside through the surface to inside. */
export const insideTable = () => table(diverging(0.6), colors.mid, diverging(-0.75));

/** The colors for a function in the first half, and those for the triangles in the other one. */
export function twoTables(surface) {
  const [slice, faces] = [insideTable(), surface];
  const out = new Uint8Array(768);
  for (let i = 0; i < 128; i++) {
    out.set(slice.subarray(6 * i, 6 * i + 3), 3 * i);
    out.set(faces.subarray(6 * i, 6 * i + 3), 3 * (128 + i));
  }
  return out;
}

/** The place of a number from 0 to 1 in the second half of these colors. */
const onSurface = (v) => 0.51 + 0.48 * clamp(v, 0, 1);

/** A function in space with its surface, ready to be cut at any height. */
export class CutField {
  /** Takes over the field and frees it later. `values(positions)` colors the corners from 0 to 1. */
  constructor(field, mesh, values = () => null) {
    this.field = field;
    [this.cells, this.min, this.cell, this.level] = [[...field.cells], [...field.min], field.cell, field.level];
    this.skin = skin(mesh);
    this.values = values(this.skin.positions);
    const { positions, triangles } = this.skin;
    // Triangles from low to high, so that the first ones are all below a cut.
    const height = (t) => Math.max(...[0, 1, 2].map((k) => positions[3 * triangles[3 * t + k] + 1]));
    const order = Array.from({ length: triangles.length / 3 }, (_, t) => [height(t), t]).sort((a, b) => a[0] - b[0]);
    this.heights = order.map(([h]) => h);
    this.sorted = new Uint32Array(order.flatMap(([, t]) => [...triangles.subarray(3 * t, 3 * t + 3)]));
  }

  free() {
    this.field.free();
  }

  heightOf(layer) {
    return this.min[1] + layer * this.cell;
  }

  /** The layer closest to a height. */
  layerAt(height) {
    return clamp(Math.round((height - this.min[1]) / this.cell), 0, this.cells[1]);
  }

  /** From 0 far outside through 0.5 at the surface to 1 inside, for a value of the function. */
  shade(v, reach) {
    if (reach) return clamp(0.5 + (0.5 * (v - this.level)) / reach, 0, 1);
    return clamp(v < this.level ? (0.5 * v) / this.level : 0.5 + (0.5 * (v - this.level)) / (1 - this.level), 0, 1);
  }

  /**
   * Puts the function at one layer and the triangles below it on a `Surface`. Without a layer, it
   * is the whole surface alone. `least` leaves out what is farther outside. For a distance, `reach`
   * is the one with the strongest color.
   */
  show(surface, { layer = null, least = 0, faces = true, reach = 0 } = {}) {
    const { positions, normals, count } = this.skin;
    const colorsOf = (i) => onSurface(this.values ? this.values[i] : 0.5);
    if (layer === null) {
      surface.setSkin({ ...this.skin });
      surface.setValues(Float32Array.from({ length: count }, (_, i) => colorsOf(i)));
      return [];
    }
    const [nx, , nz] = this.cells.map((n) => n + 1);
    const slice = this.field.slice(layer);
    const y = this.heightOf(layer);
    const all = { positions: new Float32Array(3 * (count + nx * nz)), normals: new Float32Array(3 * (count + nx * nz)) };
    all.positions.set(positions);
    all.normals.set(normals);
    const values = new Float32Array(count + nx * nz);
    for (let i = 0; i < count; i++) values[i] = colorsOf(i);
    const shown = slice.map((v) => this.shade(v, reach));
    for (let i = 0; i < slice.length; i++) {
      all.positions.set([this.min[0] + (i % nx) * this.cell, y, this.min[2] + Math.floor(i / nx) * this.cell], 3 * (count + i));
      all.normals[3 * (count + i) + 1] = 0.35;
      values[count + i] = 0.004 + 0.486 * (Number.isFinite(slice[i]) ? shown[i] : 0);
    }
    const sheet = [];
    for (let z = 0; z + 1 < nz; z++) {
      for (let x = 0; x + 1 < nx; x++) {
        const corners = [z * nx + x, z * nx + x + 1, (z + 1) * nx + x + 1, (z + 1) * nx + x];
        if (corners.some((i) => !Number.isFinite(slice[i])) || corners.every((i) => shown[i] < least)) continue;
        const [a, b, c, d] = corners.map((i) => count + i);
        sheet.push(a, c, b, a, d, c);
      }
    }
    const below = faces ? this.heights.findLastIndex((h) => h <= y + 1e-4) + 1 : 0;
    all.triangles = new Uint32Array(3 * below + sheet.length);
    all.triangles.set(this.sorted.subarray(0, 3 * below));
    all.triangles.set(sheet, 3 * below);
    all.count = values.length;
    surface.setSkin(all);
    surface.setValues(values);
    return this.outline(layer);
  }

  /** The line where the surface goes through a layer, as pieces for `Surface.draw`. */
  outline(layer) {
    const line = this.field.sliceLine(layer);
    const y = this.heightOf(layer);
    return Array.from({ length: line.length / 4 }, (_, i) => [[line[4 * i], y, line[4 * i + 1]], [line[4 * i + 2], y, line[4 * i + 3]]]);
  }
}

/** The sides of triangles that have no neighbor, as pieces of line. */
export function borders({ positions, triangles }) {
  const open = new Map();
  for (let i = 0; i < triangles.length; i++) {
    const [a, b] = [triangles[i], triangles[i % 3 === 2 ? i - 2 : i + 1]];
    if (!open.delete(`${b},${a}`)) open.set(`${a},${b}`, [a, b]);
  }
  return [...open.values()].map((side) => side.map((v) => [...positions.subarray(3 * v, 3 * v + 3)]));
}
