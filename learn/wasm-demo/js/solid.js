// Draws a `DrawingPart` in 3D without perspective: shaded faces, and exact lines on top.

import { colors, mix } from "./view.js";

export const PARTS = [["bracket", "Bracket"], ["steps", "Stepped block"], ["wedge", "Wedge"]];

/** Points the view at the middle of the part. Returns the corners as a list. */
export function aim(view, part) {
  const flat = part.points();
  const points = Array.from({ length: flat.length / 3 }, (_, i) => [...flat.subarray(3 * i, 3 * i + 3)]);
  const [low, high] = [Math.min, Math.max].map((pick) => [0, 1, 2].map((k) => pick(...points.map((p) => p[k]))));
  view.target = low.map((v, k) => (v + high[k]) / 2);
  const reach = 0.5 * Math.hypot(...high.map((v, k) => v - low[k]));
  view.fit = [reach, reach];
  view.resize();
  return points;
}

/** From the picture plane of Rust to pixels. */
function placer(view) {
  const [x0, y0] = view.toView([0, 0, 0]);
  return (x, y) => [view.width / 2 + (x + x0) * view.scale, view.height / 2 - (y + y0) * view.scale];
}

/** Paints the part. `chosen` is the number of a face to point out. */
export function drawSolid(view, part, { hidden = true, chosen = -1 } = {}) {
  const c = view.context;
  const pixel = placer(view);
  const flat = part.faces(view.yaw, view.pitch);
  c.lineJoin = "round";
  for (let i = 0; i < flat.length;) {
    const [face, x, y, z, steps] = flat.subarray(i, i + 5);
    const border = flat.subarray(i + 5, i + 5 + 4 * steps);
    i += 5 + 4 * steps;
    c.beginPath();
    for (let k = 0; k < border.length; k += 4) {
      // A new loop, such as the border of a hole, starts where a step does not go on.
      const goesOn = k > 0 && border[k] === border[k - 2] && border[k + 1] === border[k - 1];
      if (!goesOn) c.moveTo(...pixel(border[k], border[k + 1]));
      c.lineTo(...pixel(border[k + 2], border[k + 3]));
    }
    const fill = view.shade(face === chosen ? colors.s1 : colors.shape, [x, y, z]);
    c.fillStyle = c.strokeStyle = fill;
    c.lineWidth = 0.8;
    c.fill("evenodd");
    c.stroke();
  }
  const lines = part.lines(view.yaw, view.pitch);
  for (let i = 0; i < lines.length; i += 5) {
    const behind = lines[i + 4] === 1;
    if (behind && !hidden) continue;
    stroke(c, pixel(lines[i], lines[i + 1]), pixel(lines[i + 2], lines[i + 3]), behind ? mix(colors.muted, colors.shape, 0.35) : colors.ink, behind ? 1.2 : 2, behind);
  }
}

/** The pixels of all corners. */
export function corners(view, part) {
  const pixel = placer(view);
  const seen = part.seen(view.yaw, view.pitch);
  return Array.from({ length: seen.length / 3 }, (_, i) => pixel(seen[3 * i], seen[3 * i + 1]));
}

/** A line between two pixels. Hidden lines are dashed. */
export function stroke(c, [x0, y0], [x1, y1], color, width = 2, dashed = false) {
  c.beginPath();
  c.moveTo(x0, y0);
  c.lineTo(x1, y1);
  c.setLineDash(dashed ? [5, 4] : []);
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineCap = dashed ? "butt" : "round";
  c.stroke();
  c.setLineDash([]);
}
