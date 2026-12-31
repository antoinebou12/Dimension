// A small canvas renderer: flat or perspective projection, depth-sorted drawing, orbit by drag.
// 2D canvas is enough for a few hundred shapes and runs in every browser, without WebGPU.

import { add, clamp, cross, dot, normalize, rotate, sub, mulAdd } from "./math.js";

/** Colors of the current theme, read from the CSS custom properties. */
export const colors = {};
const NAMES = [
  "s1", "s2", "s3", "ink", "ink-2", "muted", "line", "stage", "shape", "low", "high", "mid",
  "seq-0", "seq-1", "good", "bad",
];

export function readColors() {
  const css = getComputedStyle(document.documentElement);
  for (const name of NAMES) colors[name] = css.getPropertyValue(`--${name}`).trim();
}

const parsed = new Map();

/** Red, green and blue from 0 to 255. Takes #abc and #aabbcc. */
export function rgb(hex) {
  let value = parsed.get(hex);
  if (!value) {
    const full = hex.length === 4 ? hex.replace(/[0-9a-f]/gi, "$&$&") : hex;
    const n = parseInt(full.slice(1), 16);
    value = [n >> 16, (n >> 8) & 255, n & 255];
    parsed.set(hex, value);
  }
  return value;
}

/** Mixes two hex colors; `t` = 0 gives `a`. */
export function mix(a, b, t) {
  const [x, y] = [rgb(a), rgb(b)];
  const c = [0, 1, 2].map((i) => Math.round(x[i] + (y[i] - x[i]) * t));
  return `#${((c[0] << 16) | (c[1] << 8) | c[2]).toString(16).padStart(6, "0")}`;
}

