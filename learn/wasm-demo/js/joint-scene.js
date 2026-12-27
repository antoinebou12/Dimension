// Bodies and joints of a `JointLab` on a view, and a pointer that pulls them.

import { colors, mix } from "./view.js";
import { add, multiply, rotate, sub } from "./math.js";
import { boxShape, rodShape } from "./shapes.js";
import { sphere } from "./cloth-skin.js";
import { millimeters } from "./ui.js";

/** The gap at a joint. Rounding errors are not worth many digits. */
export const gap = (meters) => (meters < 1e-6 ? "under 0.001 mm" : millimeters(meters));

export class JointScene {
  /** `solids` draws the bodies. */
  constructor(JointLab, solids) {
    this.lab = new JointLab();
    this.solids = solids;
    this.bodies = [];
  }

  /** A body with one mesh, and the line in its middle that the pointer aims at. */
  body(number, mesh, line, size, mass, color) {
    this.bodies.push({ parts: [{ mesh, color }], line, size, mass });
    return number;
  }

  /** Adds a box. A mass of 0 makes it fixed. Returns its number. */
  box(middle, half, mass, color = mass ? "s1" : "shape") {
    // The line lies along the longest side, and the other sides are the size around it.
    const long = half.indexOf(Math.max(...half));
    const size = Math.max(...half.filter((_, k) => k !== long));
    const end = [0, 1, 2].map((k) => (k === long ? half[k] - Math.min(size, half[k]) : 0));
    return this.body(this.lab.addBox(middle, half, mass), boxShape(half), [end.map((x) => -x), end], size, mass, color);
  }

  ball(middle, radius, mass, color = "s2") {
    return this.body(this.lab.addBall(middle, radius, mass), sphere(radius), [[0, 0, 0], [0, 0, 0]], radius, mass, color);
  }

  /** Adds a rod with round ends between two places. A mass of 0 makes it fixed. */
  rod([a, b], radius, mass, color = mass ? "s1" : "shape") {
    const half = Math.hypot(...sub(b, a)) / 2;
    return this.body(this.lab.addRod([...a, ...b], radius, mass), rodShape(half, radius), [[-half, 0, 0], [half, 0, 0]], radius, mass, color);
  }

  /**
   * Changes how a body looks: `parts` have a `mesh` and a `color`, and may have an own place `at` and an
   * own `turn` on the body.
   */
  dress(body, parts) {
    this.bodies[body].parts.forEach(({ mesh }) => this.solids.free(mesh));
    this.bodies[body].parts = parts;
  }

  /** Place and orientation of all bodies. */
  places() {
    const t = this.lab.transforms();
    return this.bodies.map((_, i) => ({ at: [...t.subarray(7 * i, 7 * i + 3)], turn: [...t.subarray(7 * i + 3, 7 * i + 7)] }));
  }

  /** `colorOf(body)` may give another color, as a hex number. */
  draw(view, { colorOf } = {}) {
    const items = this.places().flatMap(({ at, turn }, i) =>
      this.bodies[i].parts.map((part) => ({
        mesh: part.mesh,
        place: part.at ? add(at, rotate(turn, part.at)) : at,
        turn: part.turn ? multiply(turn, part.turn) : turn,
        color: colorOf?.(i) ?? colors[part.color],
      })),
    );
    this.solids.draw(items, { shadows: true });
    const hand = this.lab.hand();
    if (hand.length) {
      const [from, to] = [[...hand.subarray(0, 3)], [...hand.subarray(3, 6)]];
      view.line(from, to, colors.ink, 2, { dash: [4, 4], lift: 50 });
      view.dot(from, 5, colors.ink, { lift: 51 });
      view.dot(to, 5, colors.ink, { lift: 51 });
    }
  }

  free() {
    this.bodies.forEach(({ parts }) => parts.forEach(({ mesh }) => this.solids.free(mesh)));
    this.lab.free();
  }
}

/**
 * Lets the pointer pull the bodies of the current scene. `scene()` returns it, and `stiffness` is the
 * force of the hand for each meter.
 */
export function pullable(view, scene, stiffness = 200) {
  const { canvas } = view;
  let middle = null;
  const pick = (e) => {
    const box = canvas.getBoundingClientRect();
    const pointer = [e.clientX - box.left, e.clientY - box.top];
    let best = null;
    scene().places().forEach(({ at, turn }, i) => {
      const { line, size, mass } = scene().bodies[i];
      if (!mass) return;
      const ends = line.map((end) => add(at, rotate(turn, end)));
      const [p, q] = ends.map((end) => view.project(end));
      const way = [q[0] - p[0], q[1] - p[1]];
      const from = [pointer[0] - p[0], pointer[1] - p[1]];
      const share = Math.min(1, Math.max(0, (from[0] * way[0] + from[1] * way[1]) / (way[0] ** 2 + way[1] ** 2 || 1)));
      // How far the pointer is outside of the round shape of the body.
      const gap = Math.hypot(from[0] - share * way[0], from[1] - share * way[1]) - size * p[3];
      const place = add(ends[0], sub(ends[1], ends[0]).map((x) => share * x));
      if (gap < 12 && (!best || gap < best.gap)) best = { i, place, gap };
    });
    return best;
  };
  canvas.addEventListener("pointerdown", (e) => {
    const found = pick(e);
    if (!found) return;
    middle = found.place;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    scene().lab.grab(found.i, view.unproject(e, middle), stiffness);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (middle) scene().lab.moveHand(view.unproject(e, middle));
    else canvas.style.cursor = pick(e) ? "grab" : "";
  });
  const stop = () => {
    if (middle) scene().lab.release();
    middle = null;
    view.busy = false;
  };
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
}

/** A pin of a joint: a short bar along its axis, or a dot. */
export function pin(view, place, axis, size = 0.09) {
  if (axis) {
    const half = axis.map((x) => x * size);
    view.line(sub(place, half), add(place, half), colors.s2, 5, { lift: 20 });
  } else {
    view.dot(place, 6, mix(colors.s2, colors.stage, 0.1), { lift: 20 });
  }
}
