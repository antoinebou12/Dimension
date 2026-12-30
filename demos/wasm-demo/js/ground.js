// A function of two unknowns, from above as a map or tilted as a landscape in 3D. What a page draws at
// a place of the map lies on the ground in both pictures.
//
// The map is the same camera, straight above ground without hills. So one number between 0 and 1
// turns one picture into the other.

import { View, colors, mix, rgb } from "./view.js";
import { Surface, skin } from "./surface.js";
import { choice, h, stage } from "./ui.js";

const ABOVE = Math.PI / 2;
const SECONDS = 0.8;
/** Things behind a hill shine through this much. */
const BEHIND = 0.3;
/** All things on the ground keep the order that they have on the map. */
const FLATTEN = 1e-3;

const between = (a, b, t) => a + (b - a) * t;
const clamp = (v, low, high) => Math.max(low, Math.min(high, v));

export class Ground extends View {
  /**
   * `tall` is the height of the hills compared to the smaller half of `fit`, and `yaw` and `pitch`
   * are the first look in 3D. `wide` is the most that the ground is wide, compared to its depth. With a `leader`, it has no own buttons and does what the leader does.
   * With `keys`, the page uses the keyboard on the map. The other options are the ones of a flat `View`.
   */
  constructor(root, label, { className = "", tall = 0.8, yaw = 0.5, pitch = 0.9, wide = 1.6, solid = true, leader = null, keys = false, ...options } = {}) {
    const box = h("div", { class: "ground" });
    root.append(box);
    super(stage(box, label, className), { ...options, flat: true });
    Object.assign(this, { tall, wide, keys, look: { yaw, pitch }, first: { yaw, pitch }, part: 0, shape: null, shapeKey: "", followers: [] });
    this.enableOrbit();
    this.canvas.tabIndex = keys ? 0 : -1;
    leader?.followers.push(this);
    if (!leader) choice(box, "How to look at it", [["2d", "2D"], ["3d", "3D"]], solid ? "3d" : "2d", (id) => this.tilt(id === "3d"));
    if (solid) this.tilt(true, false);
  }

  get solid() {
    return !this.flat;
  }

  /** Left, lower, right and upper end of the map. */
  get area() {
    const [x, y] = [this.width / 2 / this.scale, this.height / 2 / this.scale];
    return new Float64Array([this.target[0] - x, this.target[1] - y, this.target[0] + x, this.target[1] + y]);
  }

  /** The part of the map that is the ground in 3D. */
  get land() {
    const [left, bottom, right, top] = this.area;
    const [middle, half] = [(left + right) / 2, Math.min((right - left) / 2, (this.wide / 2) * (top - bottom))];
    return new Float64Array([middle - half, bottom, middle + half, top]);
  }

  /** Goes to the picture in 3D, or back to the map. */
  tilt(solid, slowly = !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    this.followers.forEach((view) => view.tilt(solid, slowly));
    this.goal = solid ? 1 : 0;
    this.canvas.classList.toggle("grab", solid);
    this.canvas.tabIndex = solid || this.keys ? 0 : -1;
    cancelAnimationFrame(this.motion);
    let last = performance.now();
    const step = (now) => {
      const by = slowly ? (now - last) / 1000 / SECONDS : 1;
      last = now;
      this.part = this.goal > this.part ? Math.min(this.goal, this.part + by) : Math.max(this.goal, this.part - by);
      this.pose();
      if (this.part !== this.goal) this.motion = requestAnimationFrame(step);
    };
    step(last);
  }

  turn(yaw, pitch) {
    if (!this.goal) return;
    this.look.yaw += yaw;
    this.look.pitch = clamp(this.look.pitch + pitch, 0.12, ABOVE);
    this.pose();
    this.followers.forEach((view) => view.turn(yaw, pitch));
  }

  resize() {
    super.resize();
    this.frame = null;
    if (this.look) this.pose();
  }

  /** Puts the camera between both pictures. */
  pose() {
    const t = this.part * this.part * (3 - 2 * this.part);
    this.flat = t === 0;
    this.rise = t * this.tall * Math.min(...this.fit);
    this.yaw = t * this.look.yaw;
    this.pitch = between(ABOVE, this.look.pitch, t);
    const { middle, zoom } = (this.frame ??= this.fitted());
    this.center = middle.map((v, i) => between(i < 2 ? this.target[i] : 0, v, t));
    this.zoom = between(1, zoom, t);
    this.dirty = true;
  }

