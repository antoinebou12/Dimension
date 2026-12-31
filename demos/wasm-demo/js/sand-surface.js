// A map of heights that looks like sand or mud, and solid things that stand in it. WebGL reads the heights
// from a texture, so a new map costs one upload for each picture.

import { colors, lean, mix, rgb } from "./view.js";
import { normalize, rotate } from "./math.js";
import { PROJECT, look, program } from "./surface.js";

/** Low enough to show every line in the sand. Sand is never as steep, so it casts no shadow on itself. */
const SUN = normalize([-0.62, 0.72, -0.5]);

const SAND = [`${PROJECT}
uniform highp sampler2D heights;
uniform float spacing, rim;
uniform vec3 mud;
out vec3 place, facing;
float at(ivec2 p) { return texelFetch(heights, clamp(p, ivec2(0), textureSize(heights, 0) - 1), 0).r; }
void main() {
  ivec2 size = textureSize(heights, 0);
  ivec2 p = ivec2(gl_VertexID % size.x, gl_VertexID / size.x);
  // A steep wall in mud is a staircase of columns. The columns beside it count too, or each step would show as a stripe.
  vec2 slope = vec2(0.0);
  for (int k = -1; k <= 1; k++) {
    float share = k == 0 ? 1.0 - 0.5 * mud.x : 0.25 * mud.x;
    slope += share * vec2(at(p + ivec2(1, k)) - at(p + ivec2(-1, k)), at(p + ivec2(k, 1)) - at(p + ivec2(k, -1)));
  }
  facing = normalize(vec3(-slope.x, 2.0 * spacing, -slope.y));
  // The columns at the border reach to the wall, and never look higher than it.
  vec2 side = vec2(equal(p, size - 1)) - vec2(equal(p, ivec2(0)));
  float height = side == vec2(0.0) ? at(p) : min(at(p), rim);
  place = vec3(vec2(p) + 0.5 + 0.5 * side, height).xzy * vec3(spacing, 1.0, spacing);
  gl_Position = project(place);
}`, `#version 300 es
precision highp float;
uniform vec3 sun, steep, eye;
uniform vec3 mud;          // how brown and how shiny it is, and if the floor shows where nothing lies
uniform vec4 thing, axle;  // the middle and radius, and the axis and width of a wheel, or 0 for a ball
uniform vec2 limit;        // the tangent of the steepest angle, and how much of the color to show
in vec3 place, facing;
out vec4 pixel;
float random(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
// Soft bumps with a size of one, and their slope.
vec3 bumps(vec2 p) {
  vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f), d = 6.0 * f * (1.0 - f);
  float a = random(i), b = random(i + vec2(1, 0)), c = random(i + vec2(0, 1)), e = random(i + 1.0);
  float k = a - b - c + e;
  return vec3(a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y, d * (vec2(b - a, c - a) + k * u.yx));
}
// 1 where the thing hides the sun.
float shadow() {
  if (thing.w <= 0.0) return 0.0;
  vec3 from = place - thing.xyz;
  vec3 way = sun;
  float t = -dot(from, way);
  if (axle.w > 0.0) {
    float a = dot(from, axle.xyz), b = dot(way, axle.xyz);
    vec3 across = from - a * axle.xyz, along = way - b * axle.xyz;
    b = abs(b) < 1e-4 ? 1e-4 : b;
    vec2 ends = vec2(-0.5, 0.5) * axle.w / b - a / b;
    t = clamp(-dot(across, along) / dot(along, along), min(ends.x, ends.y), max(ends.x, ends.y));
    from = across;
    way = along;
  }
  return t < 0.0 ? 0.0 : 1.0 - smoothstep(0.9 * thing.w, 1.06 * thing.w, length(from + t * way));
}
void main() {
  // Grains of half a millimeter. Far away, they are smaller than a pixel and fade out.
  vec2 grain = floor(place.xz * 2000.0);
  float near = clamp(1.4 - 700.0 * fwidth(place.x) - 700.0 * fwidth(place.z), 0.25, 1.0);
  float a = random(grain), b = random(grain + 57.0), c = random(floor(place.xz * 330.0));
  float rough = near * (1.0 - 0.85 * mud.y);
  vec3 n = normalize(facing + 0.3 * rough * vec3(a - 0.5, 0.0, b - 0.5));
  vec3 color = mix(vec3(0.80, 0.66, 0.45), vec3(0.93, 0.82, 0.62), 0.55 * a * near + 0.25 + 0.2 * c);
  color *= a > 0.965 ? 1.0 - 0.45 * near : 1.0;
  // Mud has lumps of all sizes, and water that stands between them.
  vec3 large = bumps(place.xz * 32.0), small = bumps(place.xz * 95.0 + 9.0), tiny = bumps(place.xz * 260.0 + 4.0);
  vec2 lumps = 0.10 * large.yz + 0.10 * small.yz + 0.07 * near * tiny.yz;
  float pool = smoothstep(0.62, 0.35, 0.6 * large.x + 0.4 * small.x);
  n = normalize(n - mud.x * (1.0 - 0.55 * mud.y * pool) * vec3(lumps.x, 0.0, lumps.y));
  vec3 brown = mix(vec3(0.43, 0.30, 0.19), vec3(0.50, 0.37, 0.25), mud.y) * (0.94 + 0.1 * c * (1.0 - mud.y) + 0.12 * (a - 0.5) * rough);
  brown *= 0.86 + 0.24 * large.x + 0.12 * small.x;
  color = mix(color, brown, mud.x);
  float bare = mud.z * (1.0 - smoothstep(0.0003, 0.0016, place.y));
  color = mix(color, vec3(0.62, 0.52, 0.40), bare);
  float slope = length(facing.xz) / facing.y;
  color = mix(color, steep, 0.85 * limit.y * smoothstep(0.72, 0.98, slope / limit.x));
  // Mud has steep walls, so it gets softer sunlight, and light from the other side that shows their shape.
  float toSun = dot(n, sun);
  float lit = max(0.0, mix(toSun, (toSun + 0.35) / 1.35, mud.x)) * (1.0 - 0.8 * shadow());
  float other = max(0.0, dot(n, normalize(vec3(-sun.x, 0.6, -sun.z))));
  vec3 shade = mix(vec3(0.33, 0.36, 0.43), vec3(0.62, 0.61, 0.62) * (0.76 + 0.24 * n.y) + 0.2 * vec3(1.0, 0.95, 0.88) * other, mud.x);
  color *= shade + mix(vec3(0.92, 0.86, 0.74), vec3(0.62, 0.57, 0.48), mud.x) * lit;
  // Water on top reflects the sky, a window and the sun.
  float wet = mud.y * (1.0 - bare);
  vec3 s = normalize(facing - (0.75 - 0.5 * pool) * vec3(lumps.x, 0.0, lumps.y));
  vec3 back = reflect(-eye, s);
  float edge = 0.04 + 0.7 * pow(1.0 - max(0.0, dot(s, eye)), 4.0);
  vec3 sky = mix(vec3(0.42, 0.44, 0.47), vec3(0.86, 0.92, 1.0), smoothstep(-0.1, 0.9, back.y));
  float window = smoothstep(0.80, 0.985, dot(back, normalize(vec3(0.35, 0.8, -0.55))));
  float glint = pow(max(0.0, dot(back, sun)), 70.0) * (1.0 - shadow());
  color = mix(color, sky, wet * edge * (0.7 + 0.6 * pool)) + wet * ((0.10 + 0.14 * pool) * window * vec3(0.95, 0.98, 1.0) + 0.6 * glint * vec3(1.0, 0.95, 0.85));
  pixel = vec4(min(color, 1.0), 1.0);
}`];

