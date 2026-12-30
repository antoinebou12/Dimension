// Curvature as a shape: in each direction, how far you can go until a bowl is a fixed amount higher.
// A round bowl gives a circle, a narrow one a thin ellipse, and a pass a shape that is open.

import { colors, fade } from "./view.js";
import { strokePath } from "./fields.js";

const ANGLES = 240;
/** Seconds of the way from one shape to the next. */
const TIME = 0.45;

/** Distance in a direction for the curvature a, b, c of ½ (a x² + 2 b x y + c y²). */
const reach = ([a, b, c], angle) => {
  const [x, y] = [Math.cos(angle), Math.sin(angle)];
  const bend = a * x * x + 2 * b * x * y + c * y * y;
  return bend > 0 ? 1 / Math.sqrt(bend) : Infinity;
};

const longest = (curvature) => {
  let most = 0;
  for (let i = 0; i < ANGLES; i++) most = Math.max(most, reach(curvature, (Math.PI * i) / ANGLES));
  return most;
};

export class Ellipses {
  constructor(view) {
    this.view = view;
    this.shapes = new Map();
    this.along = null;
  }

  /**
   * Shapes as `{ name: { curvature, color, dash } }`, with three numbers for each curvature. A shape
   * whose curvature has no numbers disappears. `along` is a direction to mark. `at once` skips the
   * way from the old shapes.
   */
  show(shapes, { along = null, once = false } = {}) {
    this.along = along;
    for (const [name, { curvature, ...look }] of Object.entries(shapes)) {
      const old = this.shapes.get(name);
      const known = curvature.every(Number.isFinite);
      if (!known) this.shapes.delete(name);
      else this.shapes.set(name, { ...look, from: old && !once ? old.now : curvature, now: old && !once ? old.now : curvature, to: curvature });
    }
    this.time = once ? TIME : 0;
    this.view.dirty = true;
  }

  /** Moves the shapes. */
  tick(dt) {
    if (this.time >= TIME) return;
    this.time = Math.min(TIME, this.time + dt);
    const t = this.time / TIME;
    const ease = t * t * (3 - 2 * t);
    for (const shape of this.shapes.values()) shape.now = shape.to.map((v, i) => shape.from[i] + ease * (v - shape.from[i]));
    this.view.dirty = true;
  }

  draw() {
    const { view } = this;
    view.clear();
    const half = Math.min(...view.fit);
    const sizes = [...this.shapes.values()].map(({ now }) => longest(now)).filter(Number.isFinite);
    const size = sizes.length ? Math.max(...sizes) : 1;
    // The largest shape fills the picture, and an open one leaves it.
    const scale = (0.86 * half) / size;
    view.line([-9, 0, 0], [9, 0, 0], colors.line, 1, { lift: -9 });
    view.line([0, -9, 0], [0, 9, 0], colors.line, 1, { lift: -9 });
    if (this.along) {
      const length = Math.hypot(...this.along) || 1;
      const [x, y] = this.along.map((v) => (v / length) * 3 * half);
      view.line([-x, -y, 0], [x, y, 0], colors.muted, 1.5, { dash: [3, 6], lift: -5 });
    }
    let lift = 0;
    for (const { now, color, dash } of this.shapes.values()) {
      const points = Array.from({ length: 2 * ANGLES + 1 }, (_, i) => {
        const angle = (Math.PI * i) / ANGLES;
        const far = Math.min(20, scale * reach(now, angle));
        return [far * Math.cos(angle), far * Math.sin(angle)];
      });
      view.polygon(points.map((p) => [...p, 0]), { fill: fade(colors[color], 0.12), lift: lift++ });
      strokePath(view, points, colors[color], 2.8, { lift: lift++, dash });
    }
    view.flush();
  }
}
