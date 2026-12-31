// A right arm with bones, muscles, a hand and skin, for the pages about muscles.
//
// The simulation knows lines, or soft bodies for the biceps and the triceps. The rest is only drawn: it
// follows the pose, and each muscle keeps its volume. Along x is the front, along z the outer side.

import { colors, mix } from "./view.js";
import { add, clamp, cross, dot, mulAdd, normalize, scale, sub } from "./math.js";
import { Anatomy, BONE, Loft, MUSCLE, PLAIN, SKIN, TENDON, across } from "./anatomy.js";
import { even, places } from "./muscle-arm.js";

const SIDE = [0, 0, 1];
const UPPER = 0.3;
const END = 1e-5;
/** Rings of the bones: along, to the front, to the side, half widths to the front and to the side, cartilage. */
const HUMERUS = [
  [-0.0265, 0, -0.006, END, END, 1], [-0.025, 0, -0.006, 0.008, 0.01, 1], [-0.018, 0, -0.006, 0.018, 0.021, 1],
  [-0.006, 0, -0.005, 0.0235, 0.026, 1], [0.006, 0, -0.003, 0.0225, 0.0255, 0.4], [0.02, 0, 0.001, 0.018, 0.0205],
  [0.04, 0, 0.003, 0.0135, 0.0145], [0.07, 0, 0.003, 0.0112, 0.0118], [0.12, 0, 0.002, 0.0108, 0.0118],
  [0.18, 0.001, 0, 0.0104, 0.0105], [0.225, 0.001, 0, 0.0098, 0.0125], [0.25, 0.001, -0.001, 0.0088, 0.0185],
  [0.268, 0, -0.002, 0.0092, 0.0275], [0.28, 0, -0.003, 0.0115, 0.031], [0.291, 0.001, -0.001, 0.015, 0.0265, 0.6],
  [0.3, 0.002, 0, 0.016, 0.0235, 1], [0.309, 0.002, 0, 0.0135, 0.0215, 1], [0.3155, 0.002, 0, 0.007, 0.017, 1],
  [0.318, 0.002, 0, END, END, 1],
];
const ULNA = [
  [-0.024, -0.01, -0.006, END, END], [-0.021, -0.012, -0.006, 0.008, 0.009], [-0.01, -0.0145, -0.006, 0.0095, 0.012],
  [0.004, -0.012, -0.007, 0.0095, 0.012], [0.018, -0.006, -0.008, 0.0125, 0.0115, 0.6], [0.03, -0.006, -0.01, 0.0095, 0.009],
  [0.07, -0.007, -0.013, 0.007, 0.007], [0.15, -0.007, -0.015, 0.0058, 0.0058], [0.22, -0.005, -0.014, 0.005, 0.0052],
  [0.245, -0.004, -0.014, 0.0068, 0.007], [0.254, -0.004, -0.014, 0.0055, 0.006, 1], [0.257, -0.004, -0.014, END, END, 1],
];
const RADIUS = [
  [0.013, 0.003, 0.011, END, END, 1], [0.0145, 0.003, 0.011, 0.0098, 0.0098, 1], [0.021, 0.003, 0.011, 0.0112, 0.0112, 0.6],
  [0.028, 0.003, 0.011, 0.008, 0.008], [0.042, 0.004, 0.009, 0.0078, 0.0082], [0.06, 0.002, 0.011, 0.0068, 0.0072],
  [0.12, 0, 0.017, 0.0068, 0.0075], [0.18, 0, 0.017, 0.0068, 0.0082], [0.225, 0.001, 0.013, 0.008, 0.0125],
  [0.25, 0.001, 0.01, 0.01, 0.017], [0.259, 0.001, 0.009, 0.0085, 0.015, 1], [0.263, 0.001, 0.009, END, END, 1],
];
/** The shoulder blade as slices from the joint to the spine: place, half thickness and half height. */
const BLADE = [
  [-0.004, 0, -0.021, END, END, 1], [-0.0045, 0, -0.0225, 0.011, 0.016, 1], [-0.014, 0.002, -0.034, 0.0075, 0.0135],
  [-0.028, -0.01, -0.055, 0.004, 0.036], [-0.04, -0.028, -0.078, 0.003, 0.062], [-0.048, -0.038, -0.1, 0.003, 0.078],
  [-0.05, -0.04, -0.106, END, 0.07],
];
/** Round bones of the shoulder: place, thickness and width. */
const RIDGE = [[-0.057, 0.01, -0.1, 0.004, 0.004], [-0.055, 0.022, -0.06, 0.006, 0.006], [-0.036, 0.04, -0.02, 0.006, 0.009], [-0.012, 0.047, 0.008, 0.0055, 0.0125], [0.008, 0.046, 0.008, 0.005, 0.011], [0.016, 0.045, 0.004, END, END]];
const HOOK = [[0.0, 0.018, -0.032, 0.008, 0.008], [0.016, 0.024, -0.03, 0.007, 0.007], [0.032, 0.016, -0.022, 0.0058, 0.0058], [0.038, 0.009, -0.017, END, END]];
const COLLARBONE = [[0.006, 0.05, 0.002, END, END], [0.01, 0.05, -0.004, 0.005, 0.0085], [0.022, 0.051, -0.03, 0.0055, 0.0075], [0.045, 0.049, -0.07, 0.006, 0.0065], [0.05, 0.043, -0.11, 0.0068, 0.0068], [0.046, 0.036, -0.145, 0.0085, 0.0085], [0.045, 0.034, -0.15, END, END]];

