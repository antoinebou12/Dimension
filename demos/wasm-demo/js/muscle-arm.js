// An arm with bones and muscles in 3D, for the page about muscles.
//
// The simulation only knows lines: from where to where each muscle goes, and how long its fibers are.
// The round bellies are made here. Each one keeps its volume, so it gets thick when it gets short.

import { colors, mix } from "./view.js";
import { add, clamp, cross, normalize, scale, sub } from "./math.js";
import { Solids } from "./solids.js";

/** Lengths of both bones and distance from the elbow to the wrist, in meters. */
const UPPER = 0.3;
const WRIST = 0.27;
/** The pull of one square meter of muscle in newtons, for the thickness of the pictures. */
const PULL = 9e5;
/** Radius of a tendon. */
const TENDON = 0.0035;
/** For each muscle: its shift to the side, and where the middle of its belly is. */
const LOOKS = [[-0.004, 0.46], [0.006, 0.5], [0.009, 0.47], [-0.004, 0.42], [-0.014, 0.45], [0.012, 0.42]];
const FRONT = [true, false, true, true, false, false];

/** A round mesh for `Solids` along a line of rings: `{ at, radius, core, wide }`. */
export class Tube {
  constructor(rings, around = 16) {
    this.around = around;
    this.count = rings.length;
    this.faces = new Float32Array(42 * around * (rings.length - 1));
    this.lines = new Float32Array(0);
    this.move(rings);
  }

  /** Takes over new places for the same number of rings. */
  move(rings) {
    const { around, faces, count } = this;
    if (rings.length !== count) throw new Error(`a tube with ${count} rings cannot take ${rings.length}`);
    const corners = new Float32Array(7 * around * count);
    rings.forEach(({ at, radius, core = 0, wide = 1 }, i) => {
      const [before, after] = [rings[Math.max(0, i - 1)], rings[Math.min(count - 1, i + 1)]];
      const way = sub(after.at, before.at);
      const far = Math.hypot(...way) || 1e-9;
      const along = scale(way, 1 / far);
      const slope = clamp((after.radius - before.radius) / far, -3, 3);
      const side = normalize(cross(along, Math.abs(along[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0]));
      const other = cross(along, side);
      for (let k = 0; k < around; k++) {
        const angle = (2 * Math.PI * k) / around;
        const [c, s] = [Math.cos(angle), Math.sin(angle)];
        const out = [0, 1, 2].map((d) => c * side[d] + s * wide * other[d]);
        const lean = normalize([0, 1, 2].map((d) => c * side[d] + (s / wide) * other[d] - slope * along[d]));
        corners.set([...[0, 1, 2].map((d) => at[d] + radius * out[d]), ...lean, core], 7 * (i * around + k));
      }
    });
    let to = 0;
    for (let i = 0; i + 1 < count; i++) {
      for (let k = 0; k < around; k++) {
        const next = (k + 1) % around;
        const [a, b, c, d] = [i * around + k, i * around + next, (i + 1) * around + k, (i + 1) * around + next];
        for (const v of [a, b, c, b, d, c]) {
          faces.set(corners.subarray(7 * v, 7 * v + 7), to);
          to += 7;
        }
      }
    }
    this.moved = true;
  }

  // Only needed without WebGL.
  get points() {
    return Array.from({ length: this.faces.length / 7 }, (_, i) => [...this.faces.subarray(7 * i, 7 * i + 3)]);
  }

  get triangles() {
    return Uint32Array.from({ length: this.faces.length / 7 }, (_, i) => i);
  }

  get cuts() {
    return Array.from({ length: this.faces.length / 21 }, (_, i) => this.faces[21 * i + 6] > 0.5);
  }
}

/** Rings along a straight bone, from pairs of a distance from its start and a radius. */
function lathe(from, to, profile, more = {}) {
  const way = normalize(sub(to, from));
  return profile.map(([far, radius]) => ({ at: add(from, scale(way, far)), radius, ...more }));
}

/** A profile with a round end at both sides, as pairs of a distance and a radius. */
export const ball = (radius, middle = 0, steps = 10) =>
  Array.from({ length: steps + 1 }, (_, i) => {
    const angle = (Math.PI * i) / steps;
    return [middle - radius * Math.cos(angle), Math.max(1e-5, radius * Math.sin(angle))];
  });

const UPPER_BONE = [[-0.024, 1e-5], [-0.02, 0.014], [-0.01, 0.023], [0.002, 0.025], [0.016, 0.021], [0.035, 0.013], [0.07, 0.0105], [0.22, 0.0105], [0.262, 0.013], [0.285, 0.0165], [0.3, 0.017], [0.312, 0.012], [0.317, 1e-5]];
const LOWER_BONE = [[-0.02, 1e-5], [-0.017, 0.009], [-0.006, 0.0135], [0.012, 0.0135], [0.04, 0.0105], [0.1, 0.009], [0.21, 0.009], [0.25, 0.0125], [0.268, 0.013], [0.278, 1e-5]];
const HAND = [[0, 1e-5], [0.004, 0.013], [0.022, 0.021], [0.05, 0.027], [0.08, 0.027], [0.098, 0.018], [0.106, 1e-5]];
/** Height, radius to the front, and how much wider it is to the side. */
const TRUNK = [[-0.5, 0.075, 1.5], [-0.42, 0.09, 1.6], [-0.3, 0.086, 1.5], [-0.15, 0.108, 1.45], [-0.03, 0.108, 1.45], [0.04, 0.085, 1.45], [0.075, 0.05, 1.3], [0.095, 0.036, 1.1], [0.15, 0.036, 1]];

export const bone = () => mix("#dccca6", colors.stage, 0.12);
export const tendon = () => mix("#f1e7cf", colors.stage, 0.1);
/** Light when it rests, and dark red when it is fully active. */
export const flesh = (active) => mix(mix(colors.bad, colors.stage, 0.55), mix(colors.bad, "#000000", 0.12), clamp(active, 0, 1));

/** Splits a flat array into points in the plane of the arm. */
export const places = (flat, z = 0) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], z]);