  /** The middle and the zoom with which the whole shape is on the stage in the first look. */
  fitted() {
    const { width, height, scale } = this;
    const [x, y] = [width / 2 / scale, height / 2 / scale];
    const box = [[-x, -y], [x, -y], [x, y], [-x, y]].flatMap(([a, b]) => [0, 1].map((up) => [this.target[0] + a, this.target[1] + b, up]));
    const rise = this.tall * Math.min(...this.fit);
    const ends = (this.shape?.ends ?? box).map(([a, b, up]) => [a, b, up * rise]);
    const now = [this.yaw, this.pitch, this.center];
    Object.assign(this, this.first, { center: [this.target[0], this.target[1], 0.4 * rise] });
    let zoom = 1;
    for (let i = 0; i < 4; i++) {
      const seen = ends.map((p) => {
        const [a, b, c] = this.toView(p);
        const k = this.far / (this.far - c);
        return [a * k, b * k];
      });
      const [left, right] = [Math.min(...seen.map(([a]) => a)), Math.max(...seen.map(([a]) => a))];
      const [low, high] = [Math.min(...seen.map(([, b]) => b)), Math.max(...seen.map(([, b]) => b))];
      zoom = Math.min((0.93 * 2 * x) / (right - left), (0.9 * 2 * y) / (high - low));
      const shift = this.fromView([(left + right) / 2, (low + high) / 2, 0]);
      this.center = this.center.map((v, k) => v + shift[k]);
    }
    const middle = this.center;
    [this.yaw, this.pitch, this.center] = now;
    return { middle, zoom };
  }

  // The space is x to the right, y to the back and z up. `View` has y up, so both turns are new.
  toView([x, y, z]) {
    if (this.flat && this.center === undefined) return super.toView([x, y, z]);
    const [dx, dy, dz] = [x - this.center[0], y - this.center[1], z - this.center[2]];
    const [sy, cy, sp, cp] = [Math.sin(this.yaw), Math.cos(this.yaw), Math.sin(this.pitch), Math.cos(this.pitch)];
    const depth = sy * dx - cy * dy;
    return [cy * dx + sy * dy, cp * dz - sp * depth, sp * dz + cp * depth];
  }

  fromView([x, y, z]) {
    const [sy, cy, sp, cp] = [Math.sin(this.yaw), Math.cos(this.yaw), Math.sin(this.pitch), Math.cos(this.pitch)];
    const depth = cp * z - sp * y;
    return [cy * x + sy * depth, sy * x - cy * depth, cp * y + sp * z];
  }

  /** `z` is the height above the ground. */
  project([x, y, z = 0]) {
    if (this.flat) return super.project([x, y, z]);
    const [a, b, c] = this.toView([x, y, this.level(x, y) + z]);
    const k = (this.scale * this.zoom * this.far) / Math.max(this.far - c, 0.05 * this.far);
    return [this.width / 2 + a * k, this.height / 2 - b * k, FLATTEN * c, k];
  }

  /** Draws on a flat sheet of glass at a height from 0 to 1 instead of the ground. */
  afloat(height, draw) {
    this.glass = height;
    draw();
    this.glass = null;
  }

  /** Height of the ground in the picture. */
  level(x, y) {
    if (this.glass != null) return this.rise * this.glass;
    return this.shape ? this.rise * clamp(this.shape.height(x, y), 0, 1.05) : 0;
  }

  /** A place on the map with a height from 0 to 1 that is not the one of the ground. */
  above(x, y, height) {
    return [x, y, this.flat ? 0 : this.rise * height - this.level(x, y)];
  }

  get eye() {
    return this.fromView([0, 0, this.far]).map((v, i) => v + this.center[i]);
  }

