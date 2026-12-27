// A landscape with water on it: one height of the ground and one of the water for each square cell.
// Drawn with WebGL, so that the ground cuts the water where the shore is.

import { LIGHT, mix, rgb } from "./view.js";
import { landColor } from "./land.js";
import { PROJECT, look, program } from "./surface.js";

const SOURCES = [`${PROJECT}
in vec3 position, normal;
in vec4 color;
out vec3 place, facing;
out vec4 paint;
void main() {
  gl_Position = project(position);
  place = position;
  facing = normal;
  paint = color;
}`, `#version 300 es
precision highp float;
uniform vec3 light, eye;
uniform float shine;
in vec3 place, facing;
in vec4 paint;
out vec4 pixel;
void main() {
  if (paint.a < 0.01) discard;
  vec3 n = normalize(facing);
  float lit = 0.42 + 0.72 * max(0.0, dot(n, light));
  vec3 toEye = normalize(eye - place);
  float flash = pow(max(0.0, dot(n, normalize(light + toEye))), 60.0);
  vec3 color = paint.rgb * lit + shine * (0.5 * flash + 0.22 * pow(1.0 - max(0.0, dot(n, toEye)), 4.0));
  pixel = vec4(min(color, 1.0) * paint.a, paint.a);
}`];
const [DEEP, SHALLOW, FOAM] = ["#14508f", "#5db4e0", "#ffffff"].map((c) => rgb(c).map((v) => v / 255));
const ROCK = [128, 117, 108].map((v) => v / 255);
/** Numbers per corner: place, normal and color. */
const WIDTH = 10;

const clamp = (x) => Math.max(0, Math.min(1, x));

