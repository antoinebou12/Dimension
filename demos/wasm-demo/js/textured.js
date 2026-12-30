// Triangles with a picture on them, which can unfold to the flat map of the picture. Drawn with WebGL
// below the lines and labels of a `View`.

import { LIGHT, colors, mix, rgb } from "./view.js";
import { cross, normalize, sub } from "./math.js";
import { look, program } from "./surface.js";

const PLACE = `#version 300 es
precision highp float;
uniform mat3 look;
uniform vec3 middle, frame;
uniform vec2 side;    // size of the flat map
uniform float flatness, lift;
// The flat map looks at the reader, whichever way the model is turned.
vec3 unfold(vec3 p, vec2 uv) {
  return mix(look * (p - middle), vec3((uv - 0.5) * vec2(side.x, -side.y), 0.0), flatness);
}
vec4 project(vec3 v) {
  float k = max(1.0 - v.z / frame.z, 0.05);
  return vec4(v.xy * frame.xy, 1.0339 * k - 0.1017 - lift * k, k);
}`;
const SKIN = [`${PLACE}
in vec3 position;
in vec2 uv;
in vec4 tint;
out vec3 place;
out vec2 at;
out vec4 color;
void main() {
  place = unfold(position, uv);
  gl_Position = project(place);
  at = uv;
  color = tint;
}`, `#version 300 es
precision highp float;
uniform sampler2D picture;
uniform vec3 light;
uniform float flatness, shine;
in vec3 place;
in vec2 at;
in vec4 color;
out vec4 pixel;
void main() {
  vec4 own = texture(picture, at);
  if (own.a < 0.02) discard;
  vec3 c = mix(own.rgb / own.a, color.rgb, color.a);
  float lit = dot(normalize(cross(dFdx(place), dFdy(place))), light) * (1.0 - flatness) * shine;
  c = lit > 0.0 ? mix(c, vec3(1.0), 0.14 * lit) : mix(c, vec3(0.0), -0.32 * lit);
  pixel = vec4(c * own.a, own.a);
}`];
const LINE = [`${PLACE}
uniform vec2 size;
uniform float width;
in vec3 from, to;
in vec4 ends;  // both places in the picture
in vec2 corner;
void main() {
  vec4 a = project(unfold(from, ends.xy)), b = project(unfold(to, ends.zw));
  vec2 along = (b.xy / b.w - a.xy / a.w) * size;
  float d = length(along);
  along = d > 0.0 ? along / d : vec2(1.0, 0.0);
  gl_Position = corner.x < 0.5 ? a : b;
  vec2 shift = vec2(-along.y, along.x) * corner.y + along * (2.0 * corner.x - 1.0);
  gl_Position.xy += shift * width / size * gl_Position.w;
}`, `#version 300 es
precision mediump float;
uniform vec4 color;
out vec4 pixel;
void main() { pixel = vec4(color.rgb * color.a, color.a); }`];

const CORNERS = [[0, -1], [1, -1], [1, 1], [0, -1], [1, 1], [0, 1]];

