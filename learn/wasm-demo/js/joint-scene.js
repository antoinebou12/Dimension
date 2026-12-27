// Bodies and joints of a `JointLab` on a view, and a pointer that pulls them.

import { colors, mix } from "./view.js";
import { add, sub } from "./math.js";

export class JointScene {
  constructor(JointLab) {
    this.lab = new JointLab();
    this.bodies = [];
  }

  /** Adds a box. A mass of 0 makes it fixed. Returns its number. */
  box(middle, half, mass, color = mass ? "s1" : "shape") {
    this.bodies.push({ half, color, mass });
    return this.lab.addBox(middle, half, mass);
  }

  ball(middle, radius, mass, color = "s2") {
    this.bodies.push({ radius, color, mass });
    return this.lab.addBall(middle, radius, mass);
  }

  /** Place and orientation of all bodies. */
  places() {
    const t = this.lab.transforms();
    return this.bodies.map((_, i) => ({ at: [...t.subarray(7 * i, 7 * i + 3)], turn: [...t.subarray(7 * i + 3, 7 * i + 7)] }));
  }

  draw(view, { hidden } = {}) {
    this.places().forEach(({ at, turn }, i) => {
      if (i === hidden) return;
      const { half, radius, color } = this.bodies[i];
      if (radius) view.ball(at, radius, colors[color], { q: turn });
      else view.box(at, half, turn, colors[color]);
    });
    const hand = this.lab.hand();
    if (hand.length) {
      const [from, to] = [[...hand.subarray(0, 3)], [...hand.subarray(3, 6)]];
      view.line(from, to, colors.ink, 2, { dash: [4, 4], lift: 50 });
      view.dot(from, 5, colors.ink, { lift: 51 });
      view.dot(to, 5, colors.ink, { lift: 51 });
    }
  }

  free() {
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
    const [px, py] = [e.clientX - box.left, e.clientY - box.top];
    let best = null;
    scene().places().forEach(({ at }, i) => {
      const body = scene().bodies[i];
      if (!body.mass) return;
      const [x, y, , k] = view.project(at);
      // How far the pointer is outside of the round shape of the body.
      const size = body.radius ?? Math.max(...body.half);
      const gap = Math.hypot(px - x, py - y) - size * k;
      if (gap < 12 && (!best || gap < best.gap)) best = { i, at, gap };
    });
    return best;
  };
  canvas.addEventListener("pointerdown", (e) => {
    const found = pick(e);
    if (!found) return;
    middle = found.at;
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