const SOLID = [`${PROJECT}
uniform mat3 turn;
uniform vec3 move;
in vec3 position, normal;
in float cut;
out vec3 facing;
out float inner;
void main() {
  gl_Position = project(turn * position + move);
  facing = turn * normal;
  inner = cut;
}`, `#version 300 es
precision highp float;
uniform vec3 sun, skin, core;
in vec3 facing;
in float inner;
out vec4 pixel;
void main() {
  vec3 n = normalize(facing);
  float lit = 0.56 + 0.56 * max(0.0, dot(n, sun)) + 0.1 * n.y;
  pixel = vec4(min(mix(skin, core, inner) * lit, 1.0), 1.0);
}`];

const unit = (hex) => rgb(hex).map((v) => v / 255);

export class SandSurface {
  /** `spacing` is the width of a column and `rim` the height of the walls, in meters. */
  constructor(view, { columns, rows, spacing, rim }) {
    Object.assign(this, { view, columns, rows, spacing, rim });
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.sand = program(gl, SAND, []);
    this.solid = program(gl, SOLID, ["position", "normal", "cut"]);
    const triangles = new Uint32Array(6 * (columns - 1) * (rows - 1));
    let to = 0;
    for (let j = 0; j + 1 < rows; j++) {
      for (let i = 0; i + 1 < columns; i++) {
        const k = j * columns + i;
        triangles.set([k, k + columns, k + 1, k + 1, k + columns, k + columns + 1], to);
        to += 6;
      }
    }
    this.count = triangles.length;
    this.triangles = gl.createBuffer();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.triangles);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, triangles, gl.STATIC_DRAW);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.NEAREST);
    gl.enable(gl.DEPTH_TEST);
  }

  /**
   * Draws the sand and `items` as for `Solids`. The item `thing`, `{ place, radius, axis, width }`, casts a
   * shadow. `limit` is the steepest angle in degrees, or 0 to leave the color of steep places out. `mud`
   * says how brown and how shiny it is, from 0 to 1.
   */
  draw(heights, items, { thing, limit = 0, mud } = {}) {
    const { view, gl, canvas } = this;
    if (!gl) return this.paint(heights, mud);
    // The box may be tilted, and the sun is not.
    const sun = view.tilt ? [...lean(SUN[0], SUN[1], view.tilt), SUN[2]] : SUN;
    const eye = view.matrix().filter((_, i) => i % 3 === 2);
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    const { at } = this.sand;
    this.look(this.sand);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, this.columns, this.rows, 0, gl.RED, gl.FLOAT, heights);
    gl.uniform1f(at.spacing, this.spacing);
    gl.uniform1f(at.rim, this.rim);
    gl.uniform1f(at.lift, 0);
    gl.uniform3fv(at.sun, sun);
    gl.uniform3fv(at.eye, eye);
    gl.uniform3f(at.mud, ...(mud ?? [0, 0]), Number(!!mud));
    gl.uniform3fv(at.steep, unit(colors.s2));
    gl.uniform2f(at.limit, Math.tan((Math.max(1, limit) * Math.PI) / 180), Number(limit > 0));
    gl.uniform4f(at.thing, ...(thing ? [...thing.place, thing.radius] : [0, 0, 0, 0]));
    gl.uniform4f(at.axle, ...(thing?.axis ? [...thing.axis, thing.width] : [0, 0, 0, 0]));
    for (const slot of [0, 1, 2]) gl.disableVertexAttribArray(slot);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.triangles);
    gl.drawElements(gl.TRIANGLES, this.count, gl.UNSIGNED_INT, 0);

    this.look(this.solid);
    gl.uniform1f(this.solid.at.lift, 0);
    gl.uniform3fv(this.solid.at.sun, sun);
    for (const item of items) this.put(item);
    view.push(-1e3, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }

  /** Starts a program. `look` does not know about the tilt of the view. */
  look(shape) {
    look(this.gl, shape, this.view);
    this.gl.uniformMatrix3fv(shape.at.look, false, this.view.matrix());
  }

  put({ mesh, place, turn = [1, 0, 0, 0], color, core = color }) {
    const { gl } = this;
    const { at } = this.solid;
    if (!mesh.buffer) {
      mesh.buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
      gl.bufferData(gl.ARRAY_BUFFER, mesh.faces, gl.STATIC_DRAW);
    }
    gl.uniformMatrix3fv(at.turn, false, [[1, 0, 0], [0, 1, 0], [0, 0, 1]].flatMap((axis) => rotate(turn, axis)));
    gl.uniform3fv(at.move, place);
    gl.uniform3fv(at.skin, unit(color));
    gl.uniform3fv(at.core, unit(core));
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
    [[3, 0], [3, 12], [1, 24]].forEach(([size, start], slot) => {
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 28, start);
    });
    gl.drawArrays(gl.TRIANGLES, 0, mesh.faces.length / 7);
  }

  /** Without WebGL: larger squares, sorted by the view. */
  paint(heights, [brown] = [0]) {
    const [dark, light] = [mix("#8a6f48", "#4a3423", brown), mix("#f3dcae", "#94704f", brown)];
    const { view, columns, rows, spacing } = this;
    const step = 4;
    const corner = (i, j) => [i * spacing, heights[j * columns + i], j * spacing];
    for (let j = 0; j + step < rows; j += step) {
      for (let i = 0; i + step < columns; i += step) {
        const points = [corner(i, j), corner(i, j + step), corner(i + step, j + step), corner(i + step, j)];
        const bright = 0.5 + 12 * (points[2][1] - points[0][1]);
        view.polygon(points, { fill: mix(dark, light, Math.max(0, Math.min(1, bright))) });
      }
    }
  }

  /** Where the pointer meets the sand, as x and z, or null beside it. */
  under(event, heights) {
    const { columns, rows, spacing } = this;
    const { origin, direction } = this.view.ray(event);
    if (direction[1] >= 0) return null;
    const high = heights.reduce((a, b) => Math.max(a, b), 0);
    const step = (0.4 * spacing) / Math.hypot(...direction);
    for (let t = (high - origin[1]) / direction[1]; ; t += step) {
      const [x, y, z] = origin.map((v, k) => v + t * direction[k]);
      if (y < 0) return null;
      const [i, j] = [Math.floor(x / spacing), Math.floor(z / spacing)];
      if (i >= 0 && j >= 0 && i < columns && j < rows && y <= heights[j * columns + i]) return [x, z];
    }
  }
}
