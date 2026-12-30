// Draws a table of heights as a map or in 3D: pins, triangles, normals and lines of equal height.

import { colors, fade, mix, rgb } from "../../demos/js/view.js";
import { Ground } from "../../demos/js/ground.js";
import { Pixels } from "../../demos/js/pixels.js";

export const [WIDE, DEEP] = [4, 3];
/** The surface is drawn with this many squares for each unit, also if the table has fewer points. */
const FINE = 16;
const HALF = [2.14, 1.62];
const css = ([r, g, b]) => `rgb(${r | 0},${g | 0},${b | 0})`;
const EDGE = [[0, 0], [WIDE, 0], [WIDE, DEEP], [0, DEEP]];

export class Terrain extends Ground {
  constructor(root, label, options) {
    // The height 1 in the table is as long as 1 on the map.
    super(root, label, { className: "tall", tall: 1 / HALF[1], yaw: 0.45, pitch: 0.62, fit: HALF, ...options });
    this.target = [WIDE / 2, DEEP / 2, 0];
    this.items = [];
  }

  /** `cells` is the number of squares for each unit. */
  setTable(cells, heights) {
    Object.assign(this, { cells, columns: WIDE * cells + 1, rows: DEEP * cells + 1, heights });
    this.setShape("table", () => ({
      height: (x, y) => this.mean(this.heights, x, y),
      covers: (x, y) => x >= 0 && x <= WIDE && y >= 0 && y <= DEEP,
      ends: EDGE.flatMap(([x, y]) => [[x, y, 0], [x, y, 0.72]]),
    }));
    this.dirty = true;
  }

  /** The value between the three corners of a triangle. `values` has `size` numbers for each corner. */
  mean(values, x, y, size = 1, part = 0) {
    const { cells, columns, rows } = this;
    const [u, v] = [Math.max(0, Math.min(columns - 1, x * cells)), Math.max(0, Math.min(rows - 1, y * cells))];
    const [i, j] = [Math.min(Math.floor(u), columns - 2), Math.min(Math.floor(v), rows - 2)];
    const [a, b] = [u - i, v - j];
    const at = (right, up) => values[((j + up) * columns + i + right) * size + part];
    if (a + b <= 1) return (1 - a - b) * at(0, 0) + a * at(1, 0) + b * at(0, 1);
    return (a + b - 1) * at(1, 1) + (1 - a) * at(0, 1) + (1 - b) * at(1, 0);
  }

  /** The place of a corner of the table. */
  corner(k) {
    return [(k % this.columns) / this.cells, Math.floor(k / this.columns) / this.cells, 0];
  }

  /** Everything on the ground is drawn from the back to the front. */
  add(depth, draw) {
    this.items.push({ depth, draw });
  }

  start() {
    this.clear();
    this.items.length = 0;
    // What lies on the ground comes after the squares around it.
    const [p, q] = [[0, 0], [1, 1]].map(([a, b]) => this.project(this.above(a / FINE, b / FINE, 0.5))[2]);
    this.lift = 2 * Math.abs(p - q);
  }

  finish() {
    const items = this.items.slice().sort((a, b) => a.depth - b.depth);
    this.push(-1e3, (c) => {
      for (const { draw } of items) draw(c);
    });
    this.flush();
  }