/** Places at even distances along a line, with softer corners. */
export function even(points, count) {
  const ends = [0];
  for (let i = 1; i < points.length; i++) ends.push(ends[i - 1] + Math.hypot(...sub(points[i], points[i - 1])));
  const all = ends.at(-1);
  const out = [];
  let k = 1;
  for (let i = 0; i < count; i++) {
    const at = (all * i) / (count - 1);
    while (k < points.length - 1 && ends[k] < at) k++;
    const part = (at - ends[k - 1]) / (ends[k] - ends[k - 1] || 1);
    out.push(add(scale(points[k - 1], 1 - part), scale(points[k], part)));
  }
  for (let round = 0; round < 4; round++) {
    const old = out.map((p) => [...p]);
    for (let i = 1; i + 1 < count; i++) out[i] = [0, 1, 2].map((d) => (old[i - 1][d] + 2 * old[i][d] + old[i + 1][d]) / 4);
  }
  return { points: out, all };
}

/** The belly and the tendons of a muscle. */
function belly(line, [now, best, strength], muscle) {
  const [shift, middle] = LOOKS[muscle];
  const { points, all } = even(places(line, shift), 30);
  const long = clamp(1.35 * now, 0.045, 0.88 * all);
  // The mean of the squared profile below is 0.56.
  const thick = Math.min(0.3 * long, Math.sqrt(((strength / PULL) * best) / (Math.PI * 0.56 * long)));
  const start = clamp(middle * all - long / 2, 0.01 * all, 0.99 * all - long);
  return points.map((at, i) => {
    const part = ((all * i) / (points.length - 1) - start) / long;
    const round = part > 0 && part < 1 ? Math.sin(Math.PI * part) ** 0.75 : 0;
    const radius = TENDON + (thick - TENDON) * round;
    const way = normalize(sub(points[Math.min(i + 1, points.length - 1)], points[Math.max(i - 1, 0)]));
    // It lies on the bone and grows to the outside.
    const out = (FRONT[muscle] ? 1 : -1) * 0.6 * (radius - TENDON);
    return { at: add(at, [-way[1] * out, way[0] * out, 0]), radius, core: clamp(1.25 - 3 * round, 0, 1) };
  });
}