export class Terrain {
  /**
   * `tall` is how much higher everything looks than it is, and `floor` is the height where the block
   * of ground ends. `paint` can have a color, as numbers from 0 to 1, for some cells.
   */
  constructor(view, { columns, rows, spacing, tall = 1, floor = 0 }) {
    Object.assign(this, { view, columns, rows, spacing, tall, floor, paint: new Map() });
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const [n, m] = [columns, rows];
    // The top, and four sides with two corners below each other.
    this.border = [
      Array.from({ length: n }, (_, i) => i), Array.from({ length: n }, (_, i) => (m - 1) * n + i),
      Array.from({ length: m }, (_, j) => j * n), Array.from({ length: m }, (_, j) => j * n + n - 1),
    ];
    this.corners = n * m + 2 * 2 * (n + m);
    const triangles = [];
    for (let j = 0; j + 1 < m; j++) {
      for (let i = 0; i + 1 < n; i++) {
        const k = j * n + i;
        triangles.push(k, k + n, k + 1, k + 1, k + n, k + n + 1);
      }
    }
    let k = n * m;
    for (const side of this.border) {
      for (let i = 0; i + 1 < side.length; i++) triangles.push(k + 2 * i, k + 2 * i + 1, k + 2 * i + 2, k + 2 * i + 2, k + 2 * i + 1, k + 2 * i + 3);
      k += 2 * side.length;
    }
    this.triangles = new Uint32Array(triangles);
    this.land = new Float32Array(WIDTH * this.corners);
    this.water = new Float32Array(WIDTH * this.corners);

    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.shape = program(gl, SOURCES, ["position", "normal", "color"]);
    this.buffers = { land: gl.createBuffer(), water: gl.createBuffer(), triangles: gl.createBuffer() };
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.buffers.triangles);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, this.triangles, gl.STATIC_DRAW);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** The place of a cell in the picture. */
  place(cell, height) {
    const { columns, spacing, tall } = this;
    return [((cell % columns) + 0.5) * spacing, height * tall, (Math.floor(cell / columns) + 0.5) * spacing];
  }

  /** Writes places, normals and colors for a field of heights. `bottom` is where the sides end. */
  fill(out, heights, bottom, colorOf, sideColor) {
    const { columns: n, rows: m, spacing, tall } = this;
    for (let j = 0; j < m; j++) {
      for (let i = 0; i < n; i++) {
        const k = j * n + i;
        const [l, r, u, d] = [i ? k - 1 : k, i + 1 < n ? k + 1 : k, j ? k - n : k, j + 1 < m ? k + n : k];
        const slopeX = (tall * (heights[r] - heights[l])) / (spacing * (r - l));
        const slopeZ = (tall * (heights[d] - heights[u])) / (spacing * ((d - u) / n));
        const size = 1 / Math.sqrt(slopeX * slopeX + slopeZ * slopeZ + 1);
        const [red, green, blue, alpha] = colorOf(k, size);
        const at = WIDTH * k;
        out[at] = (i + 0.5) * spacing;
        out[at + 1] = heights[k] * tall;
        out[at + 2] = (j + 0.5) * spacing;
        out[at + 3] = -slopeX * size;
        out[at + 4] = size;
        out[at + 5] = -slopeZ * size;
        out[at + 6] = red;
        out[at + 7] = green;
        out[at + 8] = blue;
        out[at + 9] = alpha;
      }
    }
    let at = WIDTH * n * m;
    this.border.forEach((side, which) => {
      const normal = [[0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]][which];
      for (const k of side) {
        const color = sideColor(k);
        for (const y of [heights[k], Math.min(heights[k], bottom(k))]) {
          out.set([...this.place(k, y), ...normal, ...color], at);
          at += WIDTH;
        }
      }
    });
  }

  /**
   * Draws the ground and the water. `warm` is a color for water that is faster than its waves, and
   * `sea` the height from which the colors of the land start.
   */
  draw({ grounds, levels, depths, froudes }, { sea = 0, high = 20, warm = null, dirt }) {
    const { view, gl, canvas } = this;
    // Seen from below, the picture would be wrong.
    view.pitch = Math.max(0.12, view.pitch);
    const side = rgb(dirt).map((v) => v / 255);
    this.fill(this.land, grounds, () => this.floor, (k, flat) => {
      const own = this.paint.get(k);
      if (own) return own;
      const t = (grounds[k] - sea) / high;
      const color = landColor(t < 0 ? 0.42 : 0.44 + 0.3 * Math.min(1, t));
      const steep = clamp((flat - 0.45) / 0.25);
      return [0, 1, 2].map((c) => (color[c] / 255) * steep + ROCK[c] * (1 - steep)).concat(1);
    }, () => [...side, 1]);
    const fast = warm && rgb(warm).map((v) => v / 255);
    const color = (k) => {
      const h = depths[k];
      if (h < 0.003) return [...SHALLOW, 0];
      const deep = 1 - Math.exp(-h / 5);
      const over = clamp((froudes[k] - 0.9) / (fast ? 0.2 : 1.6));
      const to = fast ?? FOAM;
      const share = fast ? 0.9 * over : 0.65 * over;
      const alpha = clamp(h / 0.12) * (0.62 + 0.33 * deep);
      return [0, 1, 2].map((c) => (SHALLOW[c] + (DEEP[c] - SHALLOW[c]) * deep) * (1 - share) + to[c] * share).concat(alpha);
    };
    this.fill(this.water, levels, (k) => grounds[k], color, (k) => (depths[k] < 0.05 ? [0, 0, 0, 0] : [...DEEP, 0.72]));
    if (!gl) return this.paintSlowly();

    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    look(gl, this.shape, view);
    const { at } = this.shape;
    gl.uniform3fv(at.light, LIGHT);
    gl.uniform3fv(at.eye, view.fromView([0, 0, view.far]).map((v, k) => v + view.target[k]));
    gl.uniform1f(at.lift, 0);
    for (const name of ["land", "water"]) {
      gl.uniform1f(at.shine, name === "water" ? 1 : 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[name]);
      gl.bufferData(gl.ARRAY_BUFFER, this[name], gl.DYNAMIC_DRAW);
      [[3, 0], [3, 12], [4, 24]].forEach(([size, start], slot) => {
        gl.enableVertexAttribArray(slot);
        gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 4 * WIDTH, start);
      });
      gl.drawElements(gl.TRIANGLES, this.triangles.length, gl.UNSIGNED_INT, 0);
    }
    view.push(-1e6, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }

  /** Without WebGL: squares of two cells, sorted by the view. */
  paintSlowly() {
    const { view, columns: n, rows: m, land, water } = this;
    const corner = (from, k) => [from[WIDTH * k], from[WIDTH * k + 1], from[WIDTH * k + 2]];
    const hex = (from, k) => `#${[6, 7, 8].map((c) => Math.round(255 * clamp(from[WIDTH * k + c])).toString(16).padStart(2, "0")).join("")}`;
    for (let j = 0; j + 2 < m; j += 2) {
      for (let i = 0; i + 2 < n; i += 2) {
        const k = j * n + i;
        const wet = water[WIDTH * k + 9];
        const from = wet > 0.05 ? water : land;
        view.polygon([k, k + 2, k + 2 * n + 2, k + 2 * n].map((q) => corner(from, q)), { fill: mix(hex(land, k), hex(from, k), wet > 0.05 ? wet : 1) });
      }
    }
  }

  /** Where the pointer meets the ground or the water, as x and z, or null. */
  under(event, heights) {
    const { view, columns, rows, spacing, tall } = this;
    const { origin, direction } = view.ray(event);
    const at = (t) => origin.map((v, k) => v + t * direction[k]);
    const above = ([x, y, z]) => {
      const [i, j] = [Math.floor(x / spacing), Math.floor(z / spacing)];
      return i < 0 || j < 0 || i >= columns || j >= rows ? null : y - heights[j * columns + i] * tall;
    };
    for (let t = 0.5; t < 2; t += 0.002) {
      const p = at(t);
      const d = above(p);
      if (d !== null && d <= 0) return [p[0], p[2]];
    }
    return null;
  }
}
