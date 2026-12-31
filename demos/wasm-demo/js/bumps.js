// Two rough surfaces with oil between them, seen through a magnifier.

import { colors, mix } from "./view.js";
import { label } from "./plot.js";

/** Bumps of a rough surface at a place, as a sum of waves. Only for the picture. */
const bumps = (x, seed) => [1.9, 3.1, 5.3, 8.7].reduce((sum, w, i) => sum + Math.sin(w * x + seed * (i + 1.3)) / (1.15 + 0.35 * i), 0) / 1.35;

/** A round look at a gap. `ratio` is its height divided by the roughness, and `shift` the way of the lower side in pixels. */
export function magnifier(c, [cx, cy], radius, ratio, shift, title = "The smallest gap") {
  const pixel = radius / 7; // for one roughness
  const half = Math.min(radius * 0.72, (pixel * ratio) / 2);
  const surface = (seed, from) => (px) => 0.7 * pixel * bumps((px + from) / 11, seed);
  c.save();
  c.beginPath();
  c.arc(cx, cy, radius, 0, 7);
  c.fillStyle = mix(colors.stage, colors.s2, 0.14);
  c.fill();
  c.clip();
  for (const [side, bump, color] of [[-1, surface(1, 0), mix(colors.shape, colors.stage, 0.1)], [1, surface(4, -shift), mix(colors.shape, colors.stage, 0.35)]]) {
    c.beginPath();
    c.moveTo(cx - radius, cy + side * 2 * radius);
    for (let px = -radius; px <= radius; px += 2) c.lineTo(cx + px, cy + side * half + bump(px));
    c.lineTo(cx + radius, cy + side * 2 * radius);
    c.closePath();
    c.fillStyle = color;
    c.fill();
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.2;
    c.stroke();
  }
  c.restore();
  c.beginPath();
  c.arc(cx, cy, radius, 0, 7);
  c.strokeStyle = colors.muted;
  c.lineWidth = 2;
  c.stroke();
  label(c, cx, cy + radius + 15, title, { light: true, align: "center", color: colors.muted });
}