/** The bones of an arm, the trunk, the head and a weight in the hand, as things for `Solids`. */
export class Skeleton {
  constructor() {
    const down = [0, -1, 0];
    this.trunk = new Tube(TRUNK.map(([y, radius, wide]) => ({ at: [-0.02, y, -0.2], radius, wide })), 28);
    this.head = new Tube(ball(0.09, 0, 14).map(([y, radius]) => ({ at: [0.005, 0.25 + 1.15 * y, -0.2], radius, wide: 0.85 })), 24);
    this.upper = new Tube(lathe([0, 0, 0], down, UPPER_BONE));
    this.lower = new Tube(lathe([0, 0, 0], down, LOWER_BONE));
    this.hand = new Tube(lathe([0, 0, 0], down, HAND));
    this.weight = new Tube(ball(1, 0, 14).map(([y, radius]) => ({ at: [0, y, 0], radius })), 24);
  }

  /** The parts for an elbow and a hand at these places. */
  parts(elbow, hand, { body = true, load = 0, shadow = 0, iron = colors.s1 } = {}) {
    const fore = normalize(sub(hand, elbow));
    this.upper.move(lathe([0, 0, 0], elbow, UPPER_BONE.map(([far, r]) => [far * (Math.hypot(...elbow) / UPPER), r])));
    this.lower.move(lathe(elbow, hand, LOWER_BONE));
    this.hand.move(lathe(add(elbow, scale(fore, WRIST)), add(hand, scale(fore, 0.1)), HAND));
    const items = [];
    const calm = mix(colors.stage, colors.muted, 0.3 + shadow);
    if (body) items.push({ mesh: this.trunk, color: calm }, { mesh: this.head, color: calm });
    items.push({ mesh: this.upper, color: bone() }, { mesh: this.lower, color: bone() }, { mesh: this.hand, color: mix(bone(), colors.stage, 0.25) });
    if (load > 0) {
      const radius = Skeleton.size(load);
      this.weight.move(ball(radius, 0, 14).map(([y, r]) => ({ at: add(hand, [0, y - radius - 0.022, 0]), radius: r })));
      items.push({ mesh: this.weight, color: iron });
    }
    return items;
  }

  /** Radius of an iron ball with this mass. */
  static size(load) {
    return Math.cbrt((3 * load) / (4 * Math.PI * 7800));
  }
}

/** Draws the arm of a `MuscleArm`. */
export class ArmPicture {
  constructor(view, arm) {
    Object.assign(this, { view, arm, solids: new Solids(view), skeleton: new Skeleton() });
    this.muscles = LOOKS.map((_, i) => new Tube(belly(arm.line(i), arm.fibers().subarray(3 * i, 3 * i + 3), i)));
  }

  static size = Skeleton.size;

  /** The solid parts. `muscles` tells whether the round muscles are shown. */
  draw({ muscles = true, body = true, load = 0, shadow = 0 } = {}) {
    const { arm, solids } = this;
    const [elbow, hand] = places(arm.joints());
    const items = this.skeleton.parts(elbow, hand, { body, load, shadow });
    if (muscles) {
      const [fibers, active] = [arm.fibers(), arm.activations()];
      this.muscles.forEach((mesh, i) => {
        mesh.move(belly(arm.line(i), fibers.subarray(3 * i, 3 * i + 3), i));
        items.push({ mesh, color: flesh(active[i]), core: tendon() });
      });
    }
    solids.draw(items);
  }
}