  /** Whether the ground is between a place and the eye. */
  hides([x, y, z = 0]) {
    if (this.flat || !this.shape) return false;
    const from = [x, y, this.level(x, y) + z];
    const way = this.eye.map((v, i) => v - from[i]);
    // Above the highest place, nothing can be in the way any more.
    const far = Math.min(1, (this.rise - from[2]) / Math.max(1e-9, way[2]));
    for (let i = 1; i <= 24; i++) {
      const t = far * (i / 24) ** 1.4;
      const [a, b, c] = way.map((v, k) => from[k] + t * v);
      if (this.shape.covers(a, b) && this.rise * this.shape.height(a, b) > c + 0.012 * this.rise) return true;
    }
    return false;
  }

  /** The direction on the canvas, with y down, of a direction on the map. */
  onCanvas([x, y]) {
    const [s, c] = [Math.sin(this.yaw), Math.cos(this.yaw)];
    return [c * x + s * y, Math.sin(this.pitch) * (s * x - c * y)];
  }

  /** The other way round. */
  fromCanvas([a, b]) {
    const [s, c, down] = [Math.sin(this.yaw), Math.cos(this.yaw), b / Math.sin(this.pitch)];
    return [c * a + s * down, s * a - c * down];
  }

  /** The place under a pointer event. */
  unproject(event, anchor = this.target) {
    if (this.flat) return super.unproject(event, anchor);
    const { at, height } = this.strike(event);
    if (!at) return [...anchor.slice(0, 2), 0];
    // Next to the ground, the height of the thing that is moved decides.
    return [...at(height ?? this.level(...anchor)).slice(0, 2), 0];
  }

  /** Whether a pointer event is on the ground, and not beside it. Always true on the map. */
  meets(event) {
    return this.flat || this.strike(event).height !== undefined;
  }

  /** Where the ray under a pointer event is at a height, and the height at which it meets the ground. */
  strike(event) {
    const box = this.canvas.getBoundingClientRect();
    const k = this.scale * this.zoom;
    const [a, b] = [(event.clientX - box.left - this.width / 2) / k, (this.height / 2 - (event.clientY - box.top)) / k];
    const [eye, way] = [this.eye, this.fromView([a, b, -this.far])];
    if (way[2] >= -1e-6) return {};
    const at = (height) => eye.map((v, i) => v + (way[i] * (height - eye[2])) / way[2]);
    const under = (height) => {
      const [x, y] = at(height);
      return (!this.shape || this.shape.covers(x, y)) && this.level(x, y) >= height;
    };
    const steps = 160;
    let k0 = 0;
    while (k0 < steps && !under(this.rise * (1 - k0 / steps))) k0++;
    if (k0 === steps) return { at };
    let [high, low] = [this.rise * (1 - (k0 - 1) / steps), this.rise * (1 - k0 / steps)];
    for (let i = 0; i < 12; i++) {
      const middle = 0.5 * (high + low);
      if (under(middle)) low = middle;
      else high = middle;
    }
    return { at, height: low };
  }

  /**
   * Changes the ground when the `key` changes. A shape has `height(x, y)` from 0 to 1, `covers(x, y)`,
   * `places` as x, y and height, `triangles`, and `ends`, the places that have to be on the stage.
   */
  setShape(key, make) {
    if (key === this.shapeKey) return;
    this.shapeKey = key;
    this.shape = make();
    this.frame = null;
    this.mesh = null;
    this.pose();
  }

  /** The ground in 3D. On the map, the page draws its own one. */
  drawShape(colorTable, lines = 0) {
    if (this.flat || !this.shape) return;
    const { places, triangles, tops = Infinity } = this.shape;
    // The last color is for the sides of a block.
    const palette = colorTable.slice();
    palette.set(rgb(mix(colors.stage, colors.ink, 0.28)), 3 * 255);
    this.surface ??= new Surface(this.lens());
    if (this.shape.skin) {
      this.surface.setSkin(this.shape.skin(this.rise));
      this.surface.setValues(this.shape.values);
    } else if (this.mesh !== this.rise) {
      this.mesh = this.rise;
      const count = places.length / 3;
      const positions = new Float32Array(places.length);
      for (let i = 0; i < count; i++) positions.set([places[3 * i], places[3 * i + 2] * this.rise, -places[3 * i + 1]], 3 * i);
      this.surface.setSkin(skin({ positions, indices: triangles }));
      this.surface.setValues(Float32Array.from({ length: count }, (_, i) => (i < tops ? 0.985 * clamp(places[3 * i + 2], 0, 1) : 1)));
    }
    const seen = Math.min(1, 4 * this.part);
    const from = this.queue.length;
    this.surface.draw({ palette, lines });
    for (const item of this.queue.slice(from)) {
      const { draw } = item;
      item.depth = -1e4;
      item.draw = (c) => {
        c.globalAlpha = seen;
        draw(c);
        c.globalAlpha = 1;
      };
    }
  }

