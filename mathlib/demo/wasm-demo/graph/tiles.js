// A map of squares, flat or as columns in 3D, where the height of each square shows a number.

import { colors, fade, mix } from "../../demos/js/view.js";
import { Ground } from "../../demos/js/ground.js";

/** Walls stand this much higher than what is around them. */
const WALL = 0.09;
/** How fast columns grow, per second. */
const SPEED = 2.2;

export class Tiles {
  /** `leader` is another map that has the buttons for 2D and 3D and turns this one with it. */
  constructor(root, label, { width, height, className = "graph-stage", leader = null, solid = true, tall = 1.1, yaw = 0.42, pitch = 0.78 }) {
    Object.assign(this, { width, height, heights: new Float32Array(width * height), goals: new Float32Array(width * height) });
    const fit = [width / 2 + 0.35, height / 2 + 0.35];
    this.view = new Ground(root, label, { className, target: [0, 0, 0], fit, tall, yaw, pitch, solid, leader: leader?.view });
    const [x, y] = [width / 2, height / 2];
    const ends = [[-x, -y], [x, -y], [x, y], [-x, y]].flatMap(([a, b]) => [[a, b, 0], [a, b, 1]]);
    const covers = (a, b) => Math.abs(a) < x && Math.abs(b) < y;
    this.view.shape = { ends, covers, height: (a, b) => (covers(a, b) ? this.heights[this.at(a, b)] : 0) };
    this.view.resize();
  }

  /** The square at a place, row by row from the top. */
  at(x, y) {
    const [column, row] = [Math.floor(x + this.width / 2), Math.floor(this.height / 2 - y)];
    return column < 0 || row < 0 || column >= this.width || row >= this.height ? -1 : row * this.width + column;
  }

  middle(square) {
    return [(square % this.width) + 0.5 - this.width / 2, this.height / 2 - 0.5 - Math.floor(square / this.width)];
  }

  /** The squares beside, above and below a square. */
  around(square) {
    const [column, row] = [square % this.width, Math.floor(square / this.width)];
    return [column > 0 && square - 1, column + 1 < this.width && square + 1, row > 0 && square - this.width, row + 1 < this.height && square + this.width].filter((s) => s !== false);
  }

  /** The heights from 0 to 1 that the columns grow to. A wall is higher than all squares around it. */
  grow(heights, isWall, atOnce = false) {
    for (let i = 0; i < this.goals.length; i++) {
      this.goals[i] = isWall(i) ? WALL + Math.max(0, ...this.around(i).filter((k) => !isWall(k)).map((k) => heights[k])) : heights[i];
    }
    if (atOnce) this.heights.set(this.goals);
    this.view.dirty = true;
  }

  /** True while the columns still grow. */
  tick(dt) {
    let moves = false;
    for (let i = 0; i < this.goals.length; i++) {
      const off = this.goals[i] - this.heights[i];
      if (!off) continue;
      moves = true;
      this.heights[i] = Math.abs(off) < 0.002 ? this.goals[i] : this.heights[i] + off * Math.min(1, SPEED * 2.4 * dt);
    }
    if (moves && this.view.part) this.view.dirty = true;
    return moves;
  }

  /** Pixels per square, about. */
  get side() {
    return this.view.scale * (this.view.flat ? 1 : this.view.zoom);
  }

  /** The pixel above the middle of a square. */
  top(square, dx = 0, dy = 0, up = 0) {
    const [x, y] = this.middle(square);
    return this.view.project(this.view.above(x + dx, y + dy, this.heights[square] + up));
  }

