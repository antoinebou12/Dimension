// Points in the plane that the reader can drag, and triangles between them.

import { sheet } from "./flat.js";
import { draggableByTouch } from "./mover.js";
import { clamp } from "./math.js";
import { colors } from "./view.js";

/** How close to the border of the picture a point can go. */
const INSIDE = 0.96;

/**
 * A picture with points. They are kept as x and y from −1 to 1, and spread over the whole picture,
 * also on a narrow phone. `onMove(point)` runs when the reader drags one.
 */
export class Board {
  constructor(root, label, className, onMove) {
    this.view = sheet(root, label, className);
    this.places = [];
    this.aspect = 0;
    draggableByTouch(this.view, () => this.places.map((_, i) => ({
      at: this.at(i),
      reach: 22,
      move: (to) => {
        this.place(i, this.inside(to));
        onMove(i);
      },
    })));
  }

  /** x and y from −1 to 1 for a place in the picture. */
  inside([x, y]) {
    return [clamp(x / this.aspect, -INSIDE, INSIDE), clamp(y, -INSIDE, INSIDE)];
  }

  place(i, [x, y]) {
    this.places[i] = [x, y];
  }

  /** Takes flat numbers from WebAssembly. */
  fill(flat) {
    this.places = Array.from({ length: flat.length / 2 }, (_, i) => [INSIDE * flat[2 * i], INSIDE * flat[2 * i + 1]]);
  }

  /** Follows the shape of the canvas. Returns whether it has changed, so that all places are new. */
  fit() {
    const { view } = this;
    const aspect = view.width / view.height;
    if (aspect === this.aspect) return false;
    this.aspect = aspect;
    view.fit = [aspect, 1];
    view.resize();
    return true;
  }

  /** The place of a point in the picture. */
  at(i) {
    const [x, y] = this.places[i];
    return [x * this.aspect, y, 0];
  }

  /** All places in the picture as flat numbers for WebAssembly. */
  flat() {
    const out = new Float64Array(2 * this.places.length);
    this.places.forEach(([x, y], i) => {
      out[2 * i] = x * this.aspect;
      out[2 * i + 1] = y;
    });
    return out;
  }

  /** Draws groups of `size` points as one shape: triangles for 3, lines for 2. */
  shapes(flat, corners, size, { fill, stroke, width = 1.5, dash = [], lift = 0 }) {
    const { width: w, height: hh, scale } = this.view;
    this.view.push(lift, (c) => {
      c.beginPath();
      corners.forEach((i, k) => {
        const [x, y] = [w / 2 + scale * flat[2 * i], hh / 2 - scale * flat[2 * i + 1]];
        k % size ? c.lineTo(x, y) : c.moveTo(x, y);
        if (size > 2 && k % size === size - 1) c.closePath();
      });
      if (fill) {
        c.fillStyle = fill;
        c.fill();
      }
      if (stroke) {
        c.strokeStyle = stroke;
        c.lineWidth = width;
        c.lineJoin = c.lineCap = "round";
        c.setLineDash(dash);
        c.stroke();
        c.setLineDash([]);
      }
    });
  }

  /** Draws circles, each as x, y and radius. */
  circles(flat, { fill, stroke, width = 1.5, lift = 0 }) {
    const { width: w, height: hh, scale } = this.view;
    this.view.push(lift, (c) => {
      c.beginPath();
      for (let i = 0; i < flat.length; i += 3) {
        const [x, y, r] = [w / 2 + scale * flat[i], hh / 2 - scale * flat[i + 1], scale * flat[i + 2]];
        c.moveTo(x + r, y);
        c.arc(x, y, r, 0, 7);
      }
      if (fill) {
        c.fillStyle = fill;
        c.fill();
      }
      if (stroke) {
        c.strokeStyle = stroke;
        c.lineWidth = width;
        c.stroke();
      }
    });
  }

  /** Draws all points. */
  dots({ count = this.places.length, radius = 5, color = colors.ink, lift = 50 } = {}) {
    for (let i = 0; i < count; i++) this.view.dot(this.at(i), radius, color, { lift });
  }
}

/** The groups of three corners in a flat list. */
export const threes = (flat) => Array.from({ length: flat.length / 3 }, (_, i) => [...flat.slice(3 * i, 3 * i + 3)]);

/** One item or several: `plural(3, "triangle")` is "3 triangles". */
export const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