/**
 * Muscles that no simulation moves: points of the line on the shoulder blade (`s`), the upper arm (`u`) and
 * the forearm (`f`), volume in cubic centimeters, length and middle of the belly as parts of the line, how much
 * wider than thick it is, and the direction in which it is thin, in degrees from the front to the outer side.
 */
const OTHERS = {
  brachialis: { line: [["u", 0.125, 0.011, 0.002], ["u", 0.2, 0.017, 0.002], ["u", 0.268, 0.021, 0], ["f", 0.02, 0.016, -0.004], ["f", 0.042, 0.004, -0.009]], volume: 105, long: 0.86, middle: 0.5, wide: 2.1 },
  pronator: { line: [["u", 0.272, 0.006, -0.024], ["f", 0.03, 0.019, -0.013], ["f", 0.07, 0.016, 0.004], ["f", 0.125, 0.006, 0.02]], volume: 28, long: 0.85, middle: 0.45, wide: 1.6, turn: -20 },
  flexors: { line: [["u", 0.275, 0.003, -0.028], ["f", 0.05, 0.012, -0.019], ["f", 0.13, 0.012, -0.008], ["f", 0.24, 0.011, -0.002], ["f", 0.28, 0.009, 0]], volume: 92, long: 0.66, middle: 0.38, wide: 1.5, turn: -25 },
  ulnar: { line: [["u", 0.278, -0.003, -0.029], ["f", 0.06, -0.001, -0.029], ["f", 0.15, 0.001, -0.025], ["f", 0.255, 0.005, -0.021]], volume: 48, long: 0.72, middle: 0.4, wide: 1.5, turn: -80 },
  back: { line: [["u", 0.278, -0.006, 0.026], ["f", 0.05, -0.019, 0.004], ["f", 0.14, -0.017, -0.008], ["f", 0.255, -0.01, -0.016]], volume: 40, long: 0.72, middle: 0.42, wide: 1.5, turn: 190 },
  extensors: { line: [["u", 0.274, -0.004, 0.028], ["f", 0.05, -0.012, 0.022], ["f", 0.13, -0.014, 0.01], ["f", 0.25, -0.012, 0.003], ["f", 0.285, -0.011, 0.002]], volume: 62, long: 0.62, middle: 0.38, wide: 1.6, turn: 140 },
  radial: { line: [["u", 0.25, -0.002, 0.02], ["f", 0.03, 0.001, 0.031], ["f", 0.12, -0.003, 0.026], ["f", 0.25, -0.006, 0.017]], volume: 46, long: 0.6, middle: 0.36, wide: 1.5, turn: 95 },
  brachioradialis: { line: [["u", 0.205, 0.004, 0.013], ["u", 0.262, 0.013, 0.027], ["f", 0.02, 0.021, 0.025], ["f", 0.11, 0.013, 0.024], ["f", 0.252, 0.004, 0.025]], volume: 58, long: 0.66, middle: 0.4, wide: 1.6, turn: 55 },
};
const SHOULDER = {
  front: { line: [["s", 0.028, 0.049, -0.026], ["u", -0.012, 0.031, 0.012], ["u", 0.045, 0.029, 0.021], ["u", 0.095, 0.019, 0.018], ["u", 0.14, 0.004, 0.012]], volume: 80, long: 0.96, middle: 0.46, wide: 2.3, turn: 40 },
  behind: { line: [["s", -0.045, 0.036, -0.028], ["u", -0.01, -0.031, 0.012], ["u", 0.045, -0.029, 0.021], ["u", 0.095, -0.017, 0.018], ["u", 0.14, -0.001, 0.012]], volume: 80, long: 0.96, middle: 0.46, wide: 2.3, turn: 140 },
  outer: { line: [["s", 0, 0.05, 0.012], ["u", -0.012, 0, 0.037], ["u", 0.045, 0.001, 0.038], ["u", 0.095, 0.001, 0.028], ["u", 0.142, 0.001, 0.012]], volume: 105, long: 0.96, middle: 0.46, wide: 2.4, turn: 90 },
};
/** The fist: rings of the palm, and the four fingers around a bar at `BAR`. Along, front, side, half widths. */
const PALM = [[0.238, 0, 0.001, 0.0165, 0.025], [0.262, 0, 0.001, 0.017, 0.0265], [0.28, 0.001, 0.003, 0.018, 0.031], [0.3, 0.001, 0.003, 0.0175, 0.036], [0.325, -0.001, 0.001, 0.0145, 0.0385], [0.345, -0.002, 0, 0.0115, 0.0375], [0.354, -0.002, 0, 0.007, 0.034], [0.357, -0.002, 0, END, 0.03]];
const BAR = [0.338, 0.031];
const GRIP = 0.0125;
/** Angle around the bar from the knuckle to the tip, and distance from its surface. */
const CURL = [[-68, 0.02], [-35, 0.0155], [5, 0.0105], [50, 0.0095], [95, 0.0092], [140, 0.0088], [172, 0.0085]];
const FINGERS = [[0.0285, 0.0092, 0.96], [0.0095, 0.0096, 1], [-0.0095, 0.0092, 0.97], [-0.0275, 0.008, 0.88]];
const THUMB = [[0.268, 0.004, 0.022, 0.011], [0.29, 0.013, 0.034, 0.0135], [0.311, 0.03, 0.036, 0.0118], [0.327, 0.049, 0.026, 0.0104], [0.338, 0.0575, 0.012, 0.0095], [0.344, 0.0585, 0, 0.0075]];

