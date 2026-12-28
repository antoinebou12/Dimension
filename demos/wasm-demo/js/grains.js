// Draws many round grains in a plane, and runs a simulation only as fast as the time allows.

import { colors, mix } from "./view.js";

/**
 * Grains as circles with a mark that shows how they turn. `grains` has x, y, radius and angle of
 * each one, and `paint(i)` gives the color of grain i. Grains of one color take one path, which is
 * much faster than one path for each.
 */
export function drawGrains(view, grains, paint) {
  const { context: c, scale } = view;
  const groups = new Map();
  for (let i = 0; i < grains.length / 4; i++) {
    const color = paint(i);
    let group = groups.get(color);
    if (!group) groups.set(color, (group = [new Path2D(), new Path2D()]));
    const [x, y] = view.project([grains[4 * i], grains[4 * i + 1], 0]);
    const [r, angle] = [grains[4 * i + 2] * scale, grains[4 * i + 3]];
    group[0].moveTo(x + r, y);
    group[0].arc(x, y, r, 0, 7);
    if (r < 3) continue; // too small to see a mark
    const [mx, my] = [x + 0.6 * r * Math.cos(angle), y - 0.6 * r * Math.sin(angle)];
    group[1].moveTo(mx + 0.16 * r, my);
    group[1].arc(mx, my, 0.16 * r, 0, 7);
  }
  for (const [color, [circles, marks]] of groups) {
    const edge = mix(color, colors.ink, 0.35);
    c.fillStyle = color;
    c.fill(circles);
    c.strokeStyle = edge;
    c.lineWidth = 0.8;
    c.stroke(circles);
    c.fillStyle = edge;
    c.fill(marks);
  }
}

/** Walls as lines between places in meters. */
export function drawWalls(view, walls) {
  const { context: c } = view;
  c.strokeStyle = colors.ink;
  c.lineWidth = 4;
  c.lineCap = "round";
  c.beginPath();
  for (const [a, b] of walls) {
    c.moveTo(...view.project([...a, 0]).slice(0, 2));
    c.lineTo(...view.project([...b, 0]).slice(0, 2));
  }
  c.stroke();
}

/**
 * Calls `advance(seconds)` in small pieces until the simulation is where the clock is, or until the
 * time for this picture is used up. `speed` tells how fast it runs compared to real time.
 */
export class Pacer {
  speed = 1;
  #owed = 0;
  constructor(piece = 1 / 240, budget = 6) {
    Object.assign(this, { piece, budget });
  }

  run(dt, advance) {
    this.#owed = Math.min(this.#owed + dt, 1 / 15);
    const start = performance.now();
    let done = 0;
    while (this.#owed >= this.piece && (done === 0 || performance.now() - start < this.budget)) {
      advance(this.piece);
      this.#owed -= this.piece;
      done += this.piece;
    }
    const late = this.#owed > this.piece;
    if (late) this.#owed = 0; // It cannot catch up, so it runs in slow motion.
    if (dt > 0) this.speed += 0.04 * ((late ? Math.min(1, done / dt) : 1) - this.speed);
    return done;
  }
}
