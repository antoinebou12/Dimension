// The scene and its cameras. Most pictures of the page share the first one. All matrices, the cut at
// the frustum and the projection come from mathlib.

import { colors, fade } from "../../demos/js/view.js";
import { add, cross, dot, mulAdd, normalize, sub } from "../../demos/js/math.js";
import { digits } from "../../demos/js/ui.js";

const DEGREE = Math.PI / 180;
export const START = { fov: 34, near: 2.4, far: 11, aspect: 1.6, distance: 6.5, around: 32, height: 24 };
/** Height of an orthographic picture that shows the middle of the scene as large as a perspective does. */
export const matchingSize = ({ distance, fov }) => 2 * distance * Math.tan((fov * DEGREE) / 2);
/** What a visitor may choose: smallest and largest value, step, and the unit. */
export const RANGES = {
  fov: [12, 90, 1, "°"],
  size: [1.5, 12, 0.1, ""],
  near: [0.2, 5, 0.1, ""],
  far: [5.5, 20, 0.5, ""],
  distance: [3, 12, 0.1, ""],
  around: [-180, 180, 1, "°"],
  height: [0, 90, 1, "°"],
};

/** A number for people, with a real minus sign. */
export const num = (v, n = 3) => digits(Math.abs(v) < 5e-4 ? 0 : v, n).replace("-", "−");

/** A solid between two flat outlines on the heights `low` and `high`. The upper one is `top` times as large. */
function solid(name, color, [x, z], outline, low, high, top = 1) {
  const center = [x, (low + high) / 2, z];
  const ring = (y, size) => outline.map(([a, b]) => [x + size * a, y, z + size * b]);
  const [lower, upper] = [ring(low, 1), ring(high, top || 1e-3)];
  const sides = outline.map((_, i) => {
    const j = (i + 1) % outline.length;
    return top ? [lower[i], lower[j], upper[j], upper[i]] : [lower[i], lower[j], [x, high, z]];
  });
  const faces = [lower, ...(top ? [upper] : []), ...sides].map((points) => {
    const normal = normalize(cross(sub(points[1], points[0]), sub(points[2], points[0])));
    const middle = points.reduce((s, p) => mulAdd(s, p, 1 / points.length), [0, 0, 0]);
    // The corners go around counterclockwise if one looks from outside.
    const outward = dot(normal, sub(middle, center)) > 0;
    return { points: outward ? points : [...points].reverse(), normal: outward ? normal : normal.map((v) => -v) };
  });
  return { name, color, center, faces, corners: [...lower, ...upper] };
}

const square = (half) => [[-half, -half], [-half, half], [half, half], [half, -half]];
const round = (radius, count = 14) => Array.from({ length: count }, (_, i) => [radius * Math.cos((i * 2 * Math.PI) / count), radius * Math.sin((i * 2 * Math.PI) / count)]);
/** Names of theme colors, so that the scene follows the theme. The first two boxes are equally large. */
export const OBJECTS = [
  solid("box", "s1", [0, 0], square(0.7), 0, 1.4),
  solid("far box", "s1", [-2.3, -2.6], square(0.7), 0, 1.4),
  solid("pyramid", "s2", [2, -1.7], square(0.85), 0, 1.8, 0),
  solid("column", "s3", [-1.9, 1], round(0.42), 0, 1.9),
  solid("tower", "s2", [0.6, -5], square(0.55), 0, 3),
  solid("barrel", "s3", [3.9, -1.2], round(0.6), 0, 1.1),
];
/** The upper corners of the box in the middle. */
export const CORNERS = OBJECTS[0].corners.slice(4).map((at, i) => ({ name: "ABCD"[i], at }));
export const FLOOR = 7;

/** A list of points for mathlib. */
export const flat = (points) => Float32Array.from(points.flat());
const triples = (list) => Array.from({ length: list.length / 3 }, (_, i) => Array.from(list.subarray(3 * i, 3 * i + 3)));
/** Four numbers for each point: its place in the picture, its depth, and w. */
export function project(lib, matrix, points) {
  const list = lib.projectPoints(matrix, flat(points));
  return points.map((_, i) => Array.from(list.subarray(4 * i, 4 * i + 4)));
}

/**
 * A camera that looks at a target. `lens` goes from 0, a perspective with the angle `fov`, to 1, an
 * orthographic picture of the height `size`. In between, the eye has moved back.
 */
export class Camera {
  constructor(values = {}) {
    Object.assign(this, { target: [0, 0.7, 0], lens: 0 }, START, values);
    this.size ??= matchingSize(this);
    this.version = 0;
    this.known = null;
    this.followers = [];
  }