/** The shoulder needs this much space: along x and y, in meters. */
const SHOULDER_BOX = [[-0.1, 0.075], [0, 0.1]];

/**
 * Moves the camera so that the arm fills the picture. It goes away fast and comes closer slowly, so that an
 * exercise does not shake the picture. It waits while somebody drags.
 */
export function follow(view, elbow, hand, load, time, more = []) {
  const low = hand[1] - 0.06 - 2 * ironBall(load);
  const boxes = [[elbow, 0.055], [hand, 0.08], [[hand[0], low], 0.01], ...more.map((p) => [p, 0.04])];
  const [x, y] = SHOULDER_BOX.map(([from, to], k) => [Math.min(from, ...boxes.map(([p, r]) => p[k] - r)), Math.max(to, ...boxes.map(([p, r]) => p[k] + r))]);
  const wanted = Math.min(view.width / (x[1] - x[0]), view.height / (y[1] - y[0]));
  if (view.busy) return;
  const step = (slow) => (view.follows ? 1 - Math.exp(-time / slow) : 1);
  const middle = [(x[0] + x[1]) / 2, (y[0] + y[1]) / 2, 0];
  view.target = view.target.map((v, k) => v + (middle[k] - v) * step(0.4));
  view.scale += (wanted - view.scale) * step(wanted < view.scale ? 0.25 : 2);
  // The same picture after a change of the size.
  view.fit = [view.width / view.scale / 2, view.height / view.scale / 2];
  view.follows = true;
}

