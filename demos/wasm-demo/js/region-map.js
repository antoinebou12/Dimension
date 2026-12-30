// A region between walls, seen from above, for the page about interior points: its colors from the
// cost and the barrier, and a dial that turns the direction in which the cost falls.

import { colors, draggable, fade, mix, rgb } from "./view.js";
import { groups } from "./fields.js";
import { Ground, banded, raysShape } from "./ground.js";
import { heights, landHeights } from "./relief.js";
import { Pixels } from "./pixels.js";

const BANDS = 18;
/** Places of the ground in 3D: on each way to the wall, and ways. */
const [RINGS, SPOKES] = [18, 360];
/** The regions reach a bit further up than down. */
const MIDDLE = 0.16;
/** The dial in a corner that is free, in pixels. */
const DIAL = 30;

export class RegionMap {
  constructor(root, label, className = "tall") {
    this.view = new Ground(root, label, { className, target: [0, MIDDLE, 0], fit: [2.15, 1.53], yaw: 0.4 });
    this.known = "";
  }

  show(region, angle) {
    Object.assign(this, { region, angle, known: "", changes: (this.changes ?? 0) + 1, outline: groups(region.outline(720), 2) });
    this.view.dirty = true;
  }

  get area() {
    const { width, height, scale } = this.view;
    const [x, y] = [width / 2 / scale, height / 2 / scale];
    return new Float64Array([-x, MIDDLE - y, x, MIDDLE + y]);
  }

  /** The region with its walls. The colors show the cost and a barrier with this weight. */
  ground(weight) {
    const { view } = this;
    view.clear();
    this.drawDial();
    if (view.solid) {
      view.setShape([weight, this.changes].join(), () => raysShape(this.region.surface(weight, RINGS, SPOKES), RINGS));
      view.drawShape(banded(landHeights(), BANDS));
      view.trail(this.outline.map((p) => [...p, 0]), colors.ink, 3, { lift: -10 });
      view.fence(this.outline.map(([x, y]) => [0.998 * x, 0.998 * y]), colors.ink, { alpha: 0.07, lift: -11 });
      return;
    }
    // Half of the pixels are enough for smooth bands, and four times as fast while a slider moves.
    const [columns, rows] = [view.width, view.height].map((v) => Math.max(1, Math.min(700, Math.round(v / 1.5))));
    const key = [weight, columns, rows, colors.stage].join();
    if (key !== this.known) {
      this.known = key;
      const values = this.region.picture(weight, this.area, columns, rows);
      const palette = heights();
      const outside = rgb(colors.stage);
      this.pixels = new Pixels(columns, rows).paint((i) => {
        if (Number.isNaN(values[i])) return outside;
        const at = 3 * Math.round((255 * Math.min(BANDS - 1, Math.floor(values[i] * BANDS))) / (BANDS - 1));
        return palette.subarray(at, at + 3);
      });
    }
    view.push(-1e5, (c) => {
      c.save();
      this.trace(c);
      c.clip();
      this.pixels.draw(c, 0, 0, view.width, view.height, { smooth: true });
      c.restore();
    });
    view.push(-10, (c) => {
      this.trace(c);
      c.strokeStyle = colors.ink;
      c.lineWidth = 3;
      c.lineJoin = "round";
      c.stroke();
    });
  }

  trace(c) {
    c.beginPath();
    this.outline.forEach((p) => c.lineTo(...this.view.project([...p, 0]).slice(0, 2)));
    c.closePath();
  }

  get dial() {
    return [46, this.view.solid ? this.view.height - 64 : 46];
  }

  drawDial() {
    const [[x, y], radius] = [this.dial, DIAL];
    const way = this.view.onCanvas([Math.cos(this.angle), Math.sin(this.angle)]);
    const [dx, dy] = way.map((v) => v / Math.hypot(...way));
    this.view.push(40, (c) => {
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
      c.fillStyle = mix(colors.stage, colors.s3, 0.12);
      c.fill();
      c.strokeStyle = fade(colors.s3, 0.5);
      c.lineWidth = 1.5;
      c.stroke();
      c.strokeStyle = c.fillStyle = colors.s3;
      c.lineWidth = 3;
      c.lineCap = "round";
      c.beginPath();
      c.moveTo(x - 0.6 * radius * dx, y - 0.6 * radius * dy);
      c.lineTo(x + 0.5 * radius * dx, y + 0.5 * radius * dy);
      c.stroke();
      c.beginPath();
      c.moveTo(x + 0.95 * radius * dx, y + 0.95 * radius * dy);
      c.lineTo(x + 0.35 * radius * dx - 8 * dy, y + 0.35 * radius * dy + 8 * dx);
      c.lineTo(x + 0.35 * radius * dx + 8 * dy, y + 0.35 * radius * dy - 8 * dx);
      c.fill();
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = "left";
      c.lineWidth = 4;
      c.lineJoin = "round";
      c.strokeStyle = colors.stage;
      c.strokeText("Cheaper", x - radius, y + radius + 18);
      c.fillText("Cheaper", x - radius, y + radius + 18);
    });
  }

  /** The best place of all. */
  star() {
    const [x, y] = this.view.project([...this.region.best(), 0]);
    this.view.push(20, (c) => {
      c.beginPath();
      for (let i = 0; i < 10; i++) {
        const [size, angle] = [i % 2 ? 5 : 11, (Math.PI * i) / 5 - Math.PI / 2];
        c.lineTo(x + size * Math.cos(angle), y + size * Math.sin(angle));
      }
      c.closePath();
      c.strokeStyle = colors.stage;
      c.lineWidth = 4;
      c.lineJoin = "round";
      c.stroke();
      c.fillStyle = colors.ink;
      c.fill();
    });
  }

  /** `turn(angle)` when somebody drags the dial, `move(place)` when somebody drags the `start()`. */
  drag(turn, start = null, move = null) {
    const { view } = this;
    draggable(view, () => {
      const [x, y] = this.dial;
      const dial = {
        at: [0, 0, 0],
        pixel: [x, y],
        reach: DIAL + 6,
        move: (_, event) => {
          const box = view.canvas.getBoundingClientRect();
          const [a, b] = [event.clientX - box.left - x, event.clientY - box.top - y];
          if (Math.hypot(a, b) < 4) return;
          const [mx, my] = view.fromCanvas([a, b]);
          turn(Math.atan2(my, mx));
        },
      };
      return start ? [{ at: [...start(), 0], move: ([a, b]) => move(Array.from(this.region.inside(a, b))) }, dial] : [dial];
    });
  }
}

export const REGIONS = [["corners", "Six walls"], ["many", "Many walls"], ["round", "Round walls"]];
/** Degrees from 0 to 360 for a direction. */
export const degrees = (angle) => ((Math.round((angle * 180) / Math.PI) % 360) + 360) % 360;
export const radians = (turn) => (turn * Math.PI) / 180;