  /** The surface with a color for all of it, or with three numbers for each corner of the table. */
  surface(color) {
    const [n, m] = [WIDE * FINE + 1, DEEP * FINE + 1];
    const places = Array.from({ length: n * m }, (_, k) => [(k % n) / FINE, Math.floor(k / n) / FINE, 0]);
    const shades = Array.isArray(color) ? null : places.map(([x, y]) => [0, 1, 2].map((part) => this.mean(color, x, y, 3, part)));
    if (this.flat) return this.sheetOf(new Pixels(n, m).paint((i) => shades?.[(m - 1 - Math.floor(i / n)) * n + (i % n)] ?? color));
    const seen = places.map((p) => this.project(p));
    for (let k = 0; k < n * (m - 1); k++) {
      if (k % n === n - 1) continue;
      const four = [k, k + 1, k + n + 1, k + n];
      const fill = css(shades ? [0, 1, 2].map((part) => four.reduce((sum, q) => sum + shades[q][part], 0) / 4) : color);
      this.add(four.reduce((sum, q) => sum + seen[q][2], 0) / 4, (c) => {
        c.beginPath();
        for (const q of four) c.lineTo(seen[q][0], seen[q][1]);
        c.closePath();
        c.fillStyle = c.strokeStyle = fill;
        c.lineWidth = 0.7;
        c.fill();
        c.stroke();
      });
    }
  }

  /** The map from above, where the middle of a pixel is a point. */
  sheetOf(pixels) {
    const [[x, y], cell] = [this.project([0, DEEP, 0]), this.scale / FINE];
    this.add(-1, (c) => {
      c.save();
      c.beginPath();
      c.rect(x, y, WIDE * this.scale, DEEP * this.scale);
      c.clip();
      pixels.draw(c, x - cell / 2, y - cell / 2, WIDE * this.scale + cell, DEEP * this.scale + cell, { smooth: true });
      c.restore();
    });
  }

  /** The sides below the surface that the reader can see. */
  walls() {
    if (this.flat) return;
    const [x, y] = this.eye;
    const seen = [y < 0, x > WIDE, y > DEEP, x < 0];
    EDGE.forEach((from, side) => {
      if (!seen[side]) return;
      const to = EDGE[(side + 1) % 4];
      const top = Array.from({ length: 65 }, (_, i) => this.project([0, 1].map((k) => from[k] + ((to[k] - from[k]) * i) / 64)));
      const floor = [to, from].map(([a, b]) => this.project(this.above(a, b, 0)));
      this.add(1, (c) => {
        c.beginPath();
        for (const [a, b] of [...top, ...floor]) c.lineTo(a, b);
        c.closePath();
        c.fillStyle = mix(colors.stage, colors.ink, side % 2 ? 0.34 : 0.26);
        c.fill();
      });
    });
  }

  /** Pieces of line on the ground, with two places each. */
  pieces(all, color, width) {
    for (const [from, to] of all) {
      const [p, q] = [this.project(from), this.project(to)];
      this.add((p[2] + q[2]) / 2 + this.lift, (c) => {
        c.beginPath();
        c.moveTo(p[0], p[1]);
        c.lineTo(q[0], q[1]);
        c.strokeStyle = color;
        c.lineWidth = width;
        c.lineCap = "round";
        c.stroke();
      });
    }
  }

  /** The edges of all triangles, cut into short pieces, so that hills can be in front of them. */
  edges(triangles, color, width) {
    const parts = Math.max(1, FINE / this.cells / 2);
    const pieces = [];
    for (let i = 0; i < triangles.length; i++) {
      const [a, b] = [triangles[i], triangles[i % 3 === 2 ? i - 2 : i + 1]];
      // Each edge inside of the map belongs to two triangles, which go along it in opposite directions.
      const single = [a, b].every((k) => k % this.columns === 0) || [a, b].every((k) => k >= this.columns * (this.rows - 1));
      if (a > b && !single) continue;
      const [from, to] = [this.corner(a), this.corner(b)];
      const at = (t) => from.map((v, k) => v + ((to[k] - v) * t) / parts);
      for (let t = 0; t < parts; t++) pieces.push([at(t), at(t + 1)]);
    }
    this.pieces(pieces, color, width);
  }