/** Radius of an iron ball with this mass. */
export const ironBall = (load) => Math.cbrt((3 * load) / (4 * Math.PI * 7800));
export const skinColor = "#d39c7e";
const cubic = (a, b, c, d, t) => b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a)));

/** More rows between those of a table, on a smooth curve. */
export function smooth(rows, count) {
  return Array.from({ length: count }, (_, i) => {
    const at = ((rows.length - 1) * i) / (count - 1);
    const k = Math.min(rows.length - 2, Math.floor(at));
    const [a, b, c, d] = [k - 1, k, k + 1, k + 2].map((j) => rows[clamp(j, 0, rows.length - 1)]);
    return b.map((_, x) => (x < 3 ? cubic(a[x], b[x], c[x], d[x], at - k) : b[x] + (c[x] - b[x]) * (at - k)));
  });
}
const tables = [HUMERUS, ULNA, RADIUS].map((table) => smooth(table.map((row) => [...row, 0].slice(0, 6)), 3 * table.length));
const [humerus, ulna, radius] = tables;
const blade = smooth(BLADE.map((row) => [...row, 0].slice(0, 6)), 24);

/** Rings along a line in space with a radius for each point. */
function tube(points, thick, wide = thick, share = () => 0) {
  let before = null;
  return points.map((at, i) => {
    const along = normalize(sub(points[Math.min(points.length - 1, i + 1)], points[Math.max(0, i - 1)]));
    // The last direction, made perpendicular again, so that nothing twists.
    let front = before ?? (Math.abs(along[2]) < 0.8 ? SIDE : [0, 1, 0]);
    front = normalize(mulAdd(front, along, -dot(front, along)));
    before = front;
    return { at, front, side: cross(along, front), a: thick(i), b: wide(i), share: share(i) };
  });
}

/** Turns the soft body of a muscle into a smooth surface. Each slice has a middle and two rings of eight points. */
export class SoftBody {
  static SLICE = 17;

  constructor(slices) {
    this.slices = slices;
    this.loft = new Loft(2 * slices - 1, 32);
  }

  /** `white(part, front, side)` is the share of tendon at a part of the length, with a direction from the middle. */
  move(points, { white = () => 0, dent } = {}) {
    const { SLICE } = SoftBody;
    const { slices, loft } = this;
    const at = (i, k, d) => points[3 * (SLICE * i + k) + d];
    const last = slices - 1;
    // A slice between two others, on a smooth curve.
    const along = (row, k, d) => {
      const i = Math.floor(row / 2);
      if (row % 2 === 0) return at(i, k, d);
      return cubic(at(Math.max(0, i - 1), k, d), at(i, k, d), at(i + 1, k, d), at(Math.min(last, i + 2), k, d), 0.5);
    };
    const ring = new Float64Array(24);
    const middle = [0, 0, 0];
    let filled = -1;
    // The points go around in one of two ways, and the surface needs the same one each time.
    const [o, p, q, next] = [[0, 0], [0, 9], [0, 11], [1, 0]].map(([i, k]) => [0, 1, 2].map((d) => at(Math.floor(slices / 2) + i, k, d)));
    const turned = dot(cross(sub(p, o), sub(q, o)), sub(next, o)) < 0;
    const [ahead, beside] = across(normalize(sub(next, o)));
    loft.grid((row, column, corners, to) => {
      if (filled !== row) {
        filled = row;
        for (let k = 0; k < 8; k++) for (let d = 0; d < 3; d++) ring[3 * k + d] = along(row, 9 + k, d);
        for (let d = 0; d < 3; d++) middle[d] = along(row, 0, d);
      }
      const angle = turned ? (32 - column) % 32 : column;
      const [k, t] = [angle >> 2, (angle & 3) / 4];
      const v = [0, 1, 2].map((d) => cubic(ring[3 * ((k + 7) % 8) + d], ring[3 * k + d], ring[3 * ((k + 1) % 8) + d], ring[3 * ((k + 2) % 8) + d], t) - middle[d]);
      const size = Math.hypot(...v) || 1;
      const [front, side] = [dot(v, ahead) / size, dot(v, beside) / size];
      const part = row / (2 * last);
      const more = dent ? dent(part, front, side) : 1;
      for (let d = 0; d < 3; d++) corners[to + d] = middle[d] + more * v[d];
      return white(part, front, side);
    });
    return loft;
  }
}

