// The three matrices of a product as a sheet of paper: A on the left of C and B above it. Folded up, A and
// B are two walls, C is the floor, and the space between them has one place for each multiplication.

import { View, colors } from "../../demos/js/view.js";
import { choice, h, stage } from "../../demos/js/ui.js";

const ABOVE = Math.PI / 2;
const SECONDS = 0.9;
/** Between two groups, between C and the walls, and between the floor and the lowest layer. */
const [GAP, HINGE, LIFT] = [0.35, 0.7, 0.9];
/** The walls stand a bit farther away than the flat sheet needs, so that the copies do not hide them. */
const AWAY = 0.7;
const FIRST = { yaw: 0.62, pitch: 0.5 };

const between = (a, b, t) => a + (b - a) * t;
const clamp = (v, low, high) => Math.max(low, Math.min(high, v));

export class Folded extends View {
  constructor(root, label) {
    const box = h("div", { class: "ground" });
    root.append(box);
    super(stage(box, label, "cube grab"), { yaw: FIRST.yaw, pitch: FIRST.pitch });
    Object.assign(this, { look: { ...FIRST }, part: 1, goal: 1, n: 4, group: 2 });
    choice(box, "How to look at it", [["2d", "2D"], ["3d", "3D"]], "3d", (id) => this.fold(id === "3d"));
  }

  /** The count of rows and columns, and the workers along each side of a group. */
  arrange(n, group) {
    const groups = Math.ceil(n / group);
    // The workers without a number stand outside of C.
    Object.assign(this, { n, group, side: n + GAP * (groups - 1), outer: groups * group + GAP * (groups - 1), dirty: true });
  }

  fold(up) {
    this.goal = up ? 1 : 0;
    this.canvas.classList.toggle("grab", up);
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) this.part = this.goal;
    this.dirty = true;
  }

  tick(dt) {
    if (this.part === this.goal) return;
    const by = dt / SECONDS;
    this.part = this.goal > this.part ? Math.min(1, this.part + by) : Math.max(0, this.part - by);
    this.dirty = true;
  }

  /** How far the walls are up, from 0 to 1. */
  get up() {
    return this.part * this.part * (3 - 2 * this.part);
  }

  turn(yaw, pitch) {
    if (!this.goal) return;
    this.look.yaw = clamp(this.look.yaw + yaw, 0.12, 1.45);
    this.look.pitch = clamp(this.look.pitch + pitch, 0.1, 1.3);
    this.dirty = true;
  }

  /** Start of a row, a column or a layer, with the gaps between the groups. */
  start(i) {
    return i + GAP * Math.floor(i / this.group);
  }

  /** Lower edge of a layer. The first one is at the top, so that A and B can be read as usual. */
  level(k) {
    return LIFT * this.up + this.side - 1 - this.start(k);
  }

  /** From C to the walls. */
  get hinge() {
    return HINGE + AWAY * this.up;
  }

  /** A place on the wall of A, `d` above the hinge, and one on the wall of B. */
  onA(d, z) {
    const angle = this.up * ABOVE;
    return [-this.hinge - d * Math.cos(angle), d * Math.sin(angle), z];
  }

  onB(d, x) {
    const angle = this.up * ABOVE;
    return [x, d * Math.sin(angle), -this.hinge - d * Math.cos(angle)];
  }

  /** Corners of the field of a number. */
  fieldA(i, k) {
    const [d, z] = [this.level(k), this.start(i)];
    return [this.onA(d, z), this.onA(d, z + 1), this.onA(d + 1, z + 1), this.onA(d + 1, z)];
  }

  fieldB(k, j) {
    const [d, x] = [this.level(k), this.start(j)];
    return [this.onB(d, x), this.onB(d, x + 1), this.onB(d + 1, x + 1), this.onB(d + 1, x)];
  }

  fieldC(i, j) {
    const [x, z] = [this.start(j), this.start(i)];
    return [[x, 0, z], [x + 1, 0, z], [x + 1, 0, z + 1], [x, 0, z + 1]];
  }

  /** Puts the camera between both pictures, and everything into the canvas. */
  pose() {
    const { up, side, outer } = this;
    this.yaw = up * this.look.yaw;
    this.pitch = between(ABOVE, this.look.pitch, up);
    const middle = between(-HINGE / 2, side / 2, up);
    this.target = [middle, (up * side) / 2, middle];
    this.far = 7 * side;
    // The size comes from the first look, so that turning does not change it.
    const now = [this.yaw, this.pitch];
    this.yaw = up * FIRST.yaw;
    this.pitch = between(ABOVE, FIRST.pitch, up);
    const top = this.level(0) + 1.1;
    const ends = [this.onA(top, 0), this.onA(top, side), this.onB(top, 0), this.onB(top, side), [outer, 0, outer], [0, 0, outer], [outer, 0, 0]]
      .map((p) => {
        const [x, y, z] = this.toView(p);
        const k = this.far / (this.far - z);
        return [x * k, -y * k];
      });
    const [low, high] = [Math.min, Math.max].map((pick) => [0, 1].map((k) => pick(...ends.map((p) => p[k]))));
    const room = [this.width - 44, this.height - 48];
    this.scale = Math.min(room[0] / (high[0] - low[0]), room[1] / (high[1] - low[1]));
    this.shift = [0, 1].map((k) => -((low[k] + high[k]) / 2) * this.scale);
    this.shift[1] += 8;
    [this.yaw, this.pitch] = now;
  }

  project(p) {
    const [x, y, z, k] = super.project(p);
    return [x + (this.shift?.[0] ?? 0), y + (this.shift?.[1] ?? 0), z, k];
  }

  /** A number at a place in space, as large as its field allows. It is left out if a field has less than `least` pixels. */
  number(p, text, { color = colors.ink, light = false, lift = 0.02, part = 0.42, least = 12, alpha = 1, dx = 0, dy = 0 } = {}) {
    const [x, y, z, k] = this.project(p);
    if (k < least || alpha <= 0) return;
    const size = clamp(part * k, 8, 17);
    this.push(z + lift, (c) => {
      c.globalAlpha = alpha;
      c.font = `${light ? 400 : 600} ${size}px system-ui, sans-serif`;
      c.textAlign = "center";
      c.fillStyle = color;
      c.fillText(text, x + dx * k, y + dy * k + 0.36 * size);
      c.globalAlpha = 1;
    });
  }
}

/** The middle of a field. */
export const middle = (corners) => [0, 1, 2].map((k) => (corners[0][k] + corners[2][k]) / 2);
