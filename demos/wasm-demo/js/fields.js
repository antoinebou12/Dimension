// What the pages about fields share: color tables for the pictures from Rust, and flat arrays.

import { colors, rgb } from "./view.js";

/** 256 colors from the first to the last, with red, green and blue as bytes. */
export function table(...stops) {
  const all = stops.map(rgb);
  const bytes = new Uint8Array(768);
  for (let i = 0; i < 256; i++) {
    const at = (i / 255) * (all.length - 1);
    const k = Math.min(all.length - 2, Math.floor(at));
    for (let c = 0; c < 3; c++) bytes[3 * i + c] = Math.round(all[k][c] + (all[k + 1][c] - all[k][c]) * (at - k));
  }
  return bytes;
}

/** Blue for negative numbers, red for positive ones, as usual for charges and temperatures. */
export const blueToRed = () => table(colors.high, colors.mid, colors.low);

/** From the background to a strong color, for numbers without a sign. */
export const strength = () => table(colors.stage, colors["seq-0"], colors["seq-1"]);

/** Cold and dark to hot and bright, as a glowing plate. The same in both themes. */
export const glow = () => table("#10163a", "#54207d", "#b5367a", "#f0605d", "#feb078", "#fcfdbf");

/** Splits a flat array into groups of `size` numbers. */
export const groups = (flat, size) =>
  Array.from({ length: Math.floor(flat.length / size) }, (_, i) => Array.from(flat.subarray(size * i, size * i + size)));

/** Splits lines that come as their number of points and then x and y of each point. */
export function lines(flat) {
  const out = [];
  for (let i = 0; i < flat.length; ) {
    const count = flat[i];
    out.push(groups(flat.subarray(i + 1, i + 1 + 2 * count), 2));
    i += 1 + 2 * count;
  }
  return out;
}

/** Draws a line through many points at once, which is much faster than one piece after the other. */
export function strokePath(view, points, color, width, { lift = 0, dash = [], cut = false } = {}) {
  if (view.solid) return view.trail(points.map(([x, y]) => [x, y, 0]), color, width, { lift, dash, cut });
  view.push(lift, (c) => {
    c.beginPath();
    points.forEach(([x, y], i) => {
      const [a, b] = view.project([x, y, 0]);
      i ? c.lineTo(a, b) : c.moveTo(a, b);
    });
    c.setLineDash(dash);
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = c.lineCap = "round";
    c.stroke();
    c.setLineDash([]);
  });
}

/** Draws separate pieces of line, each as x and y of both ends. */
export function strokePieces(view, all, color, width, { lift = 0 } = {}) {
  const pieces = view.solid ? all.filter(([x, y]) => view.shape?.covers(x, y) && !view.hides([x, y])) : all;
  view.push(lift, (c) => {
    c.beginPath();
    for (const [x0, y0, x1, y1] of pieces) {
      const [a, b] = [view.project([x0, y0, 0]), view.project([x1, y1, 0])];
      c.moveTo(a[0], a[1]);
      c.lineTo(b[0], b[1]);
    }
    c.strokeStyle = color;
    c.lineWidth = width;
    c.stroke();
  });
}

/** An arrow head in the middle of a line, in the direction of the points. */
export function headInTheMiddle(view, points, color, size = 9, { lift = 0, back = false } = {}) {
  const i = Math.floor(points.length / 2);
  if (i < 1) return;
  const [p, q] = [view.project([...points[i - 1], 0]), view.project([...points[i], 0])];
  const angle = Math.atan2(q[1] - p[1], q[0] - p[0]) + (back ? Math.PI : 0);
  view.push(lift, (c) => {
    c.save();
    c.translate((p[0] + q[0]) / 2, (p[1] + q[1]) / 2);
    c.rotate(angle);
    c.beginPath();
    c.moveTo(0.6 * size, 0);
    c.lineTo(-0.5 * size, 0.5 * size);
    c.lineTo(-0.5 * size, -0.5 * size);
    c.fillStyle = color;
    c.fill();
    c.restore();
  });
}