/** Skin around the arm: how far it is from the middle of the arm, for each direction. */
class Cover {
  constructor() {
    Object.assign(this, { upper: 17, lower: 17, around: 28 });
    this.rows = this.upper + 1 + this.lower;
    this.loft = new Loft(this.rows, this.around);
    this.far = new Float32Array(this.rows * this.around);
    this.old = new Float32Array(this.rows * this.around);
  }

  /** Lies around the surfaces of all `lofts`. */
  move(arm, lofts) {
    const { rows, upper, lower, around, far } = this;
    const { elbow, down, ahead, fore, palm, middle } = arm;
    const bend = add(down, fore);
    // The least distance: the arm without its muscles.
    for (let i = 0; i < rows; i++) far.fill(i < upper ? 0.027 : i === upper ? 0.03 : 0.027 - (0.009 * (i - upper)) / lower, i * around, (i + 1) * around);
    for (const { corners, columns, around: own } of lofts) {
      for (let to = 0; to < corners.length; to += 9) {
        if ((to / 9) % columns === own) continue;
        const x = corners[to] - elbow[0], y = corners[to + 1] - elbow[1], z = corners[to + 2];
        const above = x * bend[0] + y * bend[1] < 0;
        const [along, front] = above ? [down, ahead] : [fore, palm];
        const t = x * along[0] + y * along[1];
        const w = x * front[0] + y * front[1];
        const row = above ? (1 + t / UPPER) * upper : upper + 1 + (t / 0.255) * (lower - 1);
        if (row < 0 || row > rows - 1) continue;
        const turn = ((Math.atan2(z, w) / (2 * Math.PI) + 1) % 1) * around;
        const size = Math.hypot(w, z);
        for (const i of [Math.floor(row), Math.ceil(row)]) {
          for (const k of [Math.floor(turn), Math.ceil(turn) % around]) {
            const bin = i * around + k;
            if (size > far[bin]) far[bin] = size;
          }
        }
      }
    }
    this.blur(true);
    this.blur(false);
    this.blur(false);
    const cut = normalize(bend);
    this.loft.grid((i, k, corners, to) => {
      const angle = (2 * Math.PI * k) / around;
      const [c, s] = [Math.cos(angle), Math.sin(angle)];
      let size = far[i * around + k] + 0.003;
      let front = i < upper ? ahead : i > upper ? palm : middle;
      let at = i < upper ? scale(down, (UPPER * i) / upper) : i > upper ? mulAdd(elbow, fore, (0.255 * (i - upper - 1)) / (lower - 1)) : elbow;
      // The point of the elbow at the back, and the fold at its front.
      if (i === upper) size = Math.min(size, 0.034 - 0.01 * c * (c > 0 ? dot(middle, ahead) < 0.8 ? 1 : 0 : 0.6));
      if (i !== upper) {
        const lean = c * dot(front, cut);
        const room = -dot(sub(at, elbow), cut) - (i < upper ? 0.001 : -0.001);
        if (i < upper ? lean > 1e-6 : lean < -1e-6) size = Math.min(size, Math.max(0.002, room / lean));
      }
      for (let d = 0; d < 3; d++) corners[to + d] = at[d] + size * (c * front[d] + (d === 2 ? s : 0));
      // It ends softly at the shoulder and at the hand, which has its own skin.
      return -clamp(1 - (i - 1) / 4, 0, 1) - clamp((i - rows + 2.5) / 1.5, 0, 1);
    });
    return this.loft;
  }

  /** Spreads the largest distances to their neighbors, or makes all of them even. */
  blur(largest) {
    const { rows, around, far, old } = this;
    old.set(far);
    for (let i = 0; i < rows; i++) {
      const [up, down] = [Math.max(0, i - 1) * around, Math.min(rows - 1, i + 1) * around];
      for (let k = 0; k < around; k++) {
        const [l, r, m] = [(k + around - 1) % around, (k + 1) % around, i * around];
        far[m + k] = largest
          ? Math.max(old[m + k], 0.97 * Math.max(old[m + l], old[m + r], old[up + k], old[down + k]))
          : (4 * old[m + k] + old[m + l] + old[m + r] + old[up + k] + old[down + k]) / 8;
      }
    }
  }
}

