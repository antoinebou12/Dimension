// Draws a cart with a pole on its track, for the pages about learning and planning.

import { colors, fade, mix } from "./view.js";
import { box, stroke } from "./flat.js";

/** Half of the track and the length of the pole in meters, as in `algorithms::learning::cart_pole`. */
export const [TRACK, POLE] = [2.4, 1];

/** Where the track is on a canvas: the middle of its line in pixels, and pixels per meter. */
export function trackIn(x, y, width, height, { up = 1.25, down = 0.35, side = 0.35 } = {}) {
  const scale = Math.min(width / (2 * (TRACK + side)), height / (up + down));
  return { x: x + width / 2, y: y + (height - scale * (up + down)) / 2 + scale * up, scale };
}

/** The line and the two ends. */
export function drawTrack(c, { x, y, scale }, width = 2) {
  const half = scale * TRACK;
  stroke(c, [[x - half, y], [x + half, y]], colors.muted, width);
  for (const side of [-half, half]) stroke(c, [[x + side, y - 0.12 * scale], [x + side, y + 0.12 * scale]], colors.muted, 1.5 * width);
}

/** The tip of the pole in pixels. */
export const tip = ({ x, y, scale }, place, angle) => [
  x + scale * (place + POLE * Math.sin(angle)),
  y - scale * POLE * Math.cos(angle),
];

export function drawCart(c, track, place, angle, { color = colors.s1, pole = colors.s2, alpha = 1 } = {}) {
  const { x, y, scale } = track;
  const middle = x + scale * place;
  const [width, height] = [0.42 * scale, 0.2 * scale];
  c.save();
  c.globalAlpha = alpha;
  for (const side of [-0.28, 0.28]) {
    c.beginPath();
    c.arc(middle + side * width, y + 0.5 * height, 0.28 * height, 0, 7);
    c.fillStyle = mix(colors.stage, colors.ink, 0.6);
    c.fill();
  }
  box(c, middle - width / 2, y - height / 2, width, height, { fill: color, radius: 0.25 * height });
  stroke(c, [[middle, y], tip(track, place, angle)], pole, Math.max(2, 0.07 * scale));
  c.beginPath();
  c.arc(middle, y, Math.max(1.5, 0.035 * scale), 0, 7);
  c.fillStyle = colors.stage;
  c.fill();
  c.restore();
}

/** An arrow at the cart for a push, with its length from −1 to 1. */
export function drawPush(c, { x, y, scale }, place, push, color = colors.ink) {
  if (Math.abs(push) < 0.02) return;
  const side = Math.sign(push);
  const from = x + scale * (place + 0.27 * side);
  stroke(c, [[from, y], [from + scale * 0.75 * push, y]], color, Math.max(2, 0.05 * scale), { arrow: true });
}

/** A bar under a small track that fills up. */
export function drawProgress(c, x, y, width, part, color) {
  box(c, x, y, width, 4, { fill: fade(colors.ink, 0.1), radius: 2 });
  if (part > 0) box(c, x, y, Math.max(4, width * part), 4, { fill: color, radius: 2 });
}
