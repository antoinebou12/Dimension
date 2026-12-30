/**
 * Pictures of vectors, lines and planes, flat or in space, for the demos about vectors, matrices and
 * equations. A point is [x, y] or [x, y, z] with z up, as in a textbook. Drawing is done by the
 * `View` of the algorithm pages.
 */
import { View, colors, draggable, fade, mix } from "../../demos/js/view.js";
import { stage } from "../../demos/js/ui.js";

// view.js knows three colors for series, and matrix-grid.css has a fourth one.
Object.defineProperty(colors, "s4", {
  get: () => (document.documentElement.dataset.theme === "dark" ? "#b97be0" : "#9b51c9"),
});

/** From a point of the textbook to the axes of `View`, where y is up, and back. */
const toView = (p) => (p.length > 2 ? [p[0], p[2], -p[1]] : [p[0], p[1], 0]);
const fromView = (p, size) => (size > 2 ? [p[0], -p[2], p[1]] : [p[0], p[1]]);

export const plus = (a, b, s = 1) => a.map((x, i) => x + s * b[i]);
export const times = (a, s) => a.map((x) => x * s);
export const blend = (a, b, t) => a.map((x, i) => x + (b[i] - x) * t);
export const size = (a) => Math.hypot(...a);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const inner = (a, b) => a.reduce((sum, x, i) => sum + x * b[i], 0);

/** Column j of a flat n × n matrix. */
export const column = (m, n, j) => Array.from({ length: n }, (_, i) => m[i * n + j]);

const LABEL_FONT = "600 14px system-ui, sans-serif";

/** Places that one can drag to snap to tenths, and a bit stronger to whole numbers. */
const snap = (x) => (Math.abs(x - Math.round(x)) < 0.13 ? Math.round(x) : Math.round(x * 10) / 10) || 0;

export class Space {
  /** `handles()` lists what can be dragged: `{ at, move(point) }`. With `level`, it keeps its height. */
  constructor(root, label, { flat = true, handles = () => [] } = {}) {
    this.canvas = stage(root, label);
    this.view = new View(this.canvas, { flat: true, orbit: true, yaw: -0.5, pitch: 0.42 });
    this.flat = flat;
    draggable(this.view, () => handles().map(({ at, move, level }) => ({
      at: toView(at),
      reach: 26,
      move: (p, event) => {
        const place = level && !this.flat ? this.under(event, at[2]) : fromView(p, at.length);
        if (place) move(place.map(snap));
      },
    })));
    // A finger on a handle moves it, and elsewhere it scrolls the page.
    this.canvas.addEventListener("touchstart", (e) => this.view.busy && e.preventDefault(), { passive: false });
  }

  /** The point with this height below the pointer. Null if the pointer is above the horizon. */
  under(event, height) {
    const { origin, direction } = this.view.ray(event);
    if (direction[1] > -1e-3) return null;
    return fromView(plus(origin, direction, (height - origin[1]) / direction[1]), 3);
  }

  get flat() {
    return this.view.flat;
  }
  set flat(on) {
    if (this.view.flat !== on) this.goal = null;
    this.view.flat = on;
    this.view.dirty = true;
  }

  /**
   * Keeps these points in the picture. The first time it jumps there, later it glides, and it leaves
   * small changes alone, so that the ground does not move under a finger.
   */
  aim(points, { least = 2 } = {}) {
    if (this.view.busy) return;
    const all = points.map(toView);
    const range = [0, 1, 2].map((k) => [Math.min(...all.map((p) => p[k])), Math.max(...all.map((p) => p[k]))]);
    const target = range.map(([lo, hi]) => (lo + hi) / 2);
    const half = range.map(([lo, hi]) => Math.max(least, (hi - lo) / 2));
    const radius = Math.max(least, ...all.map((p) => size(plus(p, target, -1))));
    const fit = this.flat ? [half[0] * 1.2 + 0.2, half[1] * 1.25 + 0.2] : [radius * 1.12, radius * 1.08];
    const goal = { target, fit };
    const now = this.goal;
    if (!now) {
      this.goal = goal;
      return this.move(goal, 1);
    }
    const zoom = this.zoom(goal.fit) / this.zoom(now.fit);
    const shift = size(plus(target, now.target, -1)) * this.zoom(now.fit);
    if (zoom < 0.98 || zoom > 1.35 || shift > 45) this.goal = goal;
  }