export class Textured {
  constructor() {
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.skin = program(gl, SKIN, ["position", "uv", "tint"]);
    this.line = program(gl, LINE, ["from", "to", "ends", "corner"]);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** A new layer of triangles. `set` its corners first. */
  layer() {
    return new Layer(this.gl);
  }

  /**
   * Draws layers into a view. Each is `{ layer, lift, shine, lines, color, width }`, where `lines` is a
   * layer made with `edges`. `flatness` goes from 0 for the model to 1 for the map.
   */
  draw(view, parts, { flatness = 0, side = [2, 2] } = {}) {
    const { gl, canvas } = this;
    if (!gl) return this.paint(view, parts);
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    for (const one of [this.skin, this.line]) {
      look(gl, one, view);
      gl.uniform1f(one.at.flatness, flatness);
      gl.uniform2f(one.at.side, ...side);
    }
    for (const { layer, lift = 0, shine = 1, color, width = 1.5, alpha = 1 } of parts) {
      const { at } = layer.wide ? this.line : this.skin;
      gl.useProgram((layer.wide ? this.line : this.skin).program);
      gl.uniform1f(at.lift, lift);
      if (layer.wide) {
        gl.uniform2f(at.size, canvas.width, canvas.height);
        gl.uniform1f(at.width, (width * canvas.width) / view.width);
        gl.uniform4f(at.color, ...rgb(color).map((v) => v / 255), alpha);
      } else {
        gl.uniform3fv(at.light, inView(view, LIGHT));
        gl.uniform1f(at.shine, shine);
        gl.bindTexture(gl.TEXTURE_2D, layer.texture);
      }
      gl.bindVertexArray(layer.array);
      gl.drawArrays(gl.TRIANGLES, 0, layer.count);
      gl.bindVertexArray(null);
    }
    // Above the floor of the view and below everything else.
    view.push(-1e3, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }

  /** Without WebGL, the view draws the triangles in their own colors, without the picture. */
  paint(view, parts) {
    for (const { layer } of parts) {
      if (layer.wide || !layer.corners) continue;
      layer.corners.forEach((t, i) => {
        const color = layer.tones?.[i] ?? colors.shape;
        const normal = normalize(cross(sub(t[1], t[0]), sub(t[2], t[0])));
        view.polygon(t, { fill: view.shade(color, normal), cull: true });
      });
    }
  }
}

function inView(view, v) {
  return sub(view.toView([0, 1, 2].map((k) => view.target[k] + v[k])), [0, 0, 0]);
}

class Layer {
  constructor(gl) {
    this.gl = gl;
    this.count = 0;
    if (!gl) return;
    this.array = gl.createVertexArray();
    this.buffers = {};
    this.texture = gl.createTexture();
    this.picture(null);
  }

  /** Takes three numbers for each place, two for each texture coordinate, and three corners for each triangle. */
  set(positions, uvs, triangles) {
    const { gl } = this;
    this.count = triangles.length;
    if (!gl) {
      const at = (v) => [0, 1, 2].map((k) => positions[3 * v + k]);
      this.corners = Array.from({ length: triangles.length / 3 }, (_, t) => [0, 1, 2].map((k) => at(triangles[3 * t + k])));
      return;
    }
    const [places, flat] = [new Float32Array(3 * this.count), new Float32Array(2 * this.count)];
    triangles.forEach((v, i) => {
      for (let k = 0; k < 3; k++) places[3 * i + k] = positions[3 * v + k];
      flat[2 * i] = uvs[2 * v];
      flat[2 * i + 1] = uvs[2 * v + 1];
    });
    this.send("position", 0, 3, places);
    this.send("uv", 1, 2, flat);
    this.tint(() => null);
  }

  /** Colors triangles. `colorOf(t)` returns a color or null, and `strength` how much it hides the picture. */
  tint(colorOf, strength = 1) {
    const count = this.count / 3;
    const tones = Array.from({ length: count }, (_, t) => colorOf(t));
    this.tones = tones;
    if (!this.gl) return;
    const bytes = new Float32Array(12 * count);
    tones.forEach((tone, t) => {
      if (!tone) return;
      const color = [...rgb(tone).map((v) => v / 255), strength];
      for (let k = 0; k < 3; k++) bytes.set(color, 12 * t + 4 * k);
    });
    this.send("tint", 2, 4, bytes);
  }

  /** Lines between pairs of corners, instead of triangles. */
  edges(positions, uvs, pairs) {
    this.wide = true;
    const { gl } = this;
    this.count = 3 * pairs.length;
    if (!gl) return;
    const all = new Float32Array((12 * 6 * pairs.length) / 2);
    let at = 0;
    for (let i = 0; i < pairs.length; i += 2) {
      const [a, b] = [pairs[i], pairs[i + 1]];
      const own = [...positions.subarray(3 * a, 3 * a + 3), ...positions.subarray(3 * b, 3 * b + 3), ...uvs.subarray(2 * a, 2 * a + 2), ...uvs.subarray(2 * b, 2 * b + 2)];
      for (const corner of CORNERS) {
        all.set(own, at);
        all.set(corner, at + 10);
        at += 12;
      }
    }
    gl.bindVertexArray(this.array);
    this.buffers.line ??= gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers.line);
    gl.bufferData(gl.ARRAY_BUFFER, all, gl.STATIC_DRAW);
    for (const [slot, size, offset] of [[0, 3, 0], [1, 3, 12], [2, 4, 24], [3, 2, 40]]) {
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 48, offset);
    }
    gl.bindVertexArray(null);
  }

  send(name, slot, size, data) {
    const { gl } = this;
    gl.bindVertexArray(this.array);
    this.buffers[name] ??= gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[name]);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(slot);
    gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(null);
  }

  /** Sets the picture from a canvas. It repeats in both directions. */
  picture(canvas, { sharp = false } = {}) {
    const { gl } = this;
    if (!gl) return;
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    if (canvas) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, sharp ? gl.NEAREST : gl.LINEAR);
  }
}

/** A checkerboard with names on its fields, so that one sees where each part of it goes. */
export function checker(cells = 8, size = 1024) {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [size, size];
  const c = canvas.getContext("2d");
  const step = size / cells;
  c.font = `600 ${0.36 * step}px system-ui, sans-serif`;
  [c.textAlign, c.textBaseline] = ["center", "middle"];
  for (let y = 0; y < cells; y++) {
    for (let x = 0; x < cells; x++) {
      const [u, v] = [x / (cells - 1), y / (cells - 1)];
      const strong = mix(mix("#2a78d6", "#1a936f", v), mix("#e2572b", "#8a4fc9", v), u);
      const [back, front] = (x + y) % 2 ? [mix(strong, "#ffffff", 0.82), strong] : [strong, "#ffffff"];
      c.fillStyle = back;
      c.fillRect(x * step, y * step, step, step);
      c.fillStyle = front;
      c.fillText(`${"ABCDEFGHIJKLMNOP"[y]}${x + 1}`, (x + 0.5) * step, (y + 0.53) * step);
    }
  }
  return canvas;
}

/** A color of its own for each chart. */
export function tone(i) {
  const hue = (i * 137.508 + 210) % 360;
  const light = 0.56 + 0.08 * ((i % 3) - 1);
  const part = (n) => {
    const k = (n + hue / 30) % 12;
    const v = light - 0.62 * Math.min(light, 1 - light) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(255 * v).toString(16).padStart(2, "0");
  };
  return `#${part(0)}${part(8)}${part(4)}`;
}
