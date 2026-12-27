// An arm in a plane among obstacles, and the map of its angles. Shared by the demos of config-space.

import { colors, fade, mix, rgb } from "./view.js";
import { Pixels } from "./pixels.js";

const NAMES = "ABC";
/** Colors of the obstacles, the same in the room and on the map. */
export const obstacleColor = (i) => [colors.s2, colors.s3, colors.low][i % 3];

/** Obstacles are `{ at, radius }` for circles and `{ at, half }` for boxes. */
export const flatten = (obstacles) => Float64Array.from(obstacles.flatMap(({ at: [x, y], radius, half }) =>
  (radius ? [0, x, y, radius, 0] : [1, x - half[0], y - half[1], x + half[0], y + half[1]])));

export function drawObstacles(view, obstacles, { letters = true } = {}) {
  obstacles.forEach(({ at: [x, y], radius, half }, i) => {
    const [a, b, , k] = view.project([x, y, 0]);
    view.push(-10, (c) => {
      c.beginPath();
      if (radius) c.arc(a, b, radius * k, 0, 7);
      else c.rect(a - half[0] * k, b - half[1] * k, 2 * half[0] * k, 2 * half[1] * k);
      c.fillStyle = mix(colors.stage, obstacleColor(i), 0.45);
      c.strokeStyle = obstacleColor(i);
      c.lineWidth = 2;
      c.fill();
      c.stroke();
    });
    if (letters) view.text([x, y, 0], NAMES[i], { dx: 0, dy: 5, align: "center", lift: -5 });
  });
}

/** Handles that move the obstacles inside of a frame of ± `room`. */
export const obstacleHandles = (obstacles, room, changed) => obstacles.map((obstacle) => ({
  at: [...obstacle.at, 0],
  reach: 30,
  move: ([x, y]) => {
    obstacle.at = [x, y].map((v, k) => Math.max(-room[k], Math.min(room[k], v)));
    changed();
  },
}));

/** The bones of an arm as thick lines with round ends, and its joints. `joints` is a flat list. */
export function drawArm(view, joints, radius, color, { alpha = 1, lift = 0 } = {}) {
  const points = [[0, 0]];
  for (let i = 0; i < joints.length; i += 2) points.push([joints[i], joints[i + 1]]);
  const pixels = points.map(([x, y]) => view.project([x, y, 0]));
  view.push(lift, (c) => {
    c.beginPath();
    pixels.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.lineCap = c.lineJoin = "round";
    c.lineWidth = 2 * radius * view.scale;
    c.strokeStyle = mix(colors.stage, color, alpha);
    c.stroke();
    pixels.slice(0, -1).forEach(([x, y]) => {
      c.beginPath();
      c.arc(x, y, 0.45 * radius * view.scale, 0, 7);
      c.fillStyle = colors.stage;
      c.fill();
    });
  });
}

/** The floor plate that carries the arm. */
export function drawFoot(view, radius) {
  const [x, y, , k] = view.project([0, 0, 0]);
  view.push(-1, (c) => {
    c.beginPath();
    c.arc(x, y, 2 * radius * k, 0, 7);
    c.fillStyle = colors.shape;
    c.fill();
  });
}

/**
 * The map of the two angles on a flat `View` whose units are radians. It is filled in parts, so that
 * no frame takes long.
 */
export class AngleMap {
  constructor(view, map, size = 144) {
    Object.assign(this, { view, map, size, cursor: 0, left: size, hidden: false });
    this.pixels = new Pixels(size, size);
    this.cells = new Uint8Array(size * size);
    [this.x0, this.x1, this.y0, this.y1] = map.limits();
  }

  /** Call this when an obstacle has moved. */
  changed() {
    this.left = this.size;
  }

  /** Fills some more rows. Returns whether something new is to be seen. */
  work(milliseconds = 5) {
    if (!this.left) return false;
    const end = performance.now() + milliseconds;
    while (this.left && performance.now() < end) {
      const count = Math.min(8, this.size - this.cursor, this.left);
      this.cells.set(this.map.rows(this.size, this.cursor, count), this.cursor * this.size);
      this.cursor = (this.cursor + count) % this.size;
      this.left -= count;
    }
    this.paint();
    return true;
  }

  paint() {
    const palette = [rgb(colors.stage), ...[0, 1, 2].map((i) => rgb(mix(colors.stage, obstacleColor(i), 0.55)))];
    this.pixels.paint((i) => palette[this.cells[i]]);
    // A letter goes into the middle of the largest group of cells of each obstacle.
    this.letters = [1, 2, 3].map((n) => this.middle(n));
  }

  /** The cell of an obstacle with the most cells of the same kind around it. */
  middle(n) {
    const { size, cells } = this;
    let best = null;
    for (let row = 4; row < size; row += 6) {
      for (let column = 4; column < size; column += 6) {
        if (cells[row * size + column] !== n) continue;
        let reach = 1;
        const same = (r, c) => r >= 0 && r < size && c >= 0 && c < size && cells[r * size + c] === n;
        while (reach < size && same(row - reach, column) && same(row + reach, column) && same(row, column - reach) && same(row, column + reach)) reach++;
        if (!best || reach > best.reach) best = { reach, row, column };
      }
    }
    if (!best || best.reach < 5) return null;
    return [this.x0 + ((best.column + 0.5) / size) * (this.x1 - this.x0), this.y1 - ((best.row + 0.5) / size) * (this.y1 - this.y0), 0];
  }

  inside([x, y]) {
    return [Math.max(this.x0, Math.min(this.x1, x)), Math.max(this.y0, Math.min(this.y1, y))];
  }

  draw() {
    const { view, x0, x1, y0, y1 } = this;
    const [left, top] = view.project([x0, y1, 0]);
    const [right, bottom] = view.project([x1, y0, 0]);
    view.push(-1e3, (c) => {
      if (!this.hidden) this.pixels.draw(c, left, top, right - left, bottom - top, { smooth: true });
      c.strokeStyle = colors.muted;
      c.lineWidth = 1;
      c.strokeRect(left, top, right - left, bottom - top);
    });
    for (const degrees of [-120, -60, 0, 60, 120]) {
      const v = (degrees * Math.PI) / 180;
      const text = `${degrees}°`.replace("-", "−");
      view.line([v, y0, 0], [v, y1, 0], fade(colors.muted, 0.25), 1, { lift: -900 });
      view.line([x0, v, 0], [x1, v, 0], fade(colors.muted, 0.25), 1, { lift: -900 });
      view.text([v, y0, 0], text, { dx: 0, dy: 17, align: "center", color: colors.muted });
      view.text([x0, v, 0], text, { dx: -6, dy: 4, align: "right", color: colors.muted });
    }
    view.text([0, y0, 0], "angle of the shoulder", { dx: 0, dy: 34, align: "center", color: colors.muted });
    view.text([x0, y1, 0], "angle of the elbow", { dx: 0, dy: -8, color: colors.muted });
    if (!this.hidden) this.letters?.forEach((at, i) => at && view.text(at, NAMES[i], { dx: 0, dy: 5, align: "center" }));
  }
}

/** The part of the view that the map needs, with room for its numbers. */
export const MAP_VIEW = { flat: true, target: [-0.4, -0.17, 0], fit: [3.95, 3.3] };
export const ROOM_VIEW = { flat: true, target: [0, 0, 0], fit: [1.95, 1.95] };
export const degrees = (angle) => `${Math.round((180 * angle) / Math.PI)}°`.replace("-", "−");