  /** What `Surface` needs to know about a view, with y up. */
  lens() {
    const view = this;
    return {
      canvas: view.canvas,
      push: (depth, draw) => view.push(depth, draw),
      get width() { return view.width; },
      get height() { return view.height; },
      get far() { return view.far; },
      get yaw() { return view.yaw; },
      get pitch() { return view.pitch; },
      get scale() { return view.scale * view.zoom; },
      get target() { return [view.center[0], view.center[2], -view.center[1]]; },
      // Only without WebGL.
      mesh(points, triangles, _, { colorOf }) {
        const seen = points.map(([x, y, z]) => view.project([x, -z, y - view.level(x, -z)]));
        const order = Array.from({ length: triangles.length / 3 }, (__, i) => [seen[triangles[3 * i]][2], i]).sort((a, b) => a[0] - b[0]);
        view.push(-1e4, (c) => {
          for (const [, i] of order) {
            c.beginPath();
            for (let k = 0; k < 3; k++) c.lineTo(...seen[triangles[3 * i + k]].slice(0, 2));
            c.closePath();
            c.fillStyle = c.strokeStyle = colorOf(i);
            c.fill();
            c.stroke();
          }
        });
      },
    };
  }

  /** More places on each piece of a line, so that it follows the ground. */
  drape(points) {
    const size = Math.min(...this.fit) / 28;
    const out = [points[0]];
    for (let i = 1; i < points.length; i++) {
      const [a, b] = [out.at(-1), points[i]];
      const far = Math.hypot(b[0] - a[0], b[1] - a[1]);
      if (far < size / 5 && i + 1 < points.length && a[2] === b[2]) continue;
      const n = clamp(Math.ceil(far / size), 1, 200);
      for (let k = 1; k <= n; k++) out.push([0, 1, 2].map((c) => between(a[c] ?? 0, b[c] ?? 0, k / n)));
    }
    return out;
  }

  /** A line on the ground. With `cut`, it ends where the ground ends. */
  trail(points, color, width, { lift = 0, dash = [], cut = false } = {}) {
    if (points.length < 2) return;
    const seen = this.drape(points).map((p) => {
      const inside = !cut || !this.shape || this.shape.covers(p[0], p[1]);
      return { at: inside && this.project(p), hidden: inside && this.hides(p) };
    });
    for (const hidden of [true, false]) {
      this.push(lift - (hidden ? 0.5 : 0), (c) => {
        c.beginPath();
        let open = false;
        seen.forEach(({ at, hidden: behind }, i) => {
          const next = seen[i + 1];
          if (at && next?.at && behind === hidden) {
            if (!open) c.moveTo(at[0], at[1]);
            c.lineTo(next.at[0], next.at[1]);
            open = true;
          } else open = false;
        });
        c.setLineDash(dash);
        c.globalAlpha = hidden ? BEHIND : 1;
        c.strokeStyle = color;
        c.lineWidth = width;
        c.lineJoin = c.lineCap = "round";
        c.stroke();
        c.globalAlpha = 1;
        c.setLineDash([]);
      });
    }
  }

  line(a, b, color, width = 1.5, options = {}) {
    if (this.flat) super.line(a, b, color, width, options);
    else this.trail([a, b], color, width, options);
  }

