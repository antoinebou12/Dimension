// The room of the page about decals, drawn with WebGL below the lines and labels of a `View`.
//
// The functions `ramp` and `strength` and the way into the box are the same as in
// algorithms::rendering::decals. For a projected decal, the shader of the room runs them for every
// pixel. For a clipped one, Rust has already moved the corners into the box.

import { LIGHT, colors, mix, rgb } from "./view.js";
import { PROJECT, look, program } from "./surface.js";

/** So many decals fit into the shader. */
export const MOST = 24;
const SIDE = 256;

const LIT = `#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform vec3 light, corner;
uniform vec4 balls[4];  // about the shape of the duck, for its shadow
uniform sampler2DArray pictures;
out vec4 pixel;

float ramp(float value, float width) {
  if (value >= width) return 1.0;
  float t = max(value / width, 0.0);
  return t * t * (3.0 - 2.0 * t);
}
// fade: half of the depth, the cosines of the angles where it starts and ends, and the soft ends.
float strength(float height, vec3 normal, vec3 away, vec4 fade) {
  float facing = dot(normal, away) * fade.x;
  if (facing <= fade.z) return 0.0;
  return ramp(facing - fade.z, fade.y - fade.z) * ramp(1.0 - abs(height), fade.w);
}
// 1 on the floor and the walls, and 0 on the duck.
float room(vec3 p) {
  vec3 d = abs(p - corner);
  return step(min(d.x, min(d.y, d.z)), 0.03);
}
// Light on a color that is multiplied by its opacity.
vec3 shade(vec3 color, float alpha, vec3 p, vec3 normal) {
  float lit = dot(normal, light);
  color = lit > 0.0 ? mix(color, vec3(alpha), 0.16 * lit) : mix(color, vec3(0.0), -0.45 * lit);
  float open = 1.0, near = 1.0;
  for (int i = 0; i < 4; i++) {
    vec3 way = balls[i].xyz - p;
    float far = length(way), side = length(cross(way, light));
    if (dot(way, light) > 0.0) open = min(open, smoothstep(0.7, 1.3, side / balls[i].w));
    near *= 1.0 - max(dot(normal, way) / far, 0.0) * min(balls[i].w * balls[i].w / (far * far), 1.0);
  }
  return color * mix(1.0, (0.68 + 0.32 * open) * (0.55 + 0.45 * near), room(p));
}`;

const ROOM = [`${PROJECT}
in vec3 position, normal;
out vec3 world, facing;
void main() {
  gl_Position = project(position);
  world = position;
  facing = normal;
}`, `${LIT}
const int MOST = ${MOST};
uniform int count;
uniform vec3 center[MOST], right[MOST], up[MOST], away[MOST];
uniform vec4 fade[MOST];
uniform float layer[MOST];
uniform vec3 wall, ground;
in vec3 world, facing;

float gap(float t, float width) {
  float d = abs(fract(t) - 0.5), soft = fwidth(t);
  return 1.0 - smoothstep(width - soft, width + soft, 0.5 - d);
}
vec3 plain(vec3 p, vec3 normal) {
  if (room(p) > 0.5) {
    if (normal.y > 0.5) return ground * (1.0 - 0.1 * max(gap(p.x / 0.5, 0.012), gap(p.z / 0.5, 0.012)));
    float row = (p.y - corner.y) / 0.24, along = (abs(normal.x) > 0.5 ? p.z : p.x) / 0.62;
    float joint = max(gap(row, 0.05), gap(along + 0.5 * mod(floor(row), 2.0), 0.02));
    return wall * (1.0 - 0.1 * joint);
  }
  vec3 color = mix(vec3(0.98, 0.79, 0.2), vec3(0.93, 0.45, 0.13), smoothstep(1.03, 1.05, p.x));
  vec3 eye = vec3(p.xy, abs(p.z)) - vec3(0.9, 1.05, 0.3);
  return mix(vec3(0.1), color, smoothstep(0.055, 0.065, length(eye)));
}
void main() {
  vec3 normal = normalize(facing);
  vec3 color = plain(world, normal);
  // How fast the point changes from pixel to pixel, to pick a sharp or a blurry copy of the picture.
  vec3 dx = dFdx(world), dy = dFdy(world);
  for (int i = 0; i < count; i++) {
    vec3 way = world - center[i];
    vec3 place = vec3(dot(way, right[i]), dot(way, up[i]), dot(way, away[i]));
    if (any(greaterThan(abs(place), vec3(1.0)))) continue;
    float left = strength(place.z, normal, away[i], fade[i]);
    if (left <= 0.0) continue;
    vec2 u = 0.5 * vec2(dot(dx, right[i]), dot(dx, up[i])), v = 0.5 * vec2(dot(dy, right[i]), dot(dy, up[i]));
    vec4 picture = left * textureGrad(pictures, vec3(0.5 + 0.5 * place.xy, layer[i]), u, v);
    color = picture.rgb + color * (1.0 - picture.a);
  }
  pixel = vec4(shade(color, 1.0, world, normal), 1.0);
}`];