/** The same color with an opacity. */
export function fade(hex, alpha) {
  const [r, g, b] = rgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

/** Sequential color for 0 to 1. */
export const sequential = (t) => mix(colors["seq-0"], colors["seq-1"], clamp(t, 0, 1));

/** Diverging color for −1 to 1 with a neutral middle. */
export const diverging = (t) =>
  mix(colors.mid, t < 0 ? colors.low : colors.high, Math.min(1, Math.abs(t)));

export const LIGHT = normalize([0.35, 0.85, 0.45]);
const BOX_FACES = [
  [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
  [[-1, 0, 0], [0, 0, 1], [0, 1, 0]],
  [[0, 1, 0], [0, 0, 1], [1, 0, 0]],
  [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
  [[0, 0, 1], [1, 0, 0], [0, 1, 0]],
  [[0, 0, -1], [0, 1, 0], [1, 0, 0]],
];

/** Turns a point around the z axis. */
export const lean = (x, y, angle) => [x * Math.cos(angle) - y * Math.sin(angle), x * Math.sin(angle) + y * Math.cos(angle)];

export class View {
  /**
   * @param canvas the canvas to draw on
   * @param options `target` is the point in the middle and `fit` the half width and height around
   *   it that must stay visible. `flat` looks straight at the XY plane. `tilt` may turn everything
   *   around the z axis through the target, in radians, so that the right side goes down.
   */
  constructor(canvas, { target = [0, 0, 0], fit = [4, 3], yaw = 0.6, pitch = 0.35, flat = false, orbit = !flat } = {}) {
    Object.assign(this, { canvas, target, fit, yaw, pitch, flat });
    this.context = canvas.getContext("2d");
    this.queue = [];
    this.resize();
    new ResizeObserver(() => this.resize()).observe(canvas);
    if (orbit) this.enableOrbit();
  }

  resize() {
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    this.width = this.canvas.clientWidth || 600;
    this.height = this.canvas.clientHeight || 400;
    this.canvas.width = Math.round(this.width * ratio);
    this.canvas.height = Math.round(this.height * ratio);
    this.context.setTransform(ratio, 0, 0, ratio, 0, 0);
    this.scale = Math.min(this.width / (2 * this.fit[0]), this.height / (2 * this.fit[1]));
    this.far = 5 * Math.max(...this.fit);
    this.dirty = true;
  }

  enableOrbit() {
    const { canvas } = this;
    let last = null;
    canvas.addEventListener("pointerdown", (e) => {
      if (this.busy) return;
      last = [e.clientX, e.clientY];
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!last || this.busy) return;
      this.turn((e.clientX - last[0]) * 0.008, (e.clientY - last[1]) * 0.008);
      last = [e.clientX, e.clientY];
    });
    const stop = () => (last = null);
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
    canvas.tabIndex = 0;
    canvas.addEventListener("keydown", (e) => {
      const step = { ArrowLeft: [-0.1, 0], ArrowRight: [0.1, 0], ArrowUp: [0, -0.1], ArrowDown: [0, 0.1] }[e.key];
      if (!step) return;
      e.preventDefault();
      this.turn(...step);
    });
  }

  turn(yaw, pitch) {
    this.yaw += yaw;
    this.pitch = clamp(this.pitch + pitch, -1.5, 1.5);
    this.dirty = true;
  }

  toView(p) {
    let [x, y, z] = sub(p, this.target);
    if (this.flat) return [x, y, z];
    if (this.tilt) [x, y] = lean(x, y, -this.tilt);
    const [sy, cy, sp, cp] = [Math.sin(this.yaw), Math.cos(this.yaw), Math.sin(this.pitch), Math.cos(this.pitch)];
    const depth = sy * x + cy * z;
    return [cy * x - sy * z, cp * y - sp * depth, sp * y + cp * depth];
  }

  fromView([x, y, z]) {
    if (this.flat) return [x, y, z];
    const [sy, cy, sp, cp] = [Math.sin(this.yaw), Math.cos(this.yaw), Math.sin(this.pitch), Math.cos(this.pitch)];
    const [up, depth] = [cp * y + sp * z, cp * z - sp * y];
    const [side, front] = [cy * x + sy * depth, cy * depth - sy * x];
    return [...(this.tilt ? lean(side, up, this.tilt) : [side, up]), front];
  }

  /** Columns of the matrix that `toView` applies, for WebGL. */
  matrix() {
    const at = this.toView(this.target);
    return [[1, 0, 0], [0, 1, 0], [0, 0, 1]].flatMap((axis) => sub(this.toView(add(this.target, axis)), at));
  }

  /** Screen position, depth (larger = closer) and pixels per unit at that depth. */
  project(p) {
    const [x, y, z] = this.toView(p);
    const k = this.scale * (this.flat ? 1 : this.far / Math.max(this.far - z, 0.05 * this.far));
    return [this.width / 2 + x * k, this.height / 2 - y * k, z, k];
  }

  /** World position under a pointer event, at the same depth as `anchor`. */
  unproject(event, anchor = this.target) {
    const box = this.canvas.getBoundingClientRect();
    const [, , z, k] = this.project(anchor);
    const x = (event.clientX - box.left - this.width / 2) / k;
    const y = (this.height / 2 - (event.clientY - box.top)) / k;
    return add(this.target, this.fromView([x, y, z]));
  }

  /** Ray from the eye through a pointer event. */
  ray(event) {
    const box = this.canvas.getBoundingClientRect();
    const x = (event.clientX - box.left - this.width / 2) / this.scale;
    const y = (this.height / 2 - (event.clientY - box.top)) / this.scale;
    const origin = add(this.target, this.fromView(this.flat ? [x, y, 100] : [0, 0, this.far]));
    return { origin, direction: this.fromView(this.flat ? [0, 0, -1] : [x, y, -this.far]) };
  }

  clear() {
    this.context.clearRect(0, 0, this.width, this.height);
    this.queue.length = 0;
  }

  /** Draws everything that was added since `clear`, far to near. */
  flush() {
    this.queue.sort((a, b) => a.depth - b.depth);
    for (const item of this.queue) item.draw(this.context);
    this.queue.length = 0;
  }

  push(depth, draw) {
    this.queue.push({ depth, draw });
  }

  line(a, b, color, width = 1.5, { dash, lift = 0 } = {}) {
    const [p, q] = [this.project(a), this.project(b)];
    this.push((p[2] + q[2]) / 2 + lift, (c) => {
      c.beginPath();
      c.moveTo(p[0], p[1]);
      c.lineTo(q[0], q[1]);
      c.setLineDash(dash ?? []);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.lineCap = "round";
      c.stroke();
      c.setLineDash([]);
    });
  }

  path(points, color, width = 1.5, options = {}) {
    for (let i = 1; i < points.length; i++) this.line(points[i - 1], points[i], color, width, options);
  }

  /** Arrow whose head keeps its size on screen. */
  arrow(from, vector, color, width = 2, lift = 0) {
    const [p, q] = [this.project(from), this.project(add(from, vector))];
    const [dx, dy] = [q[0] - p[0], q[1] - p[1]];
    const size = Math.hypot(dx, dy);
    if (size < 1) return;
    const head = Math.min(3.2 * width + 2, 0.6 * size);
    const [ux, uy] = [dx / size, dy / size];
    this.push(Math.max(p[2], q[2]) + lift, (c) => {
      c.beginPath();
      c.moveTo(p[0], p[1]);
      c.lineTo(q[0] - ux * head * 0.8, q[1] - uy * head * 0.8);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.lineCap = "round";
      c.stroke();
      c.beginPath();
      c.moveTo(q[0], q[1]);
      c.lineTo(q[0] - ux * head - uy * head * 0.5, q[1] - uy * head + ux * head * 0.5);
      c.lineTo(q[0] - ux * head + uy * head * 0.5, q[1] - uy * head - ux * head * 0.5);
      c.fillStyle = color;
      c.fill();
    });
  }

  /** Dot with a fixed radius in pixels and a ring in the background color. */
  dot(p, radius, color, { ring = true, lift = 0 } = {}) {
    const [x, y, z] = this.project(p);
    this.push(z + lift, (c) => {
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
      if (ring) {
        c.strokeStyle = colors.stage;
        c.lineWidth = 3;
        c.stroke();
      }
      c.fillStyle = color;
      c.fill();
    });
  }

  text(p, content, { dx = 8, dy = -8, color = colors.ink, align = "left", lift = 1e3 } = {}) {
    const [x, y, z] = this.project(p);
    this.push(z + lift, (c) => {
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = align;
      c.lineWidth = 4;
      c.lineJoin = "round";
      c.strokeStyle = colors.stage;
      c.strokeText(content, x + dx, y + dy);
      c.fillStyle = color;
      c.fillText(content, x + dx, y + dy);
    });
  }

  polygon(points, { fill, stroke, width = 1, cull = false, lift = 0, holes = [] } = {}) {
    const [p, ...inner] = [points, ...holes].map((ring) => ring.map((q) => this.project(q)));
    if (cull) {
      let area = 0;
      for (let i = 0; i < p.length; i++) {
        const q = p[(i + 1) % p.length];
        area += p[i][0] * q[1] - q[0] * p[i][1];
      }
      if (area >= 0) return; // screen y points down, so front faces have a negative area
    }
    const depth = p.reduce((s, q) => s + q[2], 0) / p.length;
    this.push(depth + lift, (c) => {
      c.beginPath();
      for (const ring of [p, ...inner]) {
        ring.forEach((q, i) => (i ? c.lineTo(q[0], q[1]) : c.moveTo(q[0], q[1])));
        c.closePath();
      }
      if (fill) {
        c.fillStyle = fill;
        c.fill("evenodd");
      }
      if (stroke) {
        c.strokeStyle = stroke;
        c.lineWidth = width;
        c.lineJoin = "round";
        c.stroke();
      }
    });
  }

  /** Flat-shaded color of a face. */
  shade(color, normal) {
    const lit = dot(normal, LIGHT);
    return lit > 0 ? mix(color, "#ffffff", 0.22 * lit) : mix(color, "#000000", -0.3 * lit);
  }

  /** Closed triangle mesh. `colorOf(triangle)` may color each face, and null leaves it out. */
  mesh(points, triangles, color, { edges = true, colorOf, alpha = 1, lift = 0 } = {}) {
    for (let i = 0; i < triangles.length; i += 3) {
      const t = [points[triangles[i]], points[triangles[i + 1]], points[triangles[i + 2]]];
      const own = colorOf ? colorOf(i / 3) : color;
      if (!own) continue;
      const normal = normalize(cross(sub(t[1], t[0]), sub(t[2], t[0])));
      const fill = this.shade(own, normal);
      const stroke = edges ? mix(fill, colors.stage, 0.35) : fill;
      this.polygon(t, {
        fill: alpha < 1 ? fade(fill, alpha) : fill,
        stroke: alpha < 1 ? (edges ? fade(stroke, alpha) : undefined) : stroke,
        width: 0.7, cull: true, lift,
      });
    }
  }

  box(center, half, q, color, { alpha = 1, outline } = {}) {
    for (const [n, u, v] of BOX_FACES) {
      const at = (a, b) => {
        const local = [0, 1, 2].map((i) => half[i] * (n[i] + a * u[i] + b * v[i]));
        return add(center, rotate(q, local));
      };
      const fill = this.shade(color, rotate(q, n));
      this.polygon([at(-1, -1), at(1, -1), at(1, 1), at(-1, 1)], {
        fill: alpha < 1 ? fade(fill, alpha) : fill,
        stroke: outline ?? mix(fill, colors.stage, 0.55),
        width: outline ? 2 : 1,
        cull: alpha === 1,
      });
    }
  }

  /** The twelve edges of an axis-aligned box. */
  wireBox(min, max, color, width = 1, options = {}) {
    const corner = (i) => [i & 1 ? max[0] : min[0], i & 2 ? max[1] : min[1], i & 4 ? max[2] : min[2]];
    for (let i = 0; i < 8; i++)
      for (const bit of [1, 2, 4]) if (!(i & bit)) this.line(corner(i), corner(i | bit), color, width, options);
  }

  ball(center, radius, color, { q, alpha = 1 } = {}) {
    const [x, y, z, k] = this.project(center);
    const r = radius * k;
    const axis = q && normalize(this.toView(add(this.target, rotate(q, [0, 1, 0]))));
    this.push(z, (c) => {
      c.globalAlpha = alpha;
      c.beginPath();
      c.arc(x, y, r, 0, 7);
      c.fillStyle = mix(color, "#000000", 0.16);
      c.fill();
      c.save();
      c.clip();
      c.beginPath();
      c.arc(x - 0.22 * r, y - 0.3 * r, 0.95 * r, 0, 7);
      c.fillStyle = mix(color, "#ffffff", 0.12);
      c.fill();
      if (axis) {
        // The equator of the ball, so that you can see it roll.
        c.beginPath();
        c.ellipse(x, y, r, r * Math.abs(axis[2]), Math.atan2(-axis[1], axis[0]) + Math.PI / 2,
          axis[2] > 0 ? 0 : Math.PI, axis[2] > 0 ? Math.PI : 2 * Math.PI);
        c.strokeStyle = mix(color, "#000000", 0.35);
        c.lineWidth = Math.max(1, 0.09 * r);
        c.stroke();
      }
      c.restore();
      c.globalAlpha = 1;
    });
  }

  capsule(a, b, radius, color, { alpha = 1, lift = 0 } = {}) {
    const [p, q] = [this.project(a), this.project(b)];
    const r = radius * (p[3] + q[3]) / 2;
    this.push((p[2] + q[2]) / 2 + lift, (c) => {
      c.globalAlpha = alpha;
      c.lineCap = "round";
      for (const [shift, width, tone] of [[0, 2, mix(color, "#000000", 0.16)], [0.16, 1.55, mix(color, "#ffffff", 0.12)]]) {
        c.beginPath();
        c.moveTo(p[0] - shift * r, p[1] - shift * r);
        c.lineTo(q[0] - shift * r + 0.01, q[1] - shift * r);
        c.strokeStyle = tone;
        c.lineWidth = width * r;
        c.stroke();
      }
      c.globalAlpha = 1;
    });
  }

  /** Grid on the floor, always behind everything else. */
  floor(size, step = 1, height = 0) {
    for (let i = -size; i <= size + 1e-6; i += step) {
      this.line([i, height, -size], [i, height, size], colors.line, 1, { lift: -1e4 });
      this.line([-size, height, i], [size, height, i], colors.line, 1, { lift: -1e4 });
    }
  }
}

/**
 * Lets the pointer move handles. `handles()` returns `{ at, move }` objects. A handle that is not part
 * of the scene has its place on the canvas in `pixel`.
 */
export function draggable(view, handles) {
  const { canvas } = view;
  let active = null;
  const nearest = (e) => {
    const box = canvas.getBoundingClientRect();
    let best = null;
    for (const handle of handles()) {
      const [x, y] = handle.pixel ?? view.project(handle.at);
      const d = Math.hypot(e.clientX - box.left - x, e.clientY - box.top - y);
      if (d < (handle.reach ?? 40) && (!best || d < best.d)) best = { handle, d };
    }
    return best?.handle;
  };
  canvas.addEventListener("pointerdown", (e) => {
    active = nearest(e);
    if (!active) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    active.move(view.unproject(e, active.at), e);
    view.dirty = true;
  });
  canvas.addEventListener("pointermove", (e) => {
    if (active) {
      active.move(view.unproject(e, active.at), e);
      view.dirty = true;
    } else {
      canvas.style.cursor = nearest(e) ? "grab" : "";
    }
  });
  const stop = () => {
    active = null;
    view.busy = false;
  };
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
}

/** Bodies, soft bodies and fluids of a PhysicsWorld. */
// `fluidColor(f)` returns the color of each particle of fluid `f`, or null to leave it out.
// Pass `particles` if you have read them already in this frame.
export class WorldPainter {
  constructor(world, { softBodies = 0, fluids = 0, colorOf } = {}) {
    this.world = world;
    this.shapes = world.shapes();
    this.colorOf = colorOf ?? ((i) => [colors.s1, colors.s2, colors.s3][i % 3]);
    this.surfaces = Array.from({ length: softBodies }, (_, i) => world.softSurface(i));
    this.fluids = Array.from({ length: fluids }, (_, i) => world.fluidRange(i));
  }

  draw(view, { sleeping = true, hidden, fluidColor, particles } = {}) {
    const { world, shapes } = this;
    const t = world.transforms();
    const asleep = sleeping ? world.sleeping() : null;
    for (let i = 0; i < t.length / 7; i++) {
      if (hidden?.has(i)) continue;
      const x = [t[7 * i], t[7 * i + 1], t[7 * i + 2]];
      const q = [t[7 * i + 3], t[7 * i + 4], t[7 * i + 5], t[7 * i + 6]];
      const [kind, a, b, c] = shapes.subarray(4 * i, 4 * i + 4);
      let color = this.colorOf(i);
      if (asleep?.[i]) color = mix(color, colors.stage, 0.45);
      if (kind === 1) view.ball(x, a, color, { q });
      if (kind === 2) view.capsule(add(x, rotate(q, [0, b, 0])), add(x, rotate(q, [0, -b, 0])), a, color);
      if (kind === 3) view.box(x, [a, b, c], q, color);
    }
    if (!this.surfaces.length && !this.fluids.length) return;
    const flat = particles ?? world.particles();
    const at = (i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
    if (this.surfaces.length) {
      const points = [];
      for (let i = 0; i < flat.length / 3; i++) points.push(at(i));
      for (const surface of this.surfaces) view.mesh(points, surface, colors.s3);
    }
    this.fluids.forEach(([start, count], f) => {
      const paint = fluidColor?.(f) ?? (() => colors.s1);
      for (let i = 0; i < count; i++) {
        const color = paint(i);
        if (!color) continue;
        const [x, y, z, k] = view.project(at(start + i));
        const r = Math.max(1.5, 0.055 * k);
        view.push(z, (c) => {
          c.fillStyle = color;
          c.beginPath();
          c.arc(x, y, r, 0, 7);
          c.fill();
        });
      }
    });
  }

  contacts(view, size = 0.25) {
    const c = this.world.contacts();
    for (let i = 0; i < c.length; i += 7) {
      const p = [c[i], c[i + 1], c[i + 2]];
      view.dot(p, 3, colors.ink, { lift: 50 });
      view.line(p, mulAdd(p, [c[i + 3], c[i + 4], c[i + 5]], size), colors.ink, 1.5, { lift: 50 });
    }
  }
}