  arrow(from, vector, color, width = 2, lift = 0) {
    if (this.flat) return super.arrow(from, vector, color, width, lift);
    const to = from.map((v, i) => v + vector[i]);
    const [p, q] = [this.project(from), this.project(to)];
    const long = Math.hypot(q[0] - p[0], q[1] - p[1]);
    if (long < 1) return;
    // The head follows the last bit of the way.
    const size = Math.min(3.2 * width + 2, 0.6 * long);
    const part = Math.min(1, size / long);
    const neck = from.map((v, i) => v + (1 - 0.8 * part) * vector[i]);
    this.trail([from, neck], color, width, { lift });
    const r = this.project(neck);
    const [dx, dy] = [q[0] - r[0], q[1] - r[1]];
    const length = Math.max(1e-6, Math.hypot(dx, dy));
    const [ux, uy] = [dx / length, dy / length];
    this.dim(to, () => this.push(q[2] + lift, (c) => {
      c.beginPath();
      c.moveTo(q[0], q[1]);
      c.lineTo(q[0] - ux * size - uy * size * 0.5, q[1] - uy * size + ux * size * 0.5);
      c.lineTo(q[0] - ux * size + uy * size * 0.5, q[1] - uy * size - ux * size * 0.5);
      c.fillStyle = color;
      c.fill();
    }));
  }

  dot(p, radius, color, options) {
    this.dim(p, () => super.dot(p, radius, color, options));
  }

  /** Draws something faintly if it is behind a hill. */
  dim(p, draw) {
    const from = this.queue.length;
    draw();
    if (!this.hides(p)) return;
    for (const item of this.queue.slice(from)) {
      const inner = item.draw;
      item.draw = (c) => {
        c.globalAlpha = BEHIND + 0.15;
        inner(c);
        c.globalAlpha = 1;
      };
    }
  }

  polygon(points, options) {
    if (this.flat) return super.polygon(points, options);
    super.polygon(this.drape([...points, points[0]]).slice(1), options);
  }

  /** A circle on the ground. In 3D, it ends where the ground ends. */
  circle([x, y], radius, { fill, stroke, width = 2, lift = 0 } = {}) {
    const points = Array.from({ length: 73 }, (_, i) => [x + radius * Math.cos((Math.PI * i) / 36), y + radius * Math.sin((Math.PI * i) / 36), 0]);
    if (fill) this.polygon(points.slice(1).map((p) => this.inward(p, [x, y])), { fill, lift });
    if (!stroke) return;
    if (this.flat) super.polygon(points.slice(1), { stroke, width, lift });
    else this.trail(points, stroke, width, { lift, cut: true });
  }

  /** The last place on the ground on the way from a middle. */
  inward(p, [x, y]) {
    if (this.flat || !this.shape || this.shape.covers(p[0], p[1])) return p;
    let [low, high] = [0, 1];
    for (let i = 0; i < 10; i++) {
      const t = (low + high) / 2;
      if (this.shape.covers(x + t * (p[0] - x), y + t * (p[1] - y))) low = t;
      else high = t;
    }
    return [x + low * (p[0] - x), y + low * (p[1] - y), 0];
  }

  /** A wall that stands on the ground along a line, up to a height from 0 to 1. Only in 3D. */
  fence(points, color, { height = 1, alpha = 0.16, lift = 0 } = {}) {
    if (this.flat) return;
    const inside = this.drape(points).filter(([x, y]) => this.shape?.covers(x, y));
    if (inside.length < 2) return;
    const top = inside.map(([x, y]) => this.above(x, y, Math.max(height, this.shape.height(x, y))));
    const seen = [...inside, ...top.reverse()].map((p) => this.project(p));
    this.push(lift, (c) => {
      c.beginPath();
      seen.forEach((p) => c.lineTo(p[0], p[1]));
      c.closePath();
      c.fillStyle = c.strokeStyle = color;
      c.globalAlpha = alpha;
      c.fill();
      c.globalAlpha = Math.min(1, 3 * alpha);
      c.lineWidth = 1.2;
      c.stroke();
      c.globalAlpha = 1;
    });
  }

