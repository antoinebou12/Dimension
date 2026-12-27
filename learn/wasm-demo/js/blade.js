// Drag a line across the picture to cut along it. Both cutting demos use this.

import { colors, fade } from "./view.js";
import { cross, dot, normalize } from "./math.js";

/** Shortest line in pixels that counts as a cut and not as a click. */
const SHORTEST = 12;

export class Blade {
  /**
   * @param view the view that the line is drawn on
   * @param onCut gets the plane `{ n, d }` of all points p with n · p = d, `under(place, reach)`,
   *   which tells whether a ball around a place is under the line, and `rays` from the eye through
   *   both ends of the line
   */
  constructor(view, onCut) {
    // `active` is false while the pointer has another job.
    Object.assign(this, { view, onCut, active: true, stroke: null, show: [], wait: 0 });
    const { canvas } = view;
    const at = (e) => {
      const box = canvas.getBoundingClientRect();
      return [e.clientX - box.left, e.clientY - box.top];
    };
    canvas.addEventListener("pointerdown", (e) => {
      this.show = [];
      if (!this.active) return;
      this.stroke = { from: at(e), to: at(e) };
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (this.stroke && !this.stroke.goal) this.stroke.to = at(e);
    });
    canvas.addEventListener("pointerup", () => {
      if (!this.stroke || this.stroke.goal) return;
      const { from, to } = this.stroke;
      this.stroke = null;
      if (Math.hypot(to[0] - from[0], to[1] - from[1]) > SHORTEST) this.cut(from, to);
    });
    canvas.addEventListener("pointercancel", () => (this.stroke = null));
  }

  /** Lets a line grow across the picture and then cuts along it. Points are in pixels. */
  swing(from, goal) {
    this.stroke = { from, goal, to: from, time: 0 };
  }

  /** Swings through a ball around `place`, in a random direction. */
  swingThrough(place, reach) {
    const [x, y, , k] = this.view.project(place);
    const [turn, far] = [Math.PI * Math.random(), 1.15 * reach * k];
    const [dx, dy] = [far * Math.cos(turn), far * Math.sin(turn)];
    this.swing([x - dx, y - dy], [x + dx, y + dy]);
  }

  /** Cuts by itself, one after the other. Lines go from point to point, as shares of the picture. */
  demonstrate(lines, wait) {
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    this.show = still ? [] : [...lines];
    this.wait = wait;
    this.stroke = null;
  }

  /** Rays from the eye through both ends of a line on the screen. */
  rays(from, to) {
    const { view } = this;
    const box = view.canvas.getBoundingClientRect();
    return [from, to].map(([x, y]) => view.ray({ clientX: x + box.left, clientY: y + box.top }));
  }

  /** The plane through a line on the screen and the eye. */
  cut(from, to) {
    const { view } = this;
    const [a, b] = this.rays(from, to);
    const n = normalize(cross(a.direction, b.direction));
    const d = dot(n, a.origin);
    const line = [to[0] - from[0], to[1] - from[1]];
    const size = Math.hypot(...line);
    this.onCut({
      n, d, rays: [a, b],
      under(place, reach) {
        if (Math.abs(dot(n, place) - d) > reach) return false;
        const [x, y, , k] = view.project(place);
        const along = ((x - from[0]) * line[0] + (y - from[1]) * line[1]) / size;
        return along > -reach * k && along < size + reach * k;
      },
    });
  }

  /** Call once per frame before drawing. */
  tick(dt) {
    const { stroke, view } = this;
    if (stroke?.goal) {
      stroke.time += dt;
      const t = Math.min(1, stroke.time / 0.4);
      stroke.to = [0, 1].map((k) => stroke.from[k] + t * (stroke.goal[k] - stroke.from[k]));
      if (t === 1) {
        this.stroke = null;
        this.cut(stroke.from, stroke.goal);
      }
    } else if (this.show.length && (this.wait -= dt) < 0) {
      const [from, to] = this.show.shift().map(([x, y]) => [x * view.width, y * view.height]);
      this.swing(from, to);
      this.wait = 1;
    }
  }

  /** Draws the line. Call after `view.flush`. */
  draw() {
    if (!this.stroke) return;
    const c = this.view.context;
    c.beginPath();
    c.moveTo(...this.stroke.from);
    c.lineTo(...this.stroke.to);
    c.lineCap = "round";
    for (const [color, width] of [[fade(colors.stage, 0.8), 7], [colors.ink, 2.5]]) {
      c.strokeStyle = color;
      c.lineWidth = width;
      c.stroke();
    }
  }
}