/** Draws an arm for places of the elbow and the hand. */
export class Arm {
  constructor(view) {
    this.anatomy = new Anatomy(view);
    this.lofts = {};
    this.cover = new Cover();
  }

  loft(name, rows, around) {
    return (this.lofts[name] ??= new Loft(rows, around));
  }

  /** Points on the upper arm, on the forearm and on the shoulder blade. */
  pose(elbow, hand) {
    const down = normalize(elbow);
    const fore = normalize(sub(hand, elbow));
    const [ahead, palm] = [cross(SIDE, down), cross(SIDE, fore)];
    // The shoulder blade follows a lifted arm by a third of its angle.
    const turn = 0.33 * Math.max(0, Math.atan2(elbow[0], -elbow[1]) - 0.4);
    const [c, s] = [Math.cos(turn), Math.sin(turn)];
    Object.assign(this, { elbow, down, fore, ahead, palm, middle: normalize(add(ahead, palm)), blade: [[c, s, 0], [-s, c, 0], SIDE] });
  }

  at([part, x, y, z]) {
    if (part === "s") return [0, 1, 2].map((d) => x * this.blade[0][d] + y * this.blade[1][d] + z * SIDE[d]);
    const [along, front, from] = part === "u" ? [this.down, this.ahead, [0, 0, 0]] : [this.fore, this.palm, this.elbow];
    return [0, 1, 2].map((d) => from[d] + x * along[d] + y * front[d] + z * SIDE[d]);
  }

  /** A bone from a table in the frame of the upper arm or the forearm. */
  bone(name, part, table) {
    const front = part === "u" ? this.ahead : this.palm;
    const rings = table.map(([x, y, z, a, b, share]) => ({ at: this.at([part, x, y, z]), front, side: SIDE, a, b, share }));
    return { kind: BONE, loft: this.loft(name, rings.length, 20).rings(rings) };
  }

  bones() {
    const items = [this.bone("humerus", "u", humerus), this.bone("ulna", "f", ulna), this.bone("radius", "f", radius)];
    const [ahead, up] = this.blade;
    // The blade lies at an angle behind the ribs.
    const flat = normalize(add(scale(ahead, 0.85), [0, 0, -0.5]));
    const slices = blade.map(([x, y, z, a, b, share]) => ({ at: this.at(["s", x, y, z]), front: up, side: scale(flat, -1), a: b, b: a, share }));
    items.push({ kind: BONE, loft: this.loft("blade", slices.length, 20).rings(slices) });
    Object.entries({ ridge: RIDGE, hook: HOOK, collarbone: COLLARBONE }).forEach(([name, table]) => {
      const rows = smooth(table, 4 * table.length);
      const points = rows.map(([x, y, z]) => this.at(["s", x, y, z]));
      items.push({ kind: BONE, loft: this.loft(name, rows.length, 14).rings(tube(points, (i) => rows[i][3], (i) => rows[i][4])) });
    });
    return items;
  }

  /**
   * A muscle along a line. The belly has a `volume` in cubic centimeters and is `long` meters long. `out` moves it
   * away from the bone when it gets thick.
   */
  strand(name, line, { volume, long, middle, wide = 1, turn = 0, out = 0, active = 0.12, cord = 0.0028, bundles = 16, slant = 0 }) {
    const rows = 34;
    const { points, all } = even(line, rows);
    // The mean of the squared profile below is 0.56.
    const thick = Math.min(0.34 * long, Math.sqrt((1e-6 * volume) / (Math.PI * 0.56 * long)));
    const start = clamp(middle * all - long / 2, 0.01 * all, Math.max(0.01 * all, 0.99 * all - long));
    const [c, s] = [Math.cos((turn * Math.PI) / 180), Math.sin((turn * Math.PI) / 180)];
    const [flat, broad] = [1 / Math.sqrt(wide), Math.sqrt(wide)];
    const rings = points.map((at, i) => {
      const part = ((all * i) / (rows - 1) - start) / long;
      const round = part > 0 && part < 1 ? Math.sin(Math.PI * part) ** 0.75 : 0;
      const size = cord + (thick - cord) * round;
      const [front, side] = across(normalize(sub(points[Math.min(i + 1, rows - 1)], points[Math.max(i - 1, 0)])));
      const thin = add(scale(front, c), scale(side, s));
      const share = clamp(1.3 - 3.4 * round, 0, 1);
      return { at: mulAdd(at, thin, out * (size - cord) * flat), front: thin, side: add(scale(side, c), scale(front, -s)), a: size * (share > 0.99 ? 1 : flat), b: size * broad, share };
    });
    return { kind: MUSCLE, loft: this.loft(name, rows, 20).rings(rings), active, bundles, slant };
  }

