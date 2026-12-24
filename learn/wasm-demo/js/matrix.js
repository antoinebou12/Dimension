// A table of numbers as colors: one row per vertex.

import { diverging } from "./view.js";

/** Fills the canvas and returns the value that has the strongest color. */
export function drawMatrix(canvas, values, columns) {
  const rows = values.length / columns;
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  const size = [Math.round(canvas.clientWidth * ratio), Math.round(canvas.clientHeight * ratio)];
  if (canvas.width !== size[0]) canvas.width = size[0];
  if (canvas.height !== size[1]) canvas.height = size[1];
  const c = canvas.getContext("2d");
  c.clearRect(0, 0, ...size);
  const [w, h] = [size[0] / columns, size[1] / rows];
  // One very large value must not wash out all others.
  const sorted = Float32Array.from(values, Math.abs).sort();
  const top = sorted[Math.floor(0.98 * (sorted.length - 1))] || 1;
  for (let r = 0; r < rows; r++)
    for (let k = 0; k < columns; k++) {
      c.fillStyle = diverging(values[r * columns + k] / top);
      c.fillRect(Math.floor(k * w), Math.floor(r * h), Math.ceil(w) - (columns < 12 && w > 6 ? 2 : 0), Math.ceil(h));
    }
  return top;
}
