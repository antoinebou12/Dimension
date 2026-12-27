// Places in circles and the arrows between them, for the pages about graphs.

import { colors } from "./view.js";
import { letters } from "./flat.js";

/**
 * An arrow between two circles, from edge to edge. `side` moves it to its right, so that two arrows in
 * opposite directions do not hide each other.
 */
export function arrow(c, a, b, { color = colors.muted, width = 2, radius = 17, side = 0, head = 9, slim = 0.45, dash = [] } = {}) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const length = Math.hypot(dx, dy) || 1;
  const [ux, uy] = [dx / length, dy / length];
  const at = (from, along) => [from[0] + ux * along - uy * side, from[1] + uy * along + ux * side];
  const [start, end] = [at(a, radius + 1), at(b, -radius - 3)];
  c.beginPath();
  c.moveTo(...start);
  c.lineTo(end[0] - ux * head * 0.95, end[1] - uy * head * 0.95);
  c.setLineDash(dash);
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineCap = "butt";
  c.stroke();
  c.setLineDash([]);
  c.beginPath();
  c.moveTo(...end);
  c.lineTo(end[0] - ux * head - uy * head * slim, end[1] - uy * head + ux * head * slim);
  c.lineTo(end[0] - ux * head + uy * head * slim, end[1] - uy * head - ux * head * slim);
  c.fillStyle = color;
  c.fill();
}

/** A circle with a name in it. */
export function place(c, [x, y], name, { fill = colors.stage, stroke = colors.ink, text = colors.ink, radius = 17, width = 2 } = {}) {
  c.beginPath();
  c.arc(x, y, radius, 0, 7);
  c.fillStyle = fill;
  c.fill();
  c.strokeStyle = stroke;
  c.lineWidth = width;
  c.stroke();
  letters(c, name, x, y, { color: text, size: Math.min(14, 0.85 * radius) });
}
