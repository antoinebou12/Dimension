// Muscles with fibers, tendons, bones and skin. Drawn with WebGL below the lines and labels of a `View`.

import { LIGHT, colors, mix, rgb } from "./view.js";
import { cross, normalize } from "./math.js";
import { PROJECT, look, program } from "./surface.js";

const TURN = 2 * Math.PI;
/** Numbers for each corner: place, normal, the way around and along, and the share of tendon. */
const SIZE = 9;
export const [MUSCLE, TENDON, BONE, SKIN, PLAIN] = [0, 1, 2, 3, 4];

const SOURCES = [`${PROJECT}
in vec3 position, normal, more;
out vec3 at, facing;
out vec2 way;
out float share;
void main() {
  gl_Position = project(position);
  at = position;
  facing = normal;
  way = more.xy;
  share = more.z;
}`, `#version 300 es
precision highp float;
uniform int kind;
uniform vec3 sun, eye, tint;
uniform float active_, bundles, slant, lines, cover;
in vec3 at, facing;
in vec2 way;
in float share;
out vec4 pixel;
float random(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(random(i), random(i + vec2(1, 0)), f.x), mix(random(i + vec2(0, 1)), random(i + 1.0), f.x), f.y);
}
void main() {
  vec3 n = normalize(facing);
  vec3 color = tint;
  vec2 gloss = vec2(0.12, 24.0);
  float soft = 0.0;
  if (kind == 0 || kind == 1) {
    // Bundles of fibers. The number of one is the whole part of a, and the place across it the rest.
    float a = way.x * bundles + slant * way.y;
    a += 0.5 * noise(vec2(a * 0.35, way.y * 4.0));
    float near = clamp(1.6 - 2.2 * fwidth(a), 0.0, 1.0);
    float across = 2.0 * fract(a) - 1.0;
    float own = random(vec2(floor(a), 3.0));
    float thin = noise(vec2(a * 7.0, way.y * 9.0 + 20.0 * own));
    // Each bundle is round, so it has a small highlight of its own.
    vec2 dx = dFdx(way), dy = dFdy(way);
    float area = dx.x * dy.y - dy.x * dx.y;
    vec3 side = (dFdx(at) * dy.y - dFdy(at) * dx.y) * (area < 0.0 ? -1.0 : 1.0);
    side = normalize(side + 1e-9);
    n = normalize(n + side * (0.42 * across * across * across + 0.25 * (thin - 0.5)) * near * lines);
    vec3 rest = vec3(0.72, 0.38, 0.33), work = vec3(0.62, 0.06, 0.06);
    vec3 meat = mix(rest, work, smoothstep(0.0, 0.75, active_));
    float edge = across * across * across * across;
    meat *= 1.0 + near * lines * (0.16 * (own - 0.5) + 0.22 * (thin - 0.5) - 0.36 * edge);
    vec3 cord = vec3(0.95, 0.90, 0.80) * (1.0 + near * (0.16 * (thin - 0.5) - 0.10 * edge));
    // The tendon reaches between the bundles like fingers.
    float white = kind == 1 ? 1.0 : smoothstep(0.38, 0.62, share + 0.42 * (random(vec2(floor(a * 2.0), 9.0)) - 0.5) * step(0.02, share));
    color = mix(meat, cord, white);
    gloss = mix(vec2(0.34, 36.0), vec2(0.5, 60.0), white);
    soft = 1.0 - 0.6 * white;
  } else if (kind == 2) {
    float spots = noise(at.xy * 420.0 + at.z * 310.0) * 0.6 + noise(at.xy * 1100.0 + at.z * 700.0) * 0.4;
    color = mix(vec3(0.90, 0.83, 0.68), vec3(0.93, 0.91, 0.87), share) * (0.93 + 0.12 * spots);
    gloss = mix(vec2(0.14, 20.0), vec2(0.4, 50.0), share);
  } else if (kind == 3) {
    color = tint * (0.96 + 0.08 * noise(at.xy * 160.0 + at.z * 120.0));
    gloss = vec2(0.14, 18.0);
    soft = 0.55;
  }
  float lit = dot(n, sun);
  float bright = clamp((lit + 0.45) / 1.45, 0.0, 1.0);
  // Light goes into flesh and comes out red, so its dark side is warm.
  vec3 dark = mix(vec3(0.40, 0.41, 0.46), vec3(0.46, 0.28, 0.28), soft);
  vec3 shaded = color * mix(dark, vec3(1.1, 1.06, 1.0), bright * bright * (3.0 - 2.0 * bright));
  shaded += color * 0.16 * max(0.0, dot(n, normalize(vec3(-0.7, -0.1, 0.4)))) * vec3(0.8, 0.9, 1.1);
  float facingUs = max(0.0, dot(n, eye));
  float shine = pow(max(0.0, dot(n, normalize(sun + eye))), gloss.y);
  float rim = pow(1.0 - facingUs, 3.0);
  shaded += gloss.x * shine * vec3(1.0, 0.97, 0.93) + 0.12 * rim * vec3(1.0, 0.95, 0.92);
  float alpha = 1.0;
  if (kind == 3) {
    // Thin skin is like a glass: clear in the middle and dense at its edge.
    float glass = clamp(mix(0.9 * cover * cover, 0.25 + cover, pow(1.0 - facingUs, 1.8)) * (cover > 0.0 ? 1.0 : 0.0), 0.0, 1.0);
    alpha = share > 0.0 ? mix(glass, 1.0, share) : glass * (1.0 + share);
  }
  pixel = vec4(min(shaded, 1.0) * alpha, alpha);
}`];

