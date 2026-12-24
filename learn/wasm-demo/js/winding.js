// Meshes with parts that overlap or face inward, and pictures of their winding numbers.

import { colors, mix } from "./view.js";
import { mulAdd, sub } from "./math.js";

/** One mesh from several. A part with `inward` is turned inside out. Frees the parts. */
export function join(TriMesh, parts) {
  const [positions, indices] = [[], []];
  for (const { mesh, inward } of parts) {
    const first = positions.length / 3;
    for (const v of mesh.positions) positions.push(v);
    const t = mesh.indices;
    for (let i = 0; i < t.length; i += 3) indices.push(first + t[i], first + t[i + (inward ? 2 : 1)], first + t[i + (inward ? 1 : 2)]);
    mesh.free();
  }
  return new TriMesh(new Float32Array(positions), new Uint32Array(indices));
}

/** Blue above zero and orange below. Higher numbers are darker, or lighter on a dark page. */
export function numberColor(number) {
  const base = number < 0 ? colors.s2 : colors.s1;
  const size = Math.abs(number);
  return size < 1 ? mix(colors.stage, base, size) : mix(base, colors.ink, Math.min(0.7, 0.4 * (size - 1)));
}

/** A minus sign that is as wide as the plus sign. */
export const signed = (n) => (n > 0 ? `+${n}` : String(n).replace("-", "−"));
export const plain = (n) => String(n).replace("-", "−");

/** Splits the numbers of `Winding.rows` into stretches of a slice between the heights `low` and `high`. */
export function stretches(flat, low, high, count) {
  const step = (high - low) / count;
  const out = [];
  for (let i = 0; i < flat.length; i += 4) {
    const y = low + flat[i] * step;
    out.push({ row: flat[i], y0: y, y1: y + step, x0: flat[i + 1], x1: flat[i + 2], number: flat[i + 3] });
  }
  return out;
}

/** The same for the grid of `Winding.averages`, in 20 bands from 0 to 1. Values close to 0 are left out. */
export function bands(values, [x0, y0, x1, y1], columns, rows) {
  const [dx, dy] = [(x1 - x0) / columns, (y1 - y0) / rows];
  const out = [];
  for (let row = 0; row < rows; row++) {
    let last = null;
    for (let column = 0; column < columns; column++) {
      const number = Math.round(20 * values[row * columns + column]) / 20;
      const x = x0 + column * dx;
      if (last?.number === number) {
        last.x1 = x + dx;
      } else {
        last = { row, y0: y0 + row * dy, y1: y0 + (row + 1) * dy, x0: x, x1: x + dx, number };
        if (Math.abs(number) > 0.17) out.push(last);
      }
    }
  }
  return out;
}

/** Draws stretches on the plane z = 0. `paint(number)` returns a color, or null to leave it out. */
export function drawSlice(view, slice, paint = numberColor, lift = 0) {
  const known = new Map();
  for (const { x0, x1, y0, y1, number } of slice) {
    if (!known.has(number)) known.set(number, paint(number));
    const color = known.get(number);
    // The outline closes the hairline between two rows.
    if (color) view.polygon([[x0, y0, 0], [x1, y0, 0], [x1, y1, 0], [x0, y1, 0]], { fill: color, stroke: color, width: 1.2, lift });
  }
}

/** Text on a small plate next to a point, which stays readable on every color. */
export function tag(view, p, text, { dx = 0, dy = 0, color = colors.ink, lift = 1e3 } = {}) {
  const [x, y, z] = view.project(p);
  view.push(z + lift, (c) => {
    c.font = "600 13px system-ui, sans-serif";
    const width = c.measureText(text).width + 10;
    c.beginPath();
    c.roundRect(x + dx - width / 2, y + dy - 10, width, 20, 5);
    c.fillStyle = colors.stage;
    c.fill();
    c.strokeStyle = color;
    c.lineWidth = 1;
    c.stroke();
    c.textAlign = "center";
    c.textBaseline = "middle";
    c.fillStyle = colors.ink;
    c.fillText(text, x + dx, y + dy + 1);
    c.textBaseline = "alphabetic";
  });
}

/** For each winding number, a point with much space around it, to write the number there. */
export function labelSpots(slice) {
  const rows = new Map();
  for (const s of slice) rows.set(s.row, [...(rows.get(s.row) ?? []), s]);
  const best = new Map();
  for (const s of slice) {
    const x = (s.x0 + s.x1) / 2;
    const same = (row) => rows.get(row)?.some((o) => o.number === s.number && o.x0 < x && x < o.x1);
    let [up, down] = [0, 0];
    while (same(s.row + up + 1)) up++;
    while (same(s.row - down - 1)) down++;
    const space = Math.min(s.x1 - s.x0, 2 * Math.min(up, down) * (s.y1 - s.y0));
    if (space > (best.get(s.number)?.space ?? 0)) best.set(s.number, { space, at: [x, (s.y0 + s.y1) / 2, 0] });
  }
  return [...best].map(([number, { at }]) => ({ number, at }));
}

/** Cuts a mesh at z = 0: the faces on both sides, and the line where they were joined. */
export function cutOpen(points, triangles) {
  const sides = { back: [], front: [] };
  const line = [];
  for (let i = 0; i < triangles.length; i += 3) {
    const t = [points[triangles[i]], points[triangles[i + 1]], points[triangles[i + 2]]];
    const cut = [];
    const [back, front] = [[], []];
    t.forEach((p, k) => {
      const q = t[(k + 1) % 3];
      if (p[2] <= 0) back.push(p);
      if (p[2] >= 0) front.push(p);
      if (p[2] * q[2] < 0) {
        const between = mulAdd(p, sub(q, p), p[2] / (p[2] - q[2]));
        back.push(between);
        front.push(between);
        cut.push(between);
      } else if (p[2] === 0) {
        cut.push(p);
      }
    });
    if (back.length > 2) sides.back.push(back);
    if (front.length > 2) sides.front.push(front);
    if (cut.length === 2) line.push(cut);
  }
  return { ...sides, line };
}