  /** All squares. `colorOf(square)` gives their color. */
  draw(colorOf) {
    const { view, width, height, heights } = this;
    const squares = Array.from({ length: width * height }, (_, i) => i);
    const eye = view.flat ? null : view.eye;
    if (eye) {
      const depth = squares.map((i) => {
        const [x, y] = this.middle(i);
        return view.toView([x, y, 0])[2];
      });
      squares.sort((a, b) => depth[a] - depth[b]);
    }
    const faces = [];
    const corner = (x, y, h) => view.project(view.above(x, y, h));
    for (const i of squares) {
      const [x, y] = this.middle(i);
      const color = colorOf(i);
      const h = heights[i];
      if (eye) {
        for (const [dx, dy, shade] of [[1, 0, 0.2], [-1, 0, 0.2], [0, 1, 0.32], [0, -1, 0.32]]) {
          if ((eye[0] - x - dx / 2) * dx + (eye[1] - y - dy / 2) * dy <= 0) continue;
          const next = this.at(x + dx, y + dy);
          const low = next < 0 ? -0.05 : heights[next];
          if (low >= h) continue;
          const [a, b] = [[x + dx / 2 - dy / 2, y + dy / 2 + dx / 2], [x + dx / 2 + dy / 2, y + dy / 2 - dx / 2]];
          faces.push([mix(color, "#000000", shade), [corner(...a, h), corner(...b, h), corner(...b, low), corner(...a, low)]]);
        }
      }
      faces.push([color, [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => corner(x + a / 2, y + b / 2, h))]);
    }
    const line = mix(colors.stage, colors.ink, 0.12);
    view.push(-1e4, (c) => {
      c.lineWidth = 1;
      c.lineJoin = "round";
      for (const [color, points] of faces) {
        c.beginPath();
        for (const p of points) c.lineTo(p[0], p[1]);
        c.closePath();
        c.fillStyle = color;
        c.fill();
        c.strokeStyle = eye ? mix(color, "#000000", 0.12) : line;
        c.stroke();
      }
    });
  }

