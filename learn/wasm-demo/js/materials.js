// The box of the material point method on a canvas: particles, hard discs and the grid.

import { colors, fade, mix } from "./view.js";

/** A color for each material, as a name of a CSS custom property. */
export const INKS = { jelly: "s3", snow: "shape", sand: "s2", paste: "low", water: "s1" };

/** Nodes of the grid beyond each wall, as in Rust. */
export const BORDER = 2;

/** Two shades that show in which square of the block a particle started. */
export function squares(places, size) {
  const parts = new Uint8Array(places.length / 2);
  for (let i = 0; i < parts.length; i++) {
    parts[i] = (Math.floor(places[2 * i] / size + 1e-3) + Math.floor(places[2 * i + 1] / size + 1e-3)) & 1;
  }
  return parts;
}

/**
 * Draws all particles as small squares. `names` has the name of each material, and `shade` a 0 or
 * a 1 for each particle.
 */
export function drawParticles(view, lab, names, shade, size, [dx, dy] = [0, 0]) {
  const { context: c } = view;
  const [left, floor, , k] = view.project([dx, dy, 0]);
  const [places, kinds] = [lab.places(), lab.kinds()];
  const paths = names.map(() => [new Path2D(), new Path2D()]);
  const wide = Math.max(1.5, size * k);
  for (let i = 0; i < kinds.length; i++) {
    paths[kinds[i]][shade[i] ?? 0].rect(left + places[2 * i] * k - wide / 2, floor - places[2 * i + 1] * k - wide / 2, wide, wide);
  }
  names.forEach((name, i) => {
    const color = colors[INKS[name]];
    c.fillStyle = color;
    c.fill(paths[i][0]);
    c.fillStyle = mix(color, colors.ink, 0.28);
    c.fill(paths[i][1]);
  });
}

/** A hard disc. */
export function drawDisc(view, x, y, radius) {
  const { context: c } = view;
  const [px, py, , k] = view.project([x, y, 0]);
  c.beginPath();
  c.arc(px, py, radius * k, 0, 7);
  c.fillStyle = mix(colors.shape, colors.ink, 0.35);
  c.fill();
}

/** Floor and side walls around a box that begins at (0, 0). */
export function drawWalls(view, width, height, [dx, dy] = [0, 0], thick = 0.02) {
  const { context: c } = view;
  const [left, floor, , k] = view.project([dx, dy, 0]);
  c.fillStyle = mix(colors.shape, colors.stage, 0.35);
  const t = thick * k;
  c.fillRect(left - t, floor, width * k + 2 * t, t);
  c.fillRect(left - t, floor - height * k, t, height * k);
  c.fillRect(left + width * k, floor - height * k, t, height * k);
}

/** A dot for each node that carries mass, with its speed. */
export function drawNodes(view, lab, cell, seconds) {
  const { context: c } = view;
  const [nodes, stride] = [lab.nodes(), lab.stride];
  const [left, floor, , k] = view.project([0, 0, 0]);
  c.strokeStyle = colors.ink;
  c.fillStyle = fade(colors.ink, 0.8);
  c.lineWidth = 1;
  c.beginPath();
  for (let i = 0; i < nodes.length / 4; i++) {
    if (nodes[4 * i + 2] <= 0) continue;
    const x = left + ((i % stride) - BORDER) * cell * k;
    const y = floor - (Math.floor(i / stride) - BORDER) * cell * k;
    c.moveTo(x, y);
    c.lineTo(x + nodes[4 * i] * seconds * k, y - nodes[4 * i + 1] * seconds * k);
    c.fillRect(x - 1, y - 1, 2, 2);
  }
  c.stroke();
}
