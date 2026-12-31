// A picture of a `FlatWorld`, with a hand that pulls bodies and a knife that cuts them.

import { View, colors, fade, mix } from "./view.js";
import { stage } from "./ui.js";

const PALETTE = ["#5b8def", "#ff7a59", "#ffc24b", "#3fc1a0", "#a47bf0", "#f2679b", "#4cc3e6", "#9bd05b"];
/** Colors that lie far apart, one for each island. Before the first step a body is in none: -1. */
const hue = (k) => PALETTE[(3 * Math.max(k, 0) + 1) % PALETTE.length];
const STEP = 1 / 60;
/** Numbers per body in `bodies()`. */
const ROW = 6;

const isHole = (ring) => ring.reduce((sum, [x, y], i) => {
  const [a, b] = ring[(i + 1) % ring.length];
  return sum + x * b - a * y;
}, 0) < 0;

export class FlatScene {
  /** `tool()` returns "throw" or the depth of a cut. `onCut` gets what a cut did. */
  constructor(root, { label, fit = [4.6, 2.9], target = [0, 2.3, 0], tool, onCut }) {
    this.view = new View(stage(root, label, "tall grab"), { flat: true, fit, target });
    Object.assign(this, { world: null, outlines: [], convex: [], parts: false, tool, onCut, hand: null, line: null, islands: false, contacts: false, spare: 0 });
    const { canvas } = this.view;
    const at = (event) => this.view.unproject(event).slice(0, 2);
    canvas.addEventListener("pointerdown", (event) => {
      canvas.setPointerCapture(event.pointerId);
      const point = at(event);
      if (this.tool() === "throw") {
        if (this.world.grab(...point)) this.hand = { body: null, to: point };
      } else {
        this.line = [point, point];
      }
    });
    canvas.addEventListener("pointermove", (event) => {
      if (this.hand) {
        this.hand.to = at(event);
        this.world.drag(...this.hand.to);
      } else if (this.line) {
        this.line[1] = at(event);
      }
    });
    const stop = (event) => {
      if (this.hand) this.world.release();
      if (this.line && event.type === "pointerup") this.cut(...this.line, this.tool());
      this.hand = this.line = null;
    };
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
  }

  load(world) {
    this.world?.free();
    this.world = world;
    this.hand = this.line = null;
    this.spare = 0;
    this.read();
  }

  /** Borders change only with a cut. */
  read() {
    const rings = (flat) => {
      const all = [];
      for (let i = 0; i < flat.length; i += 1 + 2 * flat[i]) {
        all.push(Array.from({ length: flat[i] }, (_, k) => [flat[i + 1 + 2 * k], flat[i + 2 + 2 * k]]));
      }
      return all;
    };
    const bodies = Array.from({ length: this.world.bodies().length / ROW }, (_, body) => body);
    // The holes of an outline follow it, and go around the other way.
    this.outlines = bodies.map((body) => {
      const shapes = [];
      for (const ring of rings(this.world.outlines(body))) {
        if (isHole(ring)) shapes.at(-1).holes.push(ring);
        else shapes.push({ points: ring, holes: [] });
      }
      return shapes;
    });
    this.convex = bodies.map((body) => rings(this.world.parts(body)));
  }

  cut(from, to, depth) {
    if (Math.hypot(to[0] - from[0], to[1] - from[1]) < 0.1) return;
    const [apart, slits, hinges] = this.world.cut(from, to, depth);
    this.read();
    this.onCut?.({ apart, slits, hinges });
  }

  step(dt) {
    this.spare = Math.min(this.spare + dt, 4 * STEP);
    while (this.spare >= STEP) {
      this.world.step(STEP);
      this.spare -= STEP;
    }
  }

  /** Moving bodies, sleeping ones and contact points. */
  numbers() {
    const rows = this.world.bodies();
    let [moving, asleep] = [0, 0];
    for (let i = 0; i < rows.length; i += ROW) {
      if (rows[i + 3] < 0) continue;
      moving++;
      if (!rows[i + 5]) asleep++;
    }
    return { bodies: moving, asleep, islands: this.world.islands(), contacts: this.world.contacts(STEP).length / 5 };
  }

  draw() {
    const { view, world } = this;
    view.clear();
    const rows = world.bodies();
    this.outlines.forEach((shapes, body) => {
      const [x, y, angle, paint, island, awake] = rows.subarray(ROW * body, ROW * (body + 1));
      const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
      const fixed = paint < 0;
      let color = fixed ? mix(colors.shape, colors.stage, 0.45) : this.islands ? hue(island) : PALETTE[paint % PALETTE.length];
      if (this.islands && !fixed && !awake) color = mix(color, colors.stage, 0.65);
      const place = (ring) => ring.map(([a, b]) => [x + cos * a - sin * b, y + sin * a + cos * b, 0]);
      const line = mix(color, "#000000", 0.3);
      for (const { points, holes } of shapes) {
        view.polygon(place(points), { holes: holes.map(place), fill: color, stroke: fixed ? color : line, width: 2.5, lift: fixed ? -2 : 0 });
      }
      if (this.parts && !fixed && this.convex[body].length > 1) {
        this.convex[body].forEach((ring, k) => {
          view.polygon(place(ring), { fill: fade(k % 2 ? "#ffffff" : "#000000", 0.13), stroke: line, width: 1.2, lift: 1 });
        });
      }
    });
    if (this.contacts) {
      const all = world.contacts(STEP);
      for (let i = 0; i < all.length; i += 5) {
        const [cx, cy, nx, ny, force] = all.subarray(i, i + 5);
        const long = Math.min(0.45, 0.004 * Math.sqrt(force));
        view.line([cx - nx * long, cy - ny * long, 0], [cx + nx * long, cy + ny * long, 0], colors.ink, 2, { lift: 3 });
        view.dot([cx, cy, 0], 3.5, colors.bad, { lift: 4 });
      }
    }
    if (this.line) {
      const [a, b] = this.line.map(([px, py]) => [px, py, 0]);
      view.line(a, b, colors.stage, 6, { lift: 8 });
      view.line(a, b, colors.bad, 2.5, { lift: 9 });
    } else if (this.hand) {
      view.dot([...this.hand.to, 0], 6, fade(colors.ink, 0.6), { lift: 9 });
    }
    view.flush();
  }
}
