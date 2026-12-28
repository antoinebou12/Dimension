// A rope of `RopeLab` as a tube, and a pointer that pulls it.

import { colors } from "./view.js";
import { Tube } from "./shapes.js";
import { vectors } from "./math.js";

export class RopeScene {
  /** `points` has three numbers for each point of the rope. */
  constructor(RopeLab, solids, points, radius, mass) {
    this.lab = new RopeLab(points, radius, mass);
    this.solids = solids;
    this.radius = radius;
    this.count = points.length / 3;
    this.tube = new Tube(this.count, radius);
  }

  points() {
    return vectors(this.lab.points());
  }

  /** The pairs of pieces that are inside of each other by more than a share of the radius. */
  crossed(share = 0.4) {
    const near = this.lab.nearPairs();
    const found = [];
    for (let i = 0; i < near.length; i += 2) {
      const [a, b] = [near[i], near[i + 1]];
      if (this.lab.areNeighbors(a, b)) continue;
      const [x, y, z, u, v, w] = this.lab.closest(a, b);
      if (Math.hypot(u - x, v - y, w - z) < (2 - share) * this.radius) found.push([a, b]);
    }
    return found;
  }

  /** What `Solids` draws. Pieces that are inside of each other are red. */
  item(color) {
    const shares = new Float32Array(this.count);
    for (const pair of this.crossed()) for (const i of pair) shares[i] = shares[i + 1] = 1;
    this.tube.move(this.points(), shares);
    return { mesh: this.tube, color, core: colors.bad };
  }

  free() {
    this.solids.free(this.tube);
    this.lab.free();
  }
}

/** Lets the pointer pull the nearest point of the rope that `scene()` returns, with a largest force. */
export function pullRope(view, scene, strength) {
  const { canvas } = view;
  let held = null;
  const nearest = (e) => {
    const box = canvas.getBoundingClientRect();
    let best = null;
    scene()?.points().forEach((place, i) => {
      const [x, y] = view.project(place);
      const d = Math.hypot(e.clientX - box.left - x, e.clientY - box.top - y);
      if (d < 24 && (!best || d < best.d)) best = { i, place, d };
    });
    return best;
  };
  const pull = (e) => scene().lab.pull(held.i, view.unproject(e, held.place), strength);
  canvas.addEventListener("pointerdown", (e) => {
    held = nearest(e);
    if (!held) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    pull(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (held) pull(e);
    else canvas.style.cursor = nearest(e) ? "grab" : "";
  });
  const stop = () => {
    if (held) scene()?.lab.pull(held.i, [0, 0, 0], 0);
    held = null;
    view.busy = false;
  };
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
}