/** A closed surface through rings of points, whose places may change for each picture. */
export class Loft {
  constructor(rows, around = 24) {
    const columns = around + 1;
    Object.assign(this, { rows, around, columns });
    this.corners = new Float32Array(SIZE * rows * columns);
    this.triangles = new Uint16Array(6 * (rows - 1) * around);
    let to = 0;
    for (let i = 0; i + 1 < rows; i++) {
      for (let k = 0; k < around; k++) {
        const [a, b] = [i * columns + k, (i + 1) * columns + k];
        this.triangles.set([a, a + 1, b, a + 1, b + 1, b], to);
        to += 6;
      }
    }
    this.circle = Array.from({ length: columns }, (_, k) => [Math.cos((TURN * k) / around), Math.sin((TURN * k) / around)]);
  }

  /**
   * Rings `{ at, front, side, a, b, share }`: an ellipse around `at` with the half widths `a` along `front`
   * and `b` along `side`. `change(i, k)` may return a factor for the size, and `white(i, k)` more tendon.
   */
  rings(rings, change, white) {
    const { corners, columns, circle } = this;
    let to = 0;
    for (let i = 0; i < this.rows; i++) {
      const { at, front, side, a, b, share = 0 } = rings[i];
      for (let k = 0; k < columns; k++) {
        const more = change ? change(i, k % this.around) : 1;
        const [c, s] = [a * more * circle[k][0], b * more * circle[k][1]];
        for (let d = 0; d < 3; d++) corners[to + d] = at[d] + c * front[d] + s * side[d];
        corners[to + 8] = share + (white ? white(i, k % this.around) : 0);
        to += SIZE;
      }
    }
    return this.finish();
  }

  /** Any places: `place(i, k, to)` writes three numbers into the list, and returns the share of tendon. */
  grid(place) {
    const { corners, columns, rows, around } = this;
    for (let i = 0; i < rows; i++) {
      for (let k = 0; k < columns; k++) {
        const to = SIZE * (i * columns + k);
        corners[to + 8] = place(i, k % around, corners, to);
      }
    }
    return this.finish();
  }

  /** Normals from the neighbors, and the ways around and along. */
  finish() {
    const { corners, rows, columns, around } = this;
    const at = (i, k) => SIZE * (i * columns + k);
    for (let i = 0; i < rows; i++) {
      const [up, down] = [Math.max(0, i - 1), Math.min(rows - 1, i + 1)];
      for (let k = 0; k < columns; k++) {
        const to = at(i, k);
        const [l, r] = [at(i, (k + around - 1) % around), at(i, (k + 1) % around)];
        const [u, d] = [at(up, k), at(down, k)];
        const [ax, ay, az] = [corners[r] - corners[l], corners[r + 1] - corners[l + 1], corners[r + 2] - corners[l + 2]];
        const [bx, by, bz] = [corners[d] - corners[u], corners[d + 1] - corners[u + 1], corners[d + 2] - corners[u + 2]];
        let [x, y, z] = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
        let size = Math.hypot(x, y, z);
        if (Math.hypot(ax, ay, az) < 1e-5) {
          // The point at an end looks along the shape.
          const sign = i === 0 ? -1 : 1;
          [x, y, z] = [sign * bx, sign * by, sign * bz];
          size = Math.hypot(x, y, z);
        }
        corners[to + 3] = x / (size || 1);
        corners[to + 4] = y / (size || 1);
        corners[to + 5] = z / (size || 1);
        corners[to + 6] = k / around;
        corners[to + 7] = i / (rows - 1);
      }
    }
    this.moved = true;
    return this;
  }
}