  /** Pixels per unit for a fit. */
  zoom([x, y]) {
    return Math.min(this.view.width / (2 * x), this.view.height / (2 * y));
  }

  move({ target, fit }, t) {
    const { view } = this;
    view.target = blend(view.target, target, t);
    view.fit = blend(view.fit, fit, t);
    view.scale = this.zoom(view.fit);
    view.far = 5 * Math.max(...view.fit);
  }

  /** Glides toward the goal. True if the picture has to be drawn again. */
  tick(dt) {
    const { view, goal } = this;
    const turned = view.dirty;
    view.dirty = false;
    if (!goal) return turned;
    const off = size(plus(goal.target, view.target, -1)) * view.scale + Math.abs(this.zoom(goal.fit) / view.scale - 1) * 300;
    if (off < 0.4) return turned;
    this.move(goal, view.busy ? 0 : 1 - Math.exp(-6 * dt));
    return true;
  }

  start() {
    this.view.clear();
    this.labels = [];
  }
  finish() {
    this.placeLabels();
    this.view.flush();
  }

  /** The distance between grid lines: 1, 2, 5, 10 … so that they are at least `least` pixels apart. */
  spacing(least = 44) {
    const raw = least / this.view.scale;
    const base = 10 ** Math.floor(Math.log10(raw));
    return Math.max(0.1, [1, 2, 5, 10].map((m) => m * base).find((step) => step >= raw));
  }