  /**
   * A thin sheet in the air, for a second function that is close to the ground: `rows` rows with
   * places from `above`, and with lines on it. Only in 3D.
   */
  sheet(places, rows, color, { alpha = 0.3, lift = 0 } = {}) {
    if (this.flat) return;
    const columns = places.length / rows;
    const seen = places.map((p) => this.project(p));
    const tiles = [];
    for (let j = 0; j + 1 < rows; j++) {
      for (let i = 0; i + 1 < columns; i++) {
        const at = [j * columns + i, j * columns + i + 1, (j + 1) * columns + i + 1, (j + 1) * columns + i].map((k) => seen[k]);
        tiles.push([at.reduce((sum, p) => sum + p[2], 0), at]);
      }
    }
    tiles.sort((a, b) => a[0] - b[0]);
    this.push(lift, (c) => {
      c.fillStyle = c.strokeStyle = color;
      c.lineWidth = 0.8;
      for (const [, at] of tiles) {
        c.beginPath();
        at.forEach((p) => c.lineTo(p[0], p[1]));
        c.closePath();
        c.globalAlpha = alpha;
        c.fill();
        c.globalAlpha = Math.min(1, 1.6 * alpha);
        c.stroke();
      }
      c.globalAlpha = 1;
    });
  }
}

/**
 * The shape of a landscape over an area (left, lower, right and upper end), from heights at the corners
 * of a grid, row by row from the top. It is a block with sides, whose floor is a bit below 0.
 */
export function blockShape([left, bottom, right, top], columns, rows, heights, floor = -0.08) {
  const at = (i, j) => [between(left, right, i / (columns - 1)), between(top, bottom, j / (rows - 1)), heights[j * columns + i]];
  const places = [];
  for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) places.push(...at(i, j));
  const triangles = [];
  for (let j = 0; j + 1 < rows; j++) {
    for (let i = 0; i + 1 < columns; i++) {
      const k = j * columns + i;
      triangles.push(k, k + columns, k + 1, k + 1, k + columns, k + columns + 1);
    }
  }
  const [across, down] = [Array.from({ length: columns }, (_, i) => i), Array.from({ length: rows }, (_, j) => j)];
  // Around the block, so that all sides look outwards.
  const sides = [across.map((i) => [i, rows - 1]), down.map((j) => [columns - 1, rows - 1 - j]), across.map((i) => [columns - 1 - i, 0]), down.map((j) => [0, j])];
  for (const side of sides) {
    let k = places.length / 3;
    side.forEach(([i, j], n) => {
      const [x, y, z] = at(i, j);
      places.push(x, y, z, x, y, floor);
      if (n + 1 < side.length) triangles.push(k, k + 1, k + 2, k + 2, k + 1, k + 3);
      k += 2;
    });
  }
  const covers = (x, y) => x >= left && x <= right && y >= bottom && y <= top;
  const height = (x, y) => {
    const u = clamp(((x - left) / (right - left)) * (columns - 1), 0, columns - 1.001);
    const v = clamp(((top - y) / (top - bottom)) * (rows - 1), 0, rows - 1.001);
    const [i, j] = [Math.floor(u), Math.floor(v)];
    const [a, b] = [u - i, v - j];
    const k = j * columns + i;
    return (1 - b) * ((1 - a) * heights[k] + a * heights[k + 1]) + b * ((1 - a) * heights[k + columns] + a * heights[k + columns + 1]);
  };
  const ends = [[left, bottom], [right, bottom], [right, top], [left, top]].flatMap(([x, y]) => [[x, y, floor], [x, y, height(x, y)]]);
  return { places: new Float32Array(places), triangles: new Uint32Array(triangles), tops: columns * rows, covers, height, ends };
}

/**
 * A block like `blockShape`, but for ground that moves: `set` changes the heights at the corners of the
 * grid without building anything again. A height above 1 is a wall that stands up to `wall`, in the
 * color of the sides.
 */