  /** Calls `change` now and whenever the camera moves. */
  follow(change) {
    this.followers.push(change);
    change();
  }

  /** Moves the camera. `set({ near: 2 })` keeps everything else. */
  set(values) {
    Object.assign(this, values);
    for (const [key, [lo, hi]] of Object.entries(RANGES)) this[key] = Math.max(lo, Math.min(hi, this[key]));
    this.far = Math.max(this.far, this.near + 0.5);
    this.version++;
    for (const change of this.followers) change();
  }

  /** Puts the camera at a place. It keeps looking at its target. */
  setPlace(place) {
    const [x, y, z] = sub(place, this.target);
    const distance = Math.hypot(x, y, z);
    this.set({ distance, around: Math.atan2(x, z) / DEGREE, height: Math.asin(y / distance) / DEGREE });
  }

  /** How far the eye is from the target. */
  get eyeDistance() {
    return this.distance / (1 - this.lens);
  }

  /**
   * What the camera sees now. All pictures use this one result, so they always agree. `parts` are the
   * faces of the objects: `whole` is the face, and `seen` the part of it that lies in the frustum.
   */
  look(lib) {
    if (this.known?.version === this.version) return this.known;
    for (const matrix of this.known ? [this.known.view, this.known.projection, this.known.both] : []) matrix.free();
    const { fov, size, near, far, aspect, distance, target, lens } = this;
    const [sa, ca, sh, ch] = [this.around, this.height].flatMap((v) => [Math.sin(v * DEGREE), Math.cos(v * DEGREE)]);
    const back = [ch * sa, sh, ch * ca];
    const place = mulAdd(target, back, distance);
    // Straight up in the picture, also for a camera that looks down from above.
    const view = lib.WasmCg.lookAtRh(...place, ...target, -sh * sa, ch, -sh * ca);
    const perspective = lib.WasmCg.newPerspective(aspect, fov * DEGREE, near, far);
    const [w, h] = [(aspect * size) / 2, size / 2];
    const orthographic = lib.WasmCg.newOrthographic(-w, w, -h, h, near, far);
    const projection = lib.betweenLenses(perspective, orthographic, distance, lens);
    perspective.free();
    orthographic.free();
    const both = projection.mul(view);
    const row = (i) => [view.get(i, 0), view.get(i, 1), view.get(i, 2)];
    const corner = (x, y, z) => Array.from(lib.cubeToWorld(view, projection, x, y, z));
    const plane = (z) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]) => corner(x, y, z));
    const cut = (points) => triples(lib.clipToView(both, flat(points)));

    // The way to the eye. In an orthographic view, it is the same for all points.
    const toEye = (p) => mulAdd(mulAdd([0, 0, 0], sub(target, p), 1 - lens), back, distance);
    const depthOf = (p) => dot(back, sub(place, p));
    const objects = OBJECTS.map((object) => {
      const inside = object.corners.filter((p) => lib.isInView(both, ...p)).length;
      const parts = object.faces.map((face) => ({ ...face, whole: face.points, seen: cut(face.points) }));
      const visible = parts.some((part) => part.seen.length > 2);
      const state = inside === object.corners.length ? "inside" : visible ? "cut" : "outside";
      return { ...object, parts, state, away: lens < 0.99 ? Math.hypot(...toEye(object.center)) : depthOf(object.center) };
    });
    const floor = cut([[-FLOOR, 0, -FLOOR], [-FLOOR, 0, FLOOR], [FLOOR, 0, FLOOR], [FLOOR, 0, -FLOOR]]);
    const nearPlane = plane(-1);
    this.known = {
      version: this.version, view, projection, both, place, back, right: row(0), up: row(1), objects, floor,
      toEye, depthOf, nearPlane, farPlane: plane(1),
      middle: mulAdd(place, back, -(near + far) / 2),
      /** Where the ray from a point to the eye comes by the camera, or a plane `behind` it. */
      rayStart(p, behind = 0) {
        const way = toEye(p);
        return mulAdd(p, way, (depthOf(p) + behind) / dot(back, way));
      },
      /** The place on the near plane for a place in the picture. */
      onNear: ([x, y]) => nearPlane[0].map((v, i) => v + ((x + 1) * (nearPlane[1][i] - v) + (y + 1) * (nearPlane[3][i] - v)) / 2),
    };
    return this.known;
  }
}

/** The camera of all pictures but the last ones. */
export const camera = new Camera();

/** Changes numbers smoothly. `write` gets them on the way. */
export class Glide {
  constructor(write, seconds = 1.4) {
    Object.assign(this, { write, seconds, goal: null });
  }

  to(from, goal) {
    Object.assign(this, { from, goal, time: 0 });
  }

  stop() {
    this.goal = null;
  }