  /** Grid lines, axes and numbers of the plane, or a floor and three axes in space. */
  ground({ names = ["x", "y", "z"], reach = 3, numbers = true } = {}) {
    if (!this.flat) return this.floor(names, reach);
    const { view } = this;
    const step = this.spacing();
    const [x0, y0] = [view.target[0] - view.width / 2 / view.scale, view.target[1] - view.height / 2 / view.scale];
    const [x1, y1] = [x0 + view.width / view.scale, y0 + view.height / view.scale];
    const [ox, oy] = view.project([0, 0, 0]);
    const line = (c, a, b) => {
      c.moveTo(...a);
      c.lineTo(...b);
    };
    view.push(-1e5, (c) => {
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.beginPath();
      for (let x = Math.ceil(x0 / step) * step; x <= x1; x += step) line(c, [ox + x * view.scale, 0], [ox + x * view.scale, view.height]);
      for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) line(c, [0, oy - y * view.scale], [view.width, oy - y * view.scale]);
      c.stroke();
      c.strokeStyle = colors.muted;
      c.lineWidth = 1.5;
      c.beginPath();
      line(c, [ox, 0], [ox, view.height]);
      line(c, [0, oy], [view.width, oy]);
      c.stroke();
      if (!numbers) return;
      c.fillStyle = colors.muted;
      c.font = "12px system-ui, sans-serif";
      // The numbers stay at the edge if the axis is outside of the picture.
      const [left, base] = [Math.min(Math.max(ox, 22), view.width - 4), Math.min(Math.max(oy, 4), view.height - 18)];
      const text = (v) => String(Number(v.toFixed(6))).replace("-", "−");
      c.textAlign = "center";
      for (let x = Math.ceil(x0 / step) * step; x <= x1; x += step)
        if (Math.abs(x) > 1e-9 && ox + x * view.scale < view.width - 24) c.fillText(text(x), ox + x * view.scale, base + 14);
      c.textAlign = "right";
      for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step)
        if (Math.abs(y) > 1e-9 && oy - y * view.scale > 22) c.fillText(text(y), left - 5, oy - y * view.scale + 4);
    });
    if (oy > 0 && oy < view.height) this.label([view.width - 12, oy - 14], names[0], colors.ink, true);
    if (ox > 0 && ox < view.width) this.label([ox + 14, 12], names[1], colors.ink, true);
  }

  floor(names, reach) {
    const { view } = this;
    const step = this.spacing(16);
    const edge = Math.ceil(reach / step) * step;
    for (let i = -edge; i <= edge + 1e-9; i += step)
      for (const [a, b] of [[[i, -edge, 0], [i, edge, 0]], [[-edge, i, 0], [edge, i, 0]]])
        view.line(toView(a), toView(b), colors.line, 1, { lift: -1e4 });
    names.forEach((name, k) => {
      const axis = [0, 1, 2].map((i) => (i === k ? edge * 1.12 : 0));
      view.arrow([0, 0, 0], toView(axis), colors.muted, 1.5, -1e3);
      this.label(this.pixel(times(axis, 1.06)), name, colors["ink-2"], true);
    });
  }

  /** An arrow with a `name` behind its tip, or beside its middle, on the side that is `away` from a point. */
  arrow(from, to, color, { width = 3.2, name, lift = 0, away } = {}) {
    this.view.arrow(toView(from), toView(plus(to, from, -1)), color, width, lift);
    if (!name) return;
    const [p, q] = [this.pixel(from), this.pixel(to)];
    const long = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
    const [ux, uy] = [(q[0] - p[0]) / long, (q[1] - p[1]) / long];
    const wide = 14 + 3 * name.length;
    if (away) this.beside(from, to, name, color, away);
    else this.label([q[0] + ux * (wide + 4), q[1] + uy * 20], name, color);
  }

  /** Text beside the middle of a line, on the side that is away from a point. */
  beside(from, to, text, color, away) {
    const [p, q, r] = [this.pixel(from), this.pixel(to), this.pixel(away)];
    const long = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
    const [ux, uy] = [(q[0] - p[0]) / long, (q[1] - p[1]) / long];
    const side = (r[0] - p[0]) * uy - (r[1] - p[1]) * ux > 0 ? 1 : -1;
    this.label([(p[0] + q[0]) / 2 - uy * (14 + 3 * text.length) * side, (p[1] + q[1]) / 2 + ux * 17 * side], text, color);
  }

  /** Text around a place in pixels. It makes way for earlier ones, and with `late` for all others. */
  label(at, text, color = colors.ink, late = false) {
    if (text) this.labels.push({ at, text, color, late });
  }

  placeLabels() {
    const { view } = this;
    const c = view.context;
    c.font = LABEL_FONT;
    const taken = [];
    for (const { at: [x, y], text, color } of this.labels.sort((a, b) => a.late - b.late)) {
      const half = c.measureText(text).width / 2 + 5;
      const within = (px, py) => [Math.min(Math.max(px, half), view.width - half), Math.min(Math.max(py, 12), view.height - 10)];
      const free = ([px, py]) => taken.every((t) => Math.abs(px - t.x) >= half + t.half || Math.abs(py - t.y) >= 18);
      const places = [[0, 0], [0, -19], [0, 19], [0, -38], [0, 38], [2 * half, 0], [-2 * half, 0]].map(([dx, dy]) => within(x + dx, y + dy));
      const [cx, cy] = places.find(free) ?? places[0];
      taken.push({ x: cx, y: cy, half });
      view.push(1e6, () => {
        c.font = LABEL_FONT;
        c.textAlign = "center";
        c.lineWidth = 5;
        c.lineJoin = "round";
        c.strokeStyle = colors.stage;
        c.strokeText(text, cx, cy + 5);
        c.fillStyle = color;
        c.fillText(text, cx, cy + 5);
      });
    }
  }

  /** Place of a point in pixels, for `label`. */
  pixel(p, dx = 0, dy = 0) {
    const [x, y] = this.view.project(toView(p));
    return [x + dx, y + dy];
  }

  line(a, b, color, width = 2, options = {}) {
    this.view.line(toView(a), toView(b), color, width, options);
  }

  dot(p, color, { radius = 6, lift = 2 } = {}) {
    this.view.dot(toView(p), radius, color, { lift });
  }

  /** Something that one can drag, such as the tip of an arrow, has a ring around it. */
  handle(p, color) {
    const [x, y] = this.pixel(p);
    this.view.push(9e4, (c) => {
      c.beginPath();
      c.arc(x, y, 12, 0, 7);
      c.fillStyle = fade(color, 0.22);
      c.fill();
      c.lineWidth = 1.5;
      c.strokeStyle = fade(color, 0.8);
      c.stroke();
    });
  }

  polygon(points, options) {
    this.view.polygon(points.map(toView), options);
  }

  /** All p with normal · p = d as a line through the whole plane. */
  wholeLine(normal, d, color, width = 3, options = {}) {
    const long = inner(normal, normal);
    if (long < 1e-18) return;
    const { view } = this;
    const middle = fromView(view.target, 2);
    const foot = plus(middle, normal, (d - inner(normal, middle)) / long);
    const reach = (2 * (view.width + view.height)) / view.scale;
    if (size(plus(foot, middle, -1)) > reach) return;
    const along = times([-normal[1], normal[0]], reach / Math.sqrt(long));
    this.line(plus(foot, along, -1), plus(foot, along), color, width, options);
  }

  /** The planes `[normal, d, color]` inside of a cube, with the lines in which two of them meet. */
  planes(all, middle, reach) {
    const sheets = all.map(([normal, d]) => sheet(normal, d, middle, reach));
    all.forEach(([, , color], i) => {
      let pieces = [sheets[i]].filter((s) => s.length > 2);
      if (!pieces.length) return;
      this.polygon(sheets[i], { stroke: color, width: 2 });
      // Planes go through each other, so each one is cut at the others. Then far to near is right.
      all.forEach(([normal, d], k) => {
        if (k === i || size(normal) < 1e-9) return;
        pieces = pieces.flatMap((piece) => [cut(piece, normal, d), cut(piece, times(normal, -1), -d)]).filter((s) => s.length > 2);
      });
      for (const piece of pieces) this.polygon(piece, { fill: fade(color, 0.3) });
    });
    for (let i = 0; i < all.length; i++)
      for (let k = i + 1; k < all.length; k++) {
        if (sheets[i].length < 3 || sheets[k].length < 3) continue;
        const ends = seam(sheets[i], all[k]);
        if (ends) this.line(...ends, mix(mix(all[i][2], all[k][2], 0.5), colors.ink, 0.35), 2.5, { lift: 0.02 });
      }
  }

  /** The edges of a cube around a point, with the names of the axes. */
  cube(middle, reach, names = ["x", "y", "z"]) {
    const corner = (bits) => middle.map((x, i) => x + (bits >> i & 1 ? reach : -reach));
    for (let bits = 0; bits < 8; bits++)
      for (let i = 0; i < 3; i++) if (!(bits >> i & 1)) this.line(corner(bits), corner(bits | (1 << i)), colors.line, 1.2, { lift: -50 });
    names.forEach((name, i) => {
      const from = [middle[0] - reach, middle[1] - reach, middle[2] - reach];
      const to = from.map((x, k) => x + (k === i ? 2 * reach : 0));
      const [p, q] = [this.pixel(from), this.pixel(to)];
      this.view.arrow(toView(from), toView(plus(to, from, -1)), colors.muted, 1.6, -40);
      const long = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      this.label([q[0] + ((q[0] - p[0]) / long) * 14, q[1] + ((q[1] - p[1]) / long) * 14], name, colors["ink-2"]);
    });
  }
}

