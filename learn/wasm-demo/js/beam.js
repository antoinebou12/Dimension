// Soft beams that keep moving and that you can pull. Used by the soft-body and the NeDO page.

import { add, vectors } from "./math.js";

const TIP = 6 + 7 * (1 + 3 * 1); // middle of the free end: 7 × 3 × 3 vertices

/** Several beams with different solvers that get the same treatment. */
export class Beams {
  constructor(SoftLab, solvers, { substeps, iterations }) {
    Object.assign(this, { SoftLab, solvers, substeps, iterations });
    this.held = null;
    this.idle = 0;
    this.owed = 0;
  }

  /** Starts again, bent upward, with stiffness `young` in Pa. */
  restart(young) {
    this.labs?.forEach((lab) => lab.free());
    this.labs = this.solvers.map((id) => new this.SoftLab(id, young, 1 / 60, "bend"));
    this.surface = this.labs[0].surface();
    this.rest = vectors(this.labs[0].positions());
    this.points = this.labs.map((lab) => vectors(lab.positions()));
    this.release();
  }

  hold(vertex, target) {
    this.held = { vertex, target };
    this.shaking = null;
  }

  release() {
    this.held = null;
    this.idle = 0;
    this.shaking = null;
    this.labs.forEach((lab) => lab.release());
  }

  /** Pulls the free end up or down and lets it go. */
  shake() {
    const from = this.points[0][TIP];
    this.direction = -(this.direction ?? 1);
    this.shaking = { left: 0.45, target: add(from, [-0.12, 0.42 * this.direction, 0.18 * this.direction]) };
  }

  /** Advances all beams by `dt` seconds. `time(run, i)` may measure each one. Returns the number of steps. */
  advance(dt, time = (run) => run()) {
    this.owed = Math.min(this.owed + dt, 2 / 60);
    let steps = 0;
    while (this.owed >= 1 / 60 - 1e-6) {
      this.owed -= 1 / 60;
      steps++;
      if (!this.held && !this.shaking && (this.idle += 1 / 60) > 3.5) this.shake();
      const pull = this.held ?? (this.shaking && { vertex: TIP, target: this.shaking.target });
      if (pull) this.labs.forEach((lab) => lab.hold(pull.vertex, pull.target));
      this.labs.forEach((lab, i) => time(() => lab.advance(1, this.substeps, this.iterations), i));
      if (this.shaking && (this.shaking.left -= 1 / 60) <= 0) this.release();
    }
    if (steps) this.points = this.labs.map((lab) => vectors(lab.positions()));
    return steps;
  }

  /** Lets the pointer pull beam `i` in `view`. Elsewhere, dragging still turns the picture. */
  grabbable(view, i) {
    const { canvas } = view;
    canvas.classList.add("grab");
    let vertex = null;
    canvas.addEventListener("pointerdown", (e) => {
      const box = canvas.getBoundingClientRect();
      let best = 34;
      this.points[i].forEach((p, k) => {
        const [x, y] = view.project(p);
        const far = Math.hypot(x - e.clientX + box.left, y - e.clientY + box.top);
        // The first column of vertices is fixed to the wall.
        if (far < best && k % 7 !== 0) [best, vertex] = [far, k];
      });
      if (vertex === null) return;
      view.busy = true;
      canvas.setPointerCapture(e.pointerId);
      this.hold(vertex, this.points[i][vertex]);
    }, { capture: true });
    canvas.addEventListener("pointermove", (e) => {
      if (vertex !== null) this.hold(vertex, view.unproject(e, this.points[i][vertex]));
    });
    const stop = () => {
      if (vertex === null) return;
      vertex = null;
      view.busy = false;
      this.release();
    };
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
  }
}

/** Draws a beam with the wall that holds it. */
export function drawBeam(view, points, surface, color, options) {
  const wall = [0, 14, 56, 42].map((i) => points[i]); // corners of the fixed end
  const middle = [0, 1, 2].map((k) => wall.reduce((sum, p) => sum + p[k], 0) / 4);
  const plate = wall.map((p) => p.map((c, k) => (k === 0 ? c - 0.004 : middle[k] + 1.45 * (c - middle[k]))));
  view.polygon(plate, { fill: view.shade(options.wall, [1, 0, 0]), stroke: options.edge, lift: -5 });
  view.mesh(points, surface, color, options);
}