export class MovingBlock {
  constructor([left, bottom, right, top], columns, rows, { floor = -0.08, wall = 0.8 } = {}) {
    Object.assign(this, { left, bottom, right, top, columns, rows, floor, wall });
    const [n, m] = [columns, rows];
    const across = Array.from({ length: n }, (_, i) => i);
    const down = Array.from({ length: m }, (_, j) => j * n);
    this.sides = [
      [across.map((i) => (m - 1) * n + i), [0, 0, 1]], [down.map((k) => k + n - 1).reverse(), [1, 0, 0]],
      [across.slice().reverse(), [0, 0, -1]], [down, [-1, 0, 0]],
    ];
    this.count = n * m + 4 * (n + m);
    this.heights = new Float32Array(n * m).fill(0.5);
    this.values = new Float32Array(this.count).fill(1);
    const triangles = [];
    for (let k = 0; k < n * (m - 1); k++) if (k % n < n - 1) triangles.push(k, k + n, k + 1, k + 1, k + n, k + n + 1);
    let k = n * m;
    for (const [side] of this.sides) {
      for (let i = 0; i + 1 < side.length; i++) triangles.push(k + 2 * i, k + 2 * i + 1, k + 2 * i + 2, k + 2 * i + 2, k + 2 * i + 1, k + 2 * i + 3);
      k += 2 * side.length;
    }
    this.mesh = { positions: new Float32Array(3 * this.count), normals: new Float32Array(3 * this.count), triangles: new Uint32Array(triangles), count: this.count };
    // Room for the highest hills, so that the picture does not jump when the ground moves.
    this.ends = [[left, bottom], [right, bottom], [right, top], [left, top]].flatMap(([x, y]) => [[x, y, floor], [x, y, 0.8]]);
  }

  set(heights) {
    if (heights.length !== this.heights.length) throw new Error(`${this.heights.length} heights, not ${heights.length}`);
    for (let k = 0; k < heights.length; k++) {
      const solid = heights[k] > 1;
      this.heights[k] = solid ? this.wall : heights[k];
      // Far above 1, so that the colors between the ground and a wall change in a hundredth of a cell.
      this.values[k] = solid ? 50 : 0.985 * heights[k];
    }
  }

  covers(x, y) {
    return x >= this.left && x <= this.right && y >= this.bottom && y <= this.top;
  }

  height(x, y) {
    const { heights, columns } = this;
    const u = clamp(((x - this.left) / (this.right - this.left)) * (columns - 1), 0, columns - 1.001);
    const v = clamp(((this.top - y) / (this.top - this.bottom)) * (this.rows - 1), 0, this.rows - 1.001);
    const [i, j] = [Math.floor(u), Math.floor(v)];
    const k = j * columns + i;
    return between(between(heights[k], heights[k + 1], u - i), between(heights[k + columns], heights[k + columns + 1], u - i), v - j);
  }

  /** What `Surface` draws, with y up, for hills that are `rise` high. */
  skin(rise) {
    const { columns: n, rows: m, heights, mesh: { positions, normals } } = this;
    const [dx, dz] = [(this.right - this.left) / (n - 1), (this.top - this.bottom) / (m - 1)];
    for (let j = 0, k = 0; j < m; j++) {
      for (let i = 0; i < n; i++, k++) {
        const [l, r, u, d] = [i ? k - 1 : k, i + 1 < n ? k + 1 : k, j ? k - n : k, j + 1 < m ? k + n : k];
        const slopeX = (rise * (heights[r] - heights[l])) / (dx * (r - l));
        const slopeZ = (rise * (heights[d] - heights[u])) / (dz * ((d - u) / n));
        const size = 1 / Math.sqrt(slopeX * slopeX + slopeZ * slopeZ + 1);
        positions[3 * k] = this.left + i * dx;
        positions[3 * k + 1] = rise * heights[k];
        positions[3 * k + 2] = j * dz - this.top;
        normals[3 * k] = -slopeX * size;
        normals[3 * k + 1] = size;
        normals[3 * k + 2] = -slopeZ * size;
      }
    }
    let at = 3 * n * m;
    for (const [side, normal] of this.sides) {
      for (const k of side) {
        for (const up of [heights[k], this.floor]) {
          positions[at] = positions[3 * k];
          positions[at + 1] = rise * up;
          positions[at + 2] = positions[3 * k + 2];
          normals.set(normal, at);
          at += 3;
        }
      }
    }
    return this.mesh;
  }
}

/**
 * The shape of a bowl around its lowest place, up to a rim where `height(x, y)` is 1. It ends at the
 * area, too. `height` has to grow in all directions.
 */