  /** A pin for each height, on a plate at the height 0. */
  pins(shade) {
    const plate = EDGE.map(([x, y]) => this.project(this.above(x, y, 0)));
    this.add(-1, (c) => {
      c.beginPath();
      for (const [a, b] of plate) c.lineTo(a, b);
      c.closePath();
      c.fillStyle = mix(colors.stage, colors.ink, 0.09);
      c.fill();
    });
    const radius = Math.max(1.3, Math.min(4.5, (0.13 * this.scale) / this.cells));
    const [stick, ring] = [fade(colors.ink, 0.35), fade(colors.ink, 0.75)];
    for (let k = 0; k < this.heights.length; k++) {
      const place = this.corner(k);
      const [top, foot] = [this.project(place), this.project(this.above(...place.slice(0, 2), 0))];
      const color = css(shade(this.heights[k]));
      this.add(foot[2], (c) => {
        c.beginPath();
        c.moveTo(foot[0], foot[1]);
        c.lineTo(top[0], top[1]);
        c.strokeStyle = stick;
        c.lineWidth = 1.2;
        c.stroke();
        c.beginPath();
        c.arc(top[0], top[1], radius, 0, 7);
        c.fillStyle = color;
        c.fill();
        c.strokeStyle = ring;
        c.lineWidth = 0.9;
        c.stroke();
      });
    }
  }

  /** The table itself: a square with a gray tone and a number for each height. */
  cellsOf(shade) {
    const size = this.scale / this.cells;
    for (let k = 0; k < this.heights.length; k++) {
      const [x, y] = this.project(this.corner(k));
      const tone = shade(this.heights[k]);
      this.add(0, (c) => {
        c.fillStyle = css(tone);
        c.fillRect(x - size / 2, y - size / 2, size + 0.6, size + 0.6);
        if (size < 21) return;
        c.fillStyle = tone[0] > 118 ? "#000000" : "#ffffff";
        c.font = `${size < 30 ? 10 : 12}px system-ui, sans-serif`;
        c.textAlign = "center";
        c.fillText(Math.round(100 * this.heights[k]), x, y + 4);
      });
    }
  }

  /** One short line for each normal, or for some of them if there are many. */
  normals(all, long, color) {
    const every = Math.max(1, this.cells / 4);
    for (let k = 0; k < this.heights.length; k++) {
      if ((k % this.columns) % every || Math.floor(k / this.columns) % every) continue;
      const from = this.corner(k);
      const [a, b, up] = [0, 1, 2].map((part) => all[3 * k + part] * long);
      const [x, y] = [from[0] + a, from[1] + b];
      const [p, q] = [this.project(from), this.project(this.above(x, y, this.heights[k] + up))];
      this.add(p[2] + 2 * this.lift, (c) => {
        c.beginPath();
        c.moveTo(p[0], p[1]);
        c.lineTo(q[0], q[1]);
        c.strokeStyle = color;
        c.lineWidth = 2;
        c.lineCap = "round";
        c.stroke();
        c.beginPath();
        c.arc(p[0], p[1], 2.4, 0, 7);
        c.fillStyle = color;
        c.fill();
      });
    }
  }

  /** The sun over the middle of the map. It shows where the light comes from. */
  sun([x, y, up]) {
    const middle = [WIDE / 2, DEEP / 2];
    const at = (far) => this.above(middle[0] + far * x, middle[1] + far * y, 0.35 + far * up);
    const [p, q] = [this.project(at(1.05)), this.project(at(1.35))];
    this.push(5, (c) => {
      c.strokeStyle = "#c98500";
      c.fillStyle = "#ffd21f";
      c.lineWidth = 2;
      c.beginPath();
      const long = Math.hypot(p[0] - q[0], p[1] - q[1]);
      if (long > 14) {
        c.moveTo(q[0], q[1]);
        c.lineTo(p[0], p[1]);
        c.stroke();
      }
      c.beginPath();
      c.arc(q[0], q[1], 10, 0, 7);
      c.fill();
      c.stroke();
    });
  }
}

/** Gray like in a picture file: black for 0 and white for 1. */
export const gray = (height) => rgb(mix("#000000", "#ffffff", Math.max(0, Math.min(1, height))));