  step(dt) {
    if (!this.goal) return;
    this.time = Math.min(1, this.time + Math.max(dt, 1e-3) / this.seconds);
    const t = this.time * this.time * (3 - 2 * this.time);
    const now = Object.entries(this.goal).map(([key, end]) => [key, this.from[key] + (end - this.from[key]) * t]);
    if (this.time === 1) this.goal = null;
    this.write(Object.fromEntries(now));
  }
}

/** Dragging the picture of a camera moves the camera around its target. */
export function dragToTurn(canvas, camera, onStart) {
  let last = null;
  canvas.style.cursor = "grab";
  canvas.addEventListener("pointerdown", (e) => {
    last = [e.clientX, e.clientY];
    canvas.setPointerCapture(e.pointerId);
    onStart?.();
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!last) return;
    const around = camera.around - 0.35 * (e.clientX - last[0]);
    camera.set({ around: ((around + 540) % 360) - 180, height: camera.height + 0.35 * (e.clientY - last[1]) });
    last = [e.clientX, e.clientY];
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (last = null));
}

/** The faces that the camera sees, the farthest object first, with their corners in the picture. */
export function visibleFaces(lib, now) {
  const faces = [];
  for (const object of [...now.objects].sort((a, b) => b.away - a.away)) {
    for (const part of object.parts) {
      if (part.seen.length < 3 || dot(part.normal, now.toEye(part.whole[0])) <= 0) continue;
      faces.push({ ...part, color: object.color, corners: project(lib, now.both, part.seen) });
    }
  }
  return faces;
}

/** Adds a shape to a 3D picture. Shapes with the same depth keep their order. */
export function shape(view, points, { depth, fill, stroke, width = 1, dash = [], cull = false, matrix = null }) {
  const p = (matrix ?? points).map((q) => view.project(q));
  if (p.length < 3) return;
  if (cull) {
    const area = p.reduce((s, q, i) => s + q[0] * p[(i + 1) % p.length][1] - p[(i + 1) % p.length][0] * q[1], 0);
    // The screen has y downward, so a face that looks at the reader has a negative area.
    if (area >= 0) return;
  }
  view.push(depth ?? p.reduce((s, q) => s + q[2], 0) / p.length, (c) => {
    c.beginPath();
    p.forEach((q, i) => (i ? c.lineTo(q[0], q[1]) : c.moveTo(q[0], q[1])));
    c.closePath();
    if (fill) {
      c.fillStyle = fill;
      c.fill();
    }
    if (!stroke) return;
    c.setLineDash(dash);
    c.strokeStyle = stroke;
    c.lineWidth = width;
    c.lineJoin = "round";
    c.stroke();
    c.setLineDash([]);
  });
}

/** The body of a camera with its eye at a place, and the lens in front. */
export function drawCamera(view, eye, { right, up, back }) {
  const at = (x, y, z) => add(add(mulAdd(eye, right, x), mulAdd([0, 0, 0], up, y)), mulAdd([0, 0, 0], back, z));
  const depth = view.project(eye)[2] + 0.5;
  const block = (front, rear, near, far, color) => {
    const ring = ([w, t], z) => [[-w, -t], [w, -t], [w, t], [-w, t]].map(([x, y]) => at(x, y, z));
    const [a, b] = [ring(front, near), ring(rear, far)];
    const faces = [a, [...b].reverse(), ...a.map((_, i) => [a[(i + 1) % 4], a[i], b[i], b[(i + 1) % 4]])];
    for (const face of faces) {
      const normal = normalize(cross(sub(face[1], face[0]), sub(face[2], face[0])));
      shape(view, face, { depth, fill: view.shade(color, normal), stroke: colors.stage, width: 0.8, cull: true });
    }
  };
  // The part that is farther from the reader comes first.
  const parts = [
    () => block([0.3, 0.22], [0.3, 0.22], 0.3, 1.05, colors["ink-2"]),
    () => block([0.2, 0.2], [0.12, 0.12], 0, 0.3, colors.ink),
  ];
  const away = view.project(at(0, 0, 1))[2] > view.project(eye)[2];
  for (const part of away ? parts.reverse() : parts) part();
}

/** The four sides of the frustum as a see-through pyramid. */
export function drawSides(view, near, far, color) {
  for (let i = 0; i < 4; i++) {
    const j = (i + 1) % 4;
    shape(view, [near[i], near[j], far[j], far[i]], { fill: fade(color, 0.055), depth: -500 });
    view.line(near[i], far[i], fade(color, 0.75), 1.5, { lift: -0.2 });
  }
  shape(view, far, { fill: fade(color, 0.05), stroke: fade(color, 0.75), width: 1.5, depth: -400 });
}
