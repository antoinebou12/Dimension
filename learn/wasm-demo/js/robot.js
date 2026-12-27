// Draws robots that come from URDF. URDF counts z upwards, and the pictures count y upwards.

import { colors, mix } from "./view.js";
import { add, cross, normalize, scale, sub } from "./math.js";
import { groups } from "./fields.js";

/** From URDF to the picture: x stays, z goes up, and y goes away from you. */
export const up = ([x, y, z]) => [x, z, -y];

const SIDES = 20;
const ROUND = Array.from({ length: SIDES }, (_, i) => [Math.cos((2 * Math.PI * i) / SIDES), Math.sin((2 * Math.PI * i) / SIDES)]);
const BOX = [[0, 1, 2], [1, 2, 0], [2, 0, 1]].flatMap(([n, u, v]) => [1, -1].map((side) =>
  [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => {
    const p = [0, 0, 0];
    [p[n], p[u], p[v]] = [side, a * side, b];
    return p;
  })));

/** Corners of each face, in the frame of the form. Seen from outside, they turn to the left. */
function faces(kind, [a, b, c]) {
  if (kind === 0) return BOX.map((face) => face.map(([x, y, z]) => [(x * a) / 2, (y * b) / 2, (z * c) / 2]));
  const ring = (z) => ROUND.map(([x, y]) => [a * x, a * y, z]);
  const [low, high] = [ring(-b / 2), ring(b / 2)];
  const wall = low.map((p, i) => [p, low[(i + 1) % SIDES], high[(i + 1) % SIDES], high[i]]);
  return [...wall, high, low.reverse()];
}

/** A pose is a place and the axes x, y and z, all in one list of 12 numbers. */
export const place = (pose, [x, y, z]) => [0, 1, 2].map((i) => pose[i] + x * pose[3 + i] + y * pose[6 + i] + z * pose[9 + i]);
export const direction = (pose, [x, y, z]) => [0, 1, 2].map((i) => x * pose[3 + i] + y * pose[6 + i] + z * pose[9 + i]);

const hex = (rgb) => `#${rgb.map((v) => Math.round(255 * v).toString(16).padStart(2, "0")).join("")}`;

/** The forms of a robot, as `forms` in Rust returns them. */
export class RobotPainter {
  constructor(flat) {
    this.forms = groups(flat, 21).map((n) => {
      const pose = n.slice(9);
      const ball = n[1] === 2;
      return {
        link: n[0],
        color: n[5] < 0 ? null : hex(n.slice(5, 8)),
        radius: ball ? n[2] : 0,
        middle: pose.slice(0, 3),
        faces: ball ? [] : faces(n[1], n.slice(2, 5)).map((face) => face.map((p) => place(pose, p))),
        round: n[1] === 1,
      };
    });
  }

  /** Draws all links at their poses. `tint` changes the color of a link. */
  draw(view, poses, { alpha = 1, tint = (color) => color, outline } = {}) {
    for (const { link, color, radius, middle, faces, round } of this.forms) {
      const pose = poses[link];
      const own = tint(color ?? colors.shape, link);
      if (!own) continue;
      if (radius) {
        view.ball(up(place(pose, middle)), radius, own, { alpha });
        continue;
      }
      faces.forEach((face, i) => {
        const points = face.map((p) => up(place(pose, p)));
        const fill = view.shade(own, normalize(cross(sub(points[1], points[0]), sub(points[2], points[1]))));
        // The walls of a cylinder are many flat pieces. Their edges are not real.
        const edge = round && i < SIDES ? fill : mix(fill, colors.stage, 0.5);
        view.polygon(points, {
          fill: alpha < 1 ? `${fill}${Math.round(255 * alpha).toString(16).padStart(2, "0")}` : fill,
          stroke: outline ?? (alpha < 1 ? undefined : edge), width: 0.8, cull: true,
        });
      });
    }
  }
}

/** Splits poses from Rust. */
export const poseList = (flat) => groups(flat, 12);

/** The axes x, y and z of a frame, in the colors that most robot tools use: red, green and blue. */
export function drawFrame(view, pose, size, { names = false, alpha = 1, width = 2.5, lift = 5 } = {}) {
  const origin = pose.slice(0, 3);
  [colors.low, colors.s3, colors.s1].forEach((color, k) => {
    const own = alpha < 1 ? mix(colors.stage, color, alpha) : color;
    const axis = scale(pose.slice(3 + 3 * k, 6 + 3 * k), size);
    view.arrow(up(origin), up(axis), own, width, lift);
    if (names) view.text(up(add(origin, scale(axis, 1.12))), "xyz"[k], { dx: 0, dy: 4, align: "center", color: own });
  });
}

/** Part of a circle around an axis with an arrow head, for an angle in radians. */
export function drawTurn(view, center, axis, radius, from, angle, color, { width = 3, lift = 20 } = {}) {
  if (Math.abs(angle) < 1e-3) return;
  const n = normalize(axis);
  // `from` is any direction across the axis.
  const u = normalize(sub(from, scale(n, from[0] * n[0] + from[1] * n[1] + from[2] * n[2])));
  const v = cross(n, u);
  const at = (t) => up(add(center, add(scale(u, radius * Math.cos(t)), scale(v, radius * Math.sin(t)))));
  // The last bit is straight, so that the head of the arrow has room.
  const end = angle - Math.sign(angle) * Math.min(0.35, 0.8 * Math.abs(angle));
  const count = Math.max(2, Math.ceil(Math.abs(end) / 0.12));
  view.path(Array.from({ length: count + 1 }, (_, i) => at((end * i) / count)), color, width, { lift });
  view.arrow(at(end), sub(at(angle), at(end)), color, width, lift);
}

/** Any direction across an axis. */
export const across = ([x, y, z]) => (Math.abs(z) < 0.9 * Math.hypot(x, y, z) ? [-y, x, 0] : [1, 0, 0]);