/** Two directions across a line in space. The first one is to the front if the line goes down. */
export function across(along) {
  const front = normalize(cross([0, 0, 1], along));
  return [front, cross(along, front)];
}

const unit = (color) => rgb(color).map((v) => v / 255);

export class Anatomy {
  constructor(view) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.program = program(gl, SOURCES, ["position", "normal", "more"]);
    gl.enable(gl.DEPTH_TEST);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /**
   * Draws `{ loft, kind, active, bundles, slant, color }`. `lines` is how clear the fibers are, and `cover` how
   * dense the skin is, both from 0 to 1.
   */
  draw(items, { lines = 1, cover = 0 } = {}) {
    const { view, gl, canvas } = this;
    if (!gl) return this.paint(items);
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    look(gl, this.program, view);
    const { at } = this.program;
    gl.uniform1f(at.lift, 0);
    gl.uniform3fv(at.sun, LIGHT);
    gl.uniform3fv(at.eye, view.matrix().filter((_, i) => i % 3 === 2));
    gl.uniform1f(at.lines, lines);
    gl.uniform1f(at.cover, cover);
    for (const item of items) if (item.kind !== SKIN) this.put(item);
    const skins = items.filter((item) => item.kind === SKIN);
    if (skins.length) {
      // Only the layer that is closest to the eye.
      gl.colorMask(false, false, false, false);
      for (const item of skins) if (cover > 0 || item.solid) this.put(item);
      gl.colorMask(true, true, true, true);
      gl.depthFunc(gl.LEQUAL);
      gl.enable(gl.BLEND);
      for (const item of skins) if (cover > 0 || item.solid) this.put(item);
      gl.disable(gl.BLEND);
      gl.depthFunc(gl.LESS);
    }
    view.push(-1e3, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }

  put({ loft, kind, active = 0, bundles = 22, slant = 0, color = "#ffffff" }) {
    const { gl } = this;
    const { at } = this.program;
    if (!loft.buffers) {
      loft.buffers = [gl.createBuffer(), gl.createBuffer()];
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, loft.buffers[1]);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, loft.triangles, gl.STATIC_DRAW);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, loft.buffers[0]);
    if (loft.moved) gl.bufferData(gl.ARRAY_BUFFER, loft.corners, gl.DYNAMIC_DRAW);
    loft.moved = false;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, loft.buffers[1]);
    for (let slot = 0; slot < 3; slot++) {
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 4 * SIZE, 12 * slot);
    }
    gl.uniform1i(at.kind, kind);
    gl.uniform1f(at.active_, active);
    gl.uniform1f(at.bundles, bundles);
    gl.uniform1f(at.slant, slant);
    gl.uniform3fv(at.tint, unit(color));
    gl.drawElements(gl.TRIANGLES, loft.triangles.length, gl.UNSIGNED_SHORT, 0);
  }

  /** Without WebGL: every fourth ring as a band. */
  paint(items) {
    const { view } = this;
    for (const { loft, kind, active = 0, color } of items) {
      if (kind === SKIN) continue;
      const fill = [mix("#b8615a", "#9c1212", active), "#efe4cb", "#e4d6b4", "", color][kind];
      const { corners, rows, columns, around } = loft;
      const at = (i, k) => [...corners.subarray(SIZE * (i * columns + k), SIZE * (i * columns + k) + 3)];
      for (let i = 0; i + 1 < rows; i += 2) {
        for (let k = 0; k < around; k += 3) {
          const j = Math.min(rows - 1, i + 2);
          view.polygon([at(i, k), at(i, k + 3), at(j, k + 3), at(j, k)], { fill: mix(fill, k % 2 ? "#000000" : colors.stage, 0.08) });
        }
      }
    }
  }
}
