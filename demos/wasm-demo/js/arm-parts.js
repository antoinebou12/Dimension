// Draws arms out of bones and joints, for the pages about kinematics.

import { colors, fade, mix } from "./view.js";
import { add, cross, dot, length, mulAdd, normalize, scale, sub } from "./math.js";
import { direction, up } from "./robot.js";

const SIDES = 14;
const RING = Array.from({ length: SIDES }, (_, i) => [Math.cos((2 * Math.PI * i) / SIDES), Math.sin((2 * Math.PI * i) / SIDES)]);

/** Two directions at right angles to an axis of length 1. */
export function beside(axis) {
  const u = normalize(cross(axis, Math.abs(axis[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]));
  return [u, cross(axis, u)];
}

/** A closed cylinder around `center`. */
export function tube(view, center, axis, radius, size, color, { alpha = 1, lift = 0 } = {}) {
  const n = normalize(axis);
  const [u, v] = beside(n);
  const ring = (end) => RING.map(([x, y]) => mulAdd(mulAdd(mulAdd(center, n, end * size * 0.5), u, x * radius), v, y * radius));
  const [low, high] = [ring(-1), ring(1)];
  const paint = (points, normal, edge) => {
    const fill = view.shade(color, normal);
    view.polygon(points, { fill: alpha < 1 ? fade(fill, alpha) : fill, stroke: alpha < 1 ? undefined : edge ? mix(fill, colors.stage, 0.45) : fill, width: 0.8, cull: true, lift });
  };
  for (let i = 0; i < SIDES; i++) {
    const k = (i + 1) % SIDES;
    const middle = [RING[i][0] + RING[k][0], RING[i][1] + RING[k][1]];
    paint([low[i], low[k], high[k], high[i]], normalize(add(scale(u, middle[0]), scale(v, middle[1]))));
  }
  paint(high, n, true);
  paint([...low].reverse(), scale(n, -1), true);
}

/**
 * An arm in the coordinates of the picture. `bones` are pairs of points, and `joints` have a place `at`,
 * an `axis`, and `slides` for a joint that does not turn. `size` is the radius of a joint.
 */
export function drawArm(view, { bones, joints }, color, { size = 0.06, alpha = 1, lift = 0, tint } = {}) {
  bones.forEach(([a, b], i) => {
    if (length(sub(b, a)) > 1e-6) view.capsule(a, b, 0.55 * size, tint?.(i) ?? color, { alpha, lift });
  });
  joints.forEach(({ at, axis, slides, color: own }, i) => {
    const shade = own ?? tint?.(i) ?? mix(color, colors.ink, 0.3);
    if (slides) tube(view, at, axis, 0.75 * size, 3.4 * size, shade, { alpha, lift });
    else tube(view, at, axis, size, 2.3 * size, shade, { alpha, lift });
  });
}

/**
 * The parts of an arm with a table of Denavit and Hartenberg, in the coordinates of the picture. Each
 * link goes along the axis of its joint first, and then along the common normal.
 */
export function partsOf(frames, table, positions, count = table.length) {
  const [bones, joints] = [[], []];
  for (let i = 0; i < count; i++) {
    const { d, slides } = table[i];
    const here = frames[i].slice(0, 3);
    const axis = direction(frames[i], [0, 0, 1]);
    const corner = mulAdd(here, axis, d + (slides ? positions[i] ?? 0 : 0));
    bones.push([up(here), up(corner)], [up(corner), up(frames[i + 1].slice(0, 3))]);
    joints.push({ at: up(here), axis: up(axis), slides });
  }
  return { bones, joints };
}

/** The table of a `SerialArm` as objects. */
export function rowsOf(arm) {
  const flat = arm.table();
  return Array.from({ length: flat.length / 7 }, (_, i) => {
    const [theta, d, a, alpha, slides, low, high] = flat.subarray(7 * i, 7 * i + 7);
    return { theta, d, a, alpha, slides: slides === 1, low, high };
  });
}

/** A smooth ellipsoid that lets the things behind it shine through. The sizes go along its axes. */
export function ellipsoid(view, center, axes, sizes, color, { alpha = 0.3, lift = 0 } = {}) {
  const [across, along] = [18, 10];
  const at = (i, k) => {
    const [a, b] = [(2 * Math.PI * i) / across, (Math.PI * k) / along];
    return [Math.sin(b) * Math.cos(a), Math.cos(b), Math.sin(b) * Math.sin(a)];
  };
  const place = (p) => axes.reduce((sum, axis, k) => mulAdd(sum, axis, sizes[k] * p[k]), center);
  // Seen from inside, the order of the corners turns around.
  const turned = dot(cross(axes[0], axes[1]), axes[2]) < 0;
  for (let i = 0; i < across; i++)
    for (let k = 0; k < along; k++) {
      const corners = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
      const points = corners.map(place);
      const middle = corners.reduce((sum, p) => add(sum, p), [0, 0, 0]);
      const normal = normalize(axes.reduce((sum, axis, n) => mulAdd(sum, axis, middle[n] / Math.max(sizes[n], 1e-3)), [0, 0, 0]));
      const fill = view.shade(color, normal);
      view.polygon(turned ? points.reverse() : points, { fill: fade(fill, alpha), stroke: fade(fill, 0.55 * alpha), width: 0.6, cull: true, lift });
    }
}

/** Lets two views turn together. Call it once per frame; it returns whether one of them has turned. */
export function turnTogether(views) {
  const last = views[0].together ?? {};
  const moved = views.find((view) => view.yaw !== last.yaw || view.pitch !== last.pitch);
  if (!moved) return false;
  const { yaw, pitch } = moved;
  for (const view of views) Object.assign(view, { yaw, pitch, dirty: true });
  views[0].together = { yaw, pitch };
  return true;
}