  /** Stripes on a square, for something that is there and that nobody knows yet. In 3D, it is a box of lines. */
  ghost(square, color) {
    const { view } = this;
    const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => [a * 0.44, b * 0.44]);
    const low = corners.map(([a, b]) => this.top(square, a, b));
    const at = (u, v) => [0, 1].map((k) => (1 - v) * ((1 - u) * low[0][k] + u * low[1][k]) + v * ((1 - u) * low[3][k] + u * low[2][k]));
    const high = view.flat ? null : corners.map(([a, b]) => this.top(square, a, b, WALL));
    view.push(-9e3, (c) => {
      c.strokeStyle = color;
      c.lineWidth = Math.max(1, 0.06 * this.side);
      c.beginPath();
      for (const t of [0.25, 0.5, 0.75, 1]) {
        c.moveTo(...at(0, t));
        c.lineTo(...at(t, 0));
        if (t === 1) continue;
        c.moveTo(...at(t, 1));
        c.lineTo(...at(1, t));
      }
      for (const ring of [low, high]) {
        ring?.forEach((p, i) => (i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1])));
        if (ring) c.closePath();
      }
      if (high) low.forEach((p, i) => (c.moveTo(p[0], p[1]), c.lineTo(high[i][0], high[i][1])));
      c.stroke();
    });
  }

  /** Whether another column stands between a square and the eye. */
  hidden(square, up = 0.02) {
    return this.view.hides([...this.middle(square), up * this.view.rise]);
  }

  /** A line from square to square, that follows the steps between columns. */
  way(squares, color, width, { lift = 0, dash = [], edge = true } = {}) {
    if (squares.length < 2) return;
    const points = [];
    squares.forEach((square, i) => {
      if (i) {
        const [a, b] = [this.middle(squares[i - 1]), this.middle(square)];
        const [x, y] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
        for (const h of [squares[i - 1], square]) points.push(this.view.project(this.view.above(x, y, this.heights[h] + 0.01)));
      }
      points.push(this.top(square, 0, 0, 0.01));
    });
    const line = (paint, wide) => this.view.push(lift, (c) => {
      c.beginPath();
      for (const p of points) c.lineTo(p[0], p[1]);
      c.setLineDash(dash);
      c.strokeStyle = paint;
      c.lineWidth = wide;
      c.lineJoin = c.lineCap = "round";
      c.stroke();
      c.setLineDash([]);
    });
    if (edge) line(fade(colors.stage, 0.85), width + 3);
    line(color, width);
  }

  /** A ball or a disc on a square. */
  ball(square, color, { size = 0.36, lift = 20, at = null } = {}) {
    const [x, y, , k] = at ?? this.top(square);
    const r = Math.max(5, size * k);
    this.view.push(lift, (c) => {
      const middle = this.view.flat ? y : y - 0.75 * r;
      c.beginPath();
      c.arc(x, middle, r, 0, 7);
      c.fillStyle = color;
      c.fill();
      c.strokeStyle = colors.stage;
      c.lineWidth = 2;
      c.stroke();
      if (this.view.flat) return;
      c.beginPath();
      c.arc(x - 0.32 * r, middle - 0.36 * r, 0.24 * r, 0, 7);
      c.fillStyle = "rgba(255, 255, 255, 0.55)";
      c.fill();
    });
  }

  /** A flag on a square. */
  flag(square, color, lift = 19) {
    const [x, y, , k] = this.top(square);
    const s = Math.max(9, 0.8 * k);
    this.view.push(lift, (c) => {
      const foot = this.view.flat ? y + 0.42 * s : y;
      c.beginPath();
      c.moveTo(x - 0.2 * s, foot);
      c.lineTo(x - 0.2 * s, foot - 0.95 * s);
      c.strokeStyle = colors.ink;
      c.lineWidth = Math.max(1.5, 0.1 * s);
      c.lineCap = "round";
      c.stroke();
      c.beginPath();
      c.moveTo(x - 0.2 * s, foot - 0.95 * s);
      c.lineTo(x + 0.5 * s, foot - 0.68 * s);
      c.lineTo(x - 0.2 * s, foot - 0.4 * s);
      c.closePath();
      c.fillStyle = color;
      c.fill();
      c.strokeStyle = colors.stage;
      c.lineWidth = 1;
      c.stroke();
    });
  }

  /** A number on a square. */
  number(square, text, color, { size = 0.42, dy = 0, light = false, lift = 5 } = {}) {
    const [x, y, , k] = this.top(square, 0, dy);
    this.view.push(lift, (c) => {
      c.font = `${light ? 500 : 700} ${Math.round(size * k)}px system-ui, sans-serif`;
      c.textAlign = "center";
      c.fillStyle = color;
      c.fillText(text, x, y + 0.34 * size * k);
    });
  }

  /**
   * Lets the reader change the map. In 2D, one can drag the `ends()`, and paint: `paint(square, on)` gets
   * each square once, and `on` is the opposite of `filled(square)` for the first one. In 3D, a click
   * changes one square, and a drag turns the picture.
   */
  edit({ ends = () => [], moved = () => {}, filled = () => false, paint, changed = () => {} }) {
    const { view } = this;
    const { canvas } = view;
    let [held, on, last, from] = [-1, false, null, null];
    const under = (e) => view.unproject(e).slice(0, 2);
    const free = (square) => square >= 0 && !ends().includes(square);
    const brush = (to) => {
      const start = last ?? to;
      const count = Math.max(1, Math.ceil(2 * Math.hypot(to[0] - start[0], to[1] - start[1])));
      let any = false;
      for (let i = 0; i <= count; i++) {
        const square = this.at(...start.map((v, k) => v + ((to[k] - v) * i) / count));
        if (!free(square) || filled(square) === on) continue;
        paint(square, on);
        any = true;
      }
      last = to;
      if (any) changed();
    };
    canvas.addEventListener("pointerdown", (e) => {
      const place = under(e);
      from = [e.clientX, e.clientY];
      if (!view.flat) return;
      view.busy = true;
      canvas.setPointerCapture(e.pointerId);
      const near = ends().map((square) => Math.hypot(...this.middle(square).map((v, k) => v - place[k])));
      held = near.findIndex((d) => d < Math.max(0.75, 16 / this.side) && d === Math.min(...near));
      if (held >= 0) return;
      const square = this.at(...place);
      on = square >= 0 && !filled(square);
      last = null;
      brush(place);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!view.flat || !from) return;
      const place = under(e);
      if (held < 0) return brush(place);
      const square = this.at(...place);
      if (free(square) && !filled(square)) moved(held, square);
    });
    const stop = (e) => {
      if (from && !view.flat && e.type === "pointerup" && Math.hypot(e.clientX - from[0], e.clientY - from[1]) < 5) {
        const square = this.at(...under(e));
        if (free(square)) {
          paint(square, !filled(square));
          changed();
        }
      }
      [held, last, from] = [-1, null, null];
      view.busy = false;
    };
    canvas.addEventListener("pointerup", stop);
    canvas.addEventListener("pointercancel", stop);
    canvas.addEventListener("touchstart", (e) => view.busy && e.preventDefault(), { passive: false });
    canvas.style.cursor = "crosshair";
  }
}