const PATCH = [`${PROJECT}
in vec3 position, normal, inside;
out vec3 world, facing, place, side;
void main() {
  gl_Position = project(position);
  world = position;
  facing = normal;
  place = inside;
  side = vec3(gl_VertexID % 3 == 0, gl_VertexID % 3 == 1, gl_VertexID % 3 == 2);
}`, `${LIT}
uniform vec3 axis, line;
uniform vec4 fading;
uniform float slot, lines;
in vec3 world, facing, place, side;
void main() {
  vec3 normal = normalize(facing);
  float left = strength(place.z, normal, axis, fading);
  vec4 picture = left * texture(pictures, vec3(0.5 + 0.5 * place.xy, slot));
  pixel = vec4(shade(picture.rgb, picture.a, world, normal), picture.a);
  vec3 soft = fwidth(side);
  vec3 near = smoothstep(0.2 * soft, 1.1 * soft, side);
  float edge = lines * (1.0 - min(near.x, min(near.y, near.z)));
  pixel = mix(pixel, vec4(line, 1.0), 0.6 * edge);
}`];

const unit = (hex) => rgb(hex).map((v) => v / 255);

export class DecalPainter {
  /** `room` is a `DecalRoom`, and `pictures(side)` gives the pixels of all pictures. */
  constructor(view, room, pictures) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) throw new Error("this browser has no WebGL 2, which this demo needs");
    this.room = program(gl, ROOM, ["position", "normal"]);
    this.patch = program(gl, PATCH, ["position", "normal", "inside"]);
    this.corners = this.fill(gl.ARRAY_BUFFER, room.vertices());
    const triangles = room.triangles();
    this.triangles = this.fill(gl.ELEMENT_ARRAY_BUFFER, triangles);
    this.count = triangles.length;

    const pixels = pictures(SIDE);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture());
    gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA8, SIDE, SIDE, pixels.length / (4 * SIDE * SIDE), 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D_ARRAY, side, gl.CLAMP_TO_EDGE);
    const sharp = gl.getExtension("EXT_texture_filter_anisotropic");
    if (sharp) gl.texParameterf(gl.TEXTURE_2D_ARRAY, sharp.TEXTURE_MAX_ANISOTROPY_EXT, 8);

    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.CULL_FACE);
    gl.depthFunc(gl.LEQUAL);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  fill(kind, data) {
    const { gl } = this;
    const buffer = gl.createBuffer();
    gl.bindBuffer(kind, buffer);
    gl.bufferData(kind, data, gl.STATIC_DRAW);
    return buffer;
  }

  /** Copies the pieces of a `DecalPatch` to the graphics card. Free them with `drop`. */
  upload(patch) {
    const [corners, triangles] = [patch.corners(), patch.triangles()];
    // Three corners of its own for every triangle, so that the shader can find its sides.
    const flat = new Float32Array(9 * triangles.length);
    triangles.forEach((corner, i) => flat.set(corners.subarray(9 * corner, 9 * corner + 9), 9 * i));
    return { buffer: this.fill(this.gl.ARRAY_BUFFER, flat), count: triangles.length };
  }

  drop(piece) {
    if (piece) this.gl?.deleteBuffer(piece.buffer);
  }

  inputs(buffer, count) {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    for (let slot = 0; slot < 3; slot++) {
      if (slot >= count) {
        gl.disableVertexAttribArray(slot);
        continue;
      }
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 12 * count, 12 * slot);
    }
  }

  start(one) {
    const { gl, view } = this;
    look(gl, one, view);
    gl.uniform1f(one.at.lift, 0);
    gl.uniform3fv(one.at.light, LIGHT);
    gl.uniform3f(one.at.corner, -1.95, -0.62, -1.25);
    gl.uniform4fv(one.at["balls[0]"], [-0.1, -0.05, 0, 0.66, -0.75, 0.08, 0, 0.36, 0.68, 0.92, 0, 0.42, 0.42, 0.02, 0, 0.45]);
  }

  /**
   * Draws the room. Each decal has the `numbers` of its `DecalBox` and the number of its `picture`.
   * One with a `piece` from `upload` is drawn as a mesh, the others by the shader of the room.
   */
  draw(decals, { lines = false } = {}) {
    const { gl, canvas, view, room, patch } = this;
    if (!gl) return;
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    this.start(room);
    const shone = decals.filter((d) => !d.piece).slice(-MOST);
    gl.uniform1i(room.at.count, shone.length);
    if (shone.length) {
      const part = (from, size) => shone.flatMap(({ numbers }) => [...numbers.subarray(from, from + size)]);
      ["center", "right", "up", "away"].forEach((name, i) => gl.uniform3fv(room.at[`${name}[0]`], part(3 * i, 3)));
      gl.uniform4fv(room.at["fade[0]"], part(12, 4));
      gl.uniform1fv(room.at["layer[0]"], shone.map((d) => d.picture));
    }
    gl.uniform3fv(room.at.wall, unit(mix(colors.shape, colors.s1, 0.2)));
    gl.uniform3fv(room.at.ground, unit(mix(colors.shape, colors.s2, 0.3)));
    this.inputs(this.corners, 2);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.triangles);
    gl.drawElements(gl.TRIANGLES, this.count, gl.UNSIGNED_INT, 0);

    this.start(patch);
    gl.uniform1f(patch.at.lines, lines ? 1 : 0);
    gl.uniform3fv(patch.at.line, unit(colors.ink));
    gl.enable(gl.BLEND);
    for (const { numbers, picture, piece } of decals) {
      if (!piece?.count) continue;
      gl.uniform3fv(patch.at.axis, numbers.subarray(9, 12));
      gl.uniform4fv(patch.at.fading, numbers.subarray(12, 16));
      gl.uniform1f(patch.at.slot, picture);
      this.inputs(piece.buffer, 3);
      gl.drawArrays(gl.TRIANGLES, 0, piece.count);
    }
    gl.disable(gl.BLEND);
    view.push(-1e3, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }
}