export function bowlShape([left, bottom, right, top], [x0, y0], height, { rings = 26, angles = 144 } = {}) {
  const corners = [[left, bottom], [right, bottom], [right, top], [left, top]].map(([x, y]) => Math.atan2(y - y0, x - x0));
  const turns = [...Array.from({ length: angles }, (_, i) => -Math.PI + (2 * Math.PI * i) / angles), ...corners].sort((a, b) => a - b);
  const places = [x0, y0, height(x0, y0)];
  const ends = [];
  for (const turn of turns) {
    const [c, s] = [Math.cos(turn), Math.sin(turn)];
    const wall = Math.min(c > 0 ? (right - x0) / c : c < 0 ? (left - x0) / c : Infinity, s > 0 ? (top - y0) / s : s < 0 ? (bottom - y0) / s : Infinity);
    let [low, far] = [0, wall];
    if (height(x0 + wall * c, y0 + wall * s) > 1) {
      for (let i = 0; i < 24; i++) {
        const middle = 0.5 * (low + far);
        if (height(x0 + middle * c, y0 + middle * s) < 1) low = middle;
        else far = middle;
      }
    }
    for (let i = 1; i <= rings; i++) {
      const [x, y] = [x0 + (far * i * c) / rings, y0 + (far * i * s) / rings];
      places.push(x, y, Math.min(1, height(x, y)));
    }
    ends.push(places.slice(-3));
  }
  const covers = (x, y) => x >= left && x <= right && y >= bottom && y <= top && height(x, y) <= 1.0001;
  return { places: new Float32Array(places), triangles: fan(turns.length, rings), covers, height, ends: [[x0, y0, 0], ...ends] };
}

/** Triangles between ways from a middle, with `rings` places on each way. The middle is place 0. */
function fan(ways, rings) {
  const triangles = [];
  const at = (way, ring) => 1 + (way % ways) * rings + ring - 1;
  for (let n = 0; n < ways; n++) {
    triangles.push(0, at(n, 1), at(n + 1, 1));
    for (let i = 1; i < rings; i++) triangles.push(at(n, i), at(n, i + 1), at(n + 1, i + 1), at(n, i), at(n + 1, i + 1), at(n + 1, i));
  }
  return new Uint32Array(triangles);
}

/**
 * The shape of a region around (0, 0), from evenly turned ways to its edge with `rings` places each, as
 * x, y and height. The places have to get closer together near the edge like 1 − (1 − t)².
 */
export function raysShape(numbers, rings) {
  const ways = numbers.length / 3 / rings;
  const at = (way, ring) => 3 * ((way % ways) * rings + ring - 1);
  let middle = 0;
  for (let n = 0; n < ways; n++) middle += numbers[at(n, 1) + 2] / ways;
  const up = (way, ring) => (ring === 0 ? middle : numbers[at(way, ring) + 2]);
  const edges = Float64Array.from({ length: ways }, (_, n) => Math.hypot(numbers[at(n, rings)], numbers[at(n, rings) + 1]));
  const find = (x, y) => {
    const turn = ((Math.atan2(y, x) / (2 * Math.PI) + 1) % 1) * ways;
    const n = Math.floor(turn) % ways;
    return { n, b: turn - Math.floor(turn), part: Math.hypot(x, y) / between(edges[n], edges[(n + 1) % ways], turn - Math.floor(turn)) };
  };
  const height = (x, y) => {
    const { n, b, part } = find(x, y);
    const t = rings * (1 - Math.sqrt(1 - Math.min(1, part)));
    const i = Math.min(rings - 1, Math.floor(t));
    return between(between(up(n, i), up(n, i + 1), t - i), between(up(n + 1, i), up(n + 1, i + 1), t - i), b);
  };
  // Both heights, so that the picture does not jump when the ground changes.
  const ends = Array.from({ length: 2 * ways }, (_, n) => [numbers[at(n, rings)], numbers[at(n, rings) + 1], n < ways ? 1 : 0.1]);
  return { places: Float32Array.from([0, 0, middle, ...numbers]), triangles: fan(ways, rings), covers: (x, y) => find(x, y).part <= 1.002, height, ends: [[0, 0, 0], ...ends] };
}

/** The same colors in bands of equal height, as on the map. */
export function banded(palette, bands) {
  const out = new Uint8Array(palette.length);
  for (let i = 0; i < 256; i++) {
    const band = Math.min(bands - 1, Math.floor((i / 255) * bands)) / (bands - 1);
    out.set(palette.subarray(3 * Math.round(255 * band), 3 * Math.round(255 * band) + 3), 3 * i);
  }
  return out;
}
