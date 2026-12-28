// What the pages about clustering share: colors for groups, and points in an area of 12 × 8.

import { View, colors, rgb } from "./view.js";

/** The colors of up to five groups, for the current theme. */
export function groupColors() {
  const css = getComputedStyle(document.documentElement);
  return [colors.s1, colors.s2, colors.s3, ...["--g4", "--g5"].map((name) => css.getPropertyValue(name).trim())];
}

/** Splits x, y, x, y, … into places in the plane. */
export const places = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);

/** A flat view of the area that all examples in 2D use. */
export const areaView = (canvas) => new View(canvas, { flat: true, target: [6, 4, 0], fit: [6.15, 4.15] });

/** Keeps a place inside of the area. */
export const inside = ([x, y]) => [Math.max(0, Math.min(12, x)), Math.max(0, Math.min(8, y))];

/** Draws many dots at once, without sorting them. */
export function dots(view, points, radiusOf, colorOf, lift = 0) {
  view.push(lift, (c) => {
    points.forEach((p, i) => {
      const [x, y] = view.project(p);
      c.beginPath();
      c.arc(x, y, radiusOf(i), 0, 7);
      c.fillStyle = colorOf(i);
      c.fill();
    });
  });
}

/** Black or white, whichever is easier to read on a color. */
export function readable(hex) {
  const [r, g, b] = rgb(hex);
  return 0.3 * r + 0.59 * g + 0.11 * b > 140 ? "#111111" : "#ffffff";
}

/** A center: a disc with its number. */
export function centerMark(view, place, color, text, { radius = 11, chosen = false } = {}) {
  const [x, y] = view.project(place);
  view.push(100, (c) => {
    c.beginPath();
    c.arc(x, y, radius + 2.5, 0, 7);
    c.fillStyle = chosen ? colors.ink : colors.stage;
    c.fill();
    c.beginPath();
    c.arc(x, y, radius, 0, 7);
    c.fillStyle = color;
    c.fill();
    c.font = "600 13px system-ui, sans-serif";
    c.textAlign = "center";
    c.fillStyle = readable(color);
    c.fillText(text, x, y + 4.5);
  });
}

/** The polygons of `kmeansCells`. */
export function cells(flat) {
  const out = [];
  for (let i = 0; i < flat.length; i += 1 + 2 * flat[i]) out.push(places(flat.subarray(i + 1, i + 1 + 2 * flat[i])));
  return out;
}

/** The colors of `k` groups mixed by the shares of point `i`. */
export function blend(palette, shares, i, k) {
  const sum = [0, 0, 0];
  for (let j = 0; j < k; j++) rgb(palette[j]).forEach((v, c) => (sum[c] += v * shares[i * k + j]));
  return `rgb(${sum.map(Math.round)})`;
}