  /** Muscles that are only drawn. */
  others(list, active) {
    return Object.entries(list).map(([name, { line, long, ...look }]) => {
      const points = line.map((p) => this.at(p));
      let all = 0;
      for (let i = 1; i < points.length; i++) all += Math.hypot(...sub(points[i], points[i - 1]));
      return this.strand(name, points, { ...look, long: long * all, active, bundles: name in SHOULDER ? 20 : 14 });
    });
  }

  /** A white cord through these points. */
  tendon(name, points, thick, wide = 1) {
    const line = even(points, 16).points;
    const size = typeof thick === "function" ? thick : () => thick;
    const rings = tube(line, (i) => size(i / 15), (i) => wide * size(i / 15), () => 1);
    return { kind: TENDON, loft: this.loft(name, 16, 12).rings(rings), bundles: 7 };
  }

  /** A fist, or an open hand if there is nothing to hold. */
  hand(open) {
    const point = (along, front, side) => this.at(["f", along, front, side]);
    const skin = (name, rings, around, solid) => ({ kind: SKIN, solid: true, color: skinColor, loft: this.loft(name, rings.length, around).rings(rings, null, solid) });
    const palm = smooth(PALM, 26);
    const items = [skin("palm", palm.map(([x, y, z, a, b]) => ({ at: point(x, y, z), front: this.palm, side: SIDE, a, b })), 28, (i) => clamp((palm[i][0] - 0.245) / 0.03, 0, 1))];
    FINGERS.forEach(([side, thick, long], n) => {
      const line = smooth(CURL.map(([angle, far], i) => {
        const turn = ((angle * long * (1 - 0.55 * open * (i / 6))) * Math.PI) / 180;
        const size = GRIP + far + 0.012 * open * i / 3;
        return [BAR[0] + size * Math.cos(turn) - 0.004 * (1 - long) * 10, BAR[1] + size * Math.sin(turn), side * (1 - 0.06 * i / 6)];
      }), 22);
      // Thicker at the joints, round at the tip.
      const joints = (i) => {
        const part = i / 21;
        const tip = Math.sqrt(Math.max(0, 1 - Math.max(0, (part - 0.93) / 0.07) ** 2));
        return Math.max(END, thick * (1.02 - 0.14 * part + 0.07 * Math.cos(6.3 * 3 * part - 0.6)) * tip);
      };
      items.push(skin(`finger${n}`, tube(line.map((p) => point(...p)), joints), 14, () => 1));
    });
    const thumb = smooth(THUMB, 18);
    const tip = (i) => Math.max(END, thumb[i][3] * Math.sqrt(Math.max(0, 1 - Math.max(0, (i / 17 - 0.9) / 0.1) ** 2)));
    items.push(skin("thumb", tube(thumb.map(([x, y, z]) => point(x, y - 0.012 * open, z + 0.012 * open)), tip), 16, () => 1));
    return items;
  }