/** The part of a polygon with normal · p ≤ d. */
function cut(points, normal, d) {
  const out = [];
  points.forEach((p, i) => {
    const q = points[(i + 1) % points.length];
    const [a, b] = [inner(normal, p) - d, inner(normal, q) - d];
    if (a <= 0) out.push(p);
    if (a * b < 0) out.push(blend(p, q, a / (a - b)));
  });
  return out;
}

/** The part of a plane inside of a cube. */
function sheet(normal, d, middle, reach) {
  const long = size(normal);
  if (long < 1e-9) return [];
  const n = times(normal, 1 / long);
  const foot = plus(middle, n, d / long - inner(n, middle));
  const least = n.map(Math.abs).indexOf(Math.min(...n.map(Math.abs)));
  const u = cross(n, [0, 1, 2].map((i) => Number(i === least)));
  const v = cross(n, u);
  const far = (4 * reach) / size(u);
  let points = [[1, 1], [-1, 1], [-1, -1], [1, -1]].map(([a, b]) => plus(plus(foot, u, a * far), v, b * far));
  for (let i = 0; i < 3; i++)
    for (const side of [1, -1]) {
      const wall = [0, 1, 2].map((k) => (k === i ? side : 0));
      points = cut(points, wall, side * middle[i] + reach);
    }
  return points;
}

/** The two points where the edge of a sheet meets another plane. */
function seam(points, [normal, d]) {
  const ends = [];
  points.forEach((p, i) => {
    const q = points[(i + 1) % points.length];
    const [a, b] = [inner(normal, p) - d, inner(normal, q) - d].map((x) => (Math.abs(x) < 1e-9 ? 0 : x));
    if (!a) ends.push(p);
    else if (a * b < 0) ends.push(blend(p, q, a / (a - b)));
  });
  return ends.length === 2 ? ends : null;
}
