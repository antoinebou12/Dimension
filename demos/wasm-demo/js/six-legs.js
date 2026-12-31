// Draws a plate on six legs, for the page about parallel robots.

import { groups } from "./fields.js";
import { drawFrame, place, up } from "./robot.js";
import { colors, fade, mix } from "./view.js";
import { add, cross, length, mulAdd, normalize, scale, sub } from "./math.js";

/** Radii of both circles in meters, and half the angle between two legs of a pair. */
export const SIZES = [0.8, 0.5, 0.22];
/** The pose in the middle: x, y, z, roll, pitch and yaw. */
export const HOME = [0, 0, 0.95, 0, 0, 0];
/** The shortest and the longest leg that the motors allow. */
export const STROKE = [0.8, 1.35];
export const VIEW = { target: [0, 0.5, 0], fit: [1.15, 0.85], yaw: 0.5, pitch: 0.25 };

/** The ends of the legs on the ground and on the plate. */
export function endsOf(robot) {
  const all = groups(robot.ends(), 3);
  return { base: all.slice(0, 6), plate: all.slice(6) };
}

/**
 * Draws the plate at a pose of 12 numbers. `colorOf(leg)` colors the legs, and `simple` leaves out the
 * details, for small pictures.
 */
export function drawPlatform(view, { base, plate }, pose, { alpha = 1, colorOf = () => colors.s1, simple = false, frame = !simple } = {}) {
  const top = plate.map((p) => up(place(pose, p)));
  const low = base.map(up);
  const steel = mix(colors.shape, colors.ink, 0.12);
  const see = (color) => (alpha < 1 ? fade(color, alpha) : color);
  if (alpha === 1) slab(view, low, 0.03, colors.shape);
  slab(view, top, simple ? 0 : 0.035, steel, alpha);
  low.forEach((from, i) => {
    const color = colorOf(i);
    const way = sub(top[i], from);
    if (simple) {
      view.line(from, top[i], see(color), 2);
      return;
    }
    // A thick tube at the ground, and a thin rod that comes out of it.
    view.capsule(from, mulAdd(from, normalize(way), 0.55), 0.032, mix(color, colors.stage, 0.25), { alpha });
    view.capsule(from, top[i], 0.017, color, { alpha });
    if (alpha === 1) for (const end of [from, top[i]]) view.ball(end, 0.036, steel);
  });
  if (frame) drawFrame(view, pose, 0.24, { width: 3, lift: 0.3 });
}

/** A flat plate with a thickness, seen from both sides. */
function slab(view, points, thick, color, alpha = 1) {
  const middle = scale(points.reduce(add, [0, 0, 0]), 1 / points.length);
  const normal = normalize(cross(sub(points[0], middle), sub(points[2], middle)));
  const paint = (corners, n, cull) => {
    const fill = view.shade(color, n);
    view.polygon(corners, { fill: alpha < 1 ? fade(fill, alpha) : fill, stroke: alpha < 1 ? fade(colors.ink, 0.5 * alpha) : mix(fill, colors.ink, 0.35), width: 1.2, cull });
  };
  if (!thick || length(normal) < 1e-9) return paint(points, normal, false);
  const under = points.map((p) => mulAdd(p, normal, -thick));
  paint(points, normal, true);
  paint([...under].reverse(), scale(normal, -1), true);
  points.forEach((p, i) => {
    const k = (i + 1) % points.length;
    paint([p, under[i], under[k], points[k]], normalize(cross(sub(under[i], p), sub(points[k], p))), true);
  });
}