  /** A kettlebell with this mass in kilograms. It hangs straight down. */
  weight(load, color) {
    if (!(load > 0)) return [];
    const [x, y] = this.at(["f", ...BAR, 0]);
    const size = ironBall(load);
    const low = Math.min(0.028, 0.6 * size);
    const top = 0.05 + size - Math.sqrt(size * size - low * low);
    const half = [[0, 0], [0.036, 0], [0.051, 0.003], [0.057, 0.013], [0.055, 0.032], [0.9 * low + 0.006, top - 0.004], [0.8 * low, top + 0.008]];
    const way = smooth([...half.slice(1).reverse().map(([z, h]) => [x, y - h, -z]), ...half.map(([z, h]) => [x, y - h, z])], 48);
    const ring = tube(way, (i) => (Math.abs(way[i][2]) < 0.04 && way[i][1] > y - 0.004 ? 0.0112 : 0.0095));
    const ball = Array.from({ length: 25 }, (_, i) => {
      const angle = (Math.PI * i) / 24;
      const down = Math.min(0.93, -Math.cos(angle));
      return { at: [x, y - 0.05 - size - size * down, 0], front: [1, 0, 0], side: SIDE, a: Math.max(END, size * Math.sin(angle)), b: Math.max(END, size * Math.sin(angle)) };
    });
    return [
      { kind: PLAIN, color, loft: this.loft("ball", ball.length, 32).rings(ball) },
      { kind: PLAIN, color: mix(color, "#8a8f98", 0.6), loft: this.loft("handle", ring.length, 12).rings(ring) },
    ];
  }

  /**
   * Draws everything. `muscles` are more things for `Anatomy.draw`, and `others` tells whether the muscles are
   * shown that no simulation moves. `cover` is how dense the skin is.
   */
  draw(elbow, hand, { muscles = () => [], others = [OTHERS, SHOULDER], load = 0, iron = colors.s1, cover = 0, lines = 1 } = {}) {
    this.pose(elbow, hand);
    const flesh = [...others.flatMap((list) => this.others(list, clamp(0.08 + 0.015 * load, 0, 0.4))), ...muscles(this)];
    const items = [...this.bones(), ...flesh, ...this.hand(load > 0 ? 0 : 1), ...this.weight(load, iron)];
    if (cover > 0) items.push({ kind: SKIN, color: skinColor, loft: this.cover.move(this, flesh.map((item) => item.loft)) });
    this.anatomy.draw(items, { cover, lines });
  }
}

/** The pull of one square meter of muscle in newtons, for the thickness of the pictures. */
const PULL = 7e5;
/** How the six muscles of a `MuscleArm` look. Two numbers for `z`: at the start and at the end. */
const SIX = [
  { z: [-0.026, 0.012], middle: 0.48, wide: 2.2, turn: 35, out: 0.35, bundles: 20 },
  { z: [-0.024, 0.012], middle: 0.48, wide: 2.2, turn: 145, out: 0.35, bundles: 20 },
  { z: [-0.006, 0.008], middle: 0.5, wide: 1.5, turn: 5, out: 0.8, bundles: 18 },
  { z: [0.002, -0.006], middle: 0.44, wide: 2, turn: 5, out: 0.8, bundles: 16 },
  { z: [-0.016, -0.006], middle: 0.46, wide: 1.5, turn: 190, out: 0.8, bundles: 20, slant: 5 },
  { z: [0.012, 0.004], middle: 0.42, wide: 1.8, turn: 165, out: 0.8, bundles: 20, slant: -5 },
];

/** Draws the arm of a `MuscleArm`, whose muscles are lines in a plane. */
export class ArmPicture {
  constructor(view, arm) {
    Object.assign(this, { source: arm, arm: new Arm(view) });
  }

  draw({ muscles = true, load = 0, cover = 0 } = {}) {
    const { source, arm } = this;
    const [elbow, hand] = places(source.joints());
    const [fibers, active] = [source.fibers(), source.activations()];
    const { brachialis: _, ...others } = OTHERS;
    arm.draw(elbow, hand, {
      load, cover,
      others: muscles ? [others, { outer: SHOULDER.outer }] : [],
      muscles: () => (muscles ? SIX : []).map(({ z, ...look }, i) => {
        const [now, best, strength] = fibers.subarray(3 * i, 3 * i + 3);
        const line = places(source.line(i));
        let all = 0;
        const far = line.map((p, k) => (all += k ? Math.hypot(...sub(p, line[k - 1])) : 0));
        line.forEach((p, k) => (p[2] = z[0] + ((z[1] - z[0]) * far[k]) / all));
        return arm.strand(`muscle${i}`, line, { ...look, volume: (1e6 * strength * best) / PULL, long: clamp(1.45 * now, 0.045, 0.9 * all), active: active[i] });
      }),
    });
  }
}
