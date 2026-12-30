// A scene in three passes on the graphics card: the buffers, the lines from them, and the picture.
//
// The second pass has the same formulas as algorithms::rendering::edge_shader, and `compare` checks it.

import { LIGHT, colors, rgb } from "./view.js";
import { PROJECT, look, program } from "./surface.js";

const HEAD = `#version 300 es
precision highp float;
precision highp sampler2D;`;
const WHOLE = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;

const BUFFERS = [`${PROJECT}
in vec3 position, normal;
in float kind;
out vec3 world, facing;
flat out int what;
void main() {
  gl_Position = project(position);
  world = position;
  facing = normal;
  what = int(kind + 0.5);
}`, `${HEAD}
uniform mat3 look;
uniform vec3 light, tiles[2];
uniform vec4 balls[6];  // about the shape of the things, for their shadows
in vec3 world, facing;
flat in int what;
layout(location = 0) out vec4 color;
layout(location = 1) out vec4 nearness;
layout(location = 2) out vec4 direction;

vec3 paint(vec3 p, vec3 normal) {
  if (what == 0) return tiles[(int(floor(p.x / 0.5) + floor(p.z / 0.5)) & 1)];
  if (what == 1) {
    vec3 eye = vec3(p.xy, abs(p.z + 0.1)) - vec3(0.9, 1.05, 0.3);
    if (length(eye) < 0.06) return vec3(0.1);
    return p.x > 1.04 ? vec3(0.93, 0.45, 0.13) : vec3(0.98, 0.79, 0.2);
  }
  if (what == 2) {
    vec3 d = abs(p - vec3(-1.0, -0.32, 0.98));
    return min(d.x, d.z) < 0.05 ? vec3(0.95, 0.93, 0.85) : vec3(0.3, 0.62, 0.55);
  }
  return vec3(0.85, 0.32, 0.38);
}
float lit(vec3 p, vec3 normal) {
  float open = 1.0;
  for (int i = 0; i < 6; i++) {
    vec3 way = balls[i].xyz - p;
    if (what == 0 && dot(way, light) > 0.0) open = min(open, smoothstep(0.85, 1.05, length(cross(way, light)) / balls[i].w));
  }
  return (0.5 + 0.5 * dot(normal, light)) * (0.45 + 0.55 * open);
}
void main() {
  vec3 normal = normalize(facing);
  color = vec4(paint(world, normal), lit(world, normal));
  // One divided by the distance, in three bytes.
  float n = round(clamp(0.5 * gl_FragCoord.w, 0.0, 1.0) * 16777215.0);
  nearness = vec4(floor(n / 65536.0), floor(mod(n, 65536.0) / 256.0), mod(n, 256.0), 255.0) / 255.0;
  direction = vec4((look * normal * 127.0 + 128.0) / 255.0, 1.0);
}`];

const LINES = [WHOLE, `${HEAD}
uniform sampler2D color, nearness, normals;
uniform bool sobel, bends;
uniform int reach;
uniform vec3 limits;
out vec4 lines;

ivec2 place(int i) {
  ivec2 p = ivec2(gl_FragCoord.xy) + reach * ivec2(i % 3 - 1, i / 3 - 1);
  return clamp(p, ivec2(0), textureSize(color, 0) - 1);
}
float change(vec3 v[9]) {
  vec3 across, down;
  if (sobel) {
    across = 0.25 * (v[2] + 2.0 * v[5] + v[8] - v[0] - 2.0 * v[3] - v[6]);
    down = 0.25 * (v[6] + 2.0 * v[7] + v[8] - v[0] - 2.0 * v[1] - v[2]);
  } else {
    across = sqrt(0.5) * (v[8] - v[4]);
    down = sqrt(0.5) * (v[5] - v[7]);
  }
  return length(vec2(length(across), length(down)));
}
float bend(vec3 v[9]) {
  return length(vec2(v[3].x + v[5].x - 2.0 * v[4].x, v[1].x + v[7].x - 2.0 * v[4].x));
}
void main() {
  vec3 c[9], d[9], n[9];
  float largest = 1e-6;
  for (int i = 0; i < 9; i++) {
    ivec2 p = place(i);
    c[i] = texelFetch(color, p, 0).rgb;
    d[i] = vec3(dot(round(255.0 * texelFetch(nearness, p, 0).rgb), vec3(65536.0, 256.0, 1.0)) / 16777215.0, 0.0, 0.0);
    n[i] = (255.0 * texelFetch(normals, p, 0).rgb - 128.0) / 127.0;
    largest = max(largest, d[i].x);
  }
  vec3 changes = vec3(change(c), (bends ? bend(d) : change(d)) / largest, change(n));
  lines = vec4(smoothstep(limits, 1.5 * limits, changes), 1.0);
}`];

const PICTURE = [WHOLE, `${HEAD}
uniform sampler2D color, nearness, normals, lines;
uniform int show;  // 0 a drawing, 1 only the lines, 2 to 4 one of the buffers
uniform bool cartoon;
uniform vec3 used, tones[3], ink, stage, far, close;
out vec4 pixel;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec4 paint = texelFetch(color, p, 0);
  vec3 line = texelFetch(lines, p, 0).rgb;
  float n = dot(texelFetch(nearness, p, 0).rgb, vec3(0.99609375, 0.00390625, 0.0));
  float there = step(1e-3, n);
  if (show == 0) {
    float light = paint.a;
    if (cartoon) light = light > 0.78 ? 1.0 : light > 0.45 ? 0.8 : 0.58;
    else light = 0.4 + 0.65 * light;
    line *= used;
    float strongest = max(line.r, max(line.g, line.b));
    pixel = vec4(mix(paint.rgb * light, ink, strongest), max(there, strongest));
  } else if (show == 1) {
    line *= used;
    // If several buffers find a line, distance wins against normals, and normals against color.
    vec3 tone = mix(mix(tones[0], tones[2], line.b), tones[1], line.g);
    pixel = vec4(tone, max(line.r, max(line.g, line.b)));
  } else {
    vec3 seen = show == 2 ? paint.rgb : show == 3 ? mix(far, close, clamp((n - 0.36) / 0.26, 0.0, 1.0)) : texelFetch(normals, p, 0).rgb;
    float strength = line[show - 2];
    pixel = vec4(mix(mix(stage, seen, 0.8), tones[show - 2], strength), max(there, strength));
  }
  pixel.rgb *= pixel.a;
}`];

const unit = (hex) => rgb(hex).map((v) => v / 255);
const dark = (hex) => unit(hex).reduce((sum, v) => sum + v, 0);

export class EdgePainter {
  /** `view` tells from where to look, and `corners` come from `edgeScene`. */
  constructor(view, corners) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: false, alpha: true });
    if (!gl) throw new Error("this browser has no WebGL 2, which this demo needs");
    this.gl = gl;
    this.first = program(gl, BUFFERS, ["position", "normal", "kind"]);
    this.second = program(gl, LINES, []);
    this.third = program(gl, PICTURE, []);
    this.count = corners.length / 7;
    this.scene = gl.createVertexArray();
    gl.bindVertexArray(this.scene);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, corners, gl.STATIC_DRAW);
    [[3, 0], [3, 12], [1, 24]].forEach(([size, offset], slot) => {
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 28, offset);
    });
    this.nothing = gl.createVertexArray();
    // Color, nearness, normals and lines.
    this.textures = [0, 1, 2, 3].map((slot) => {
      const texture = gl.createTexture();
      gl.activeTexture(gl.TEXTURE0 + slot);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.NEAREST);
      return texture;
    });
    this.depth = gl.createRenderbuffer();
    this.buffers = gl.createFramebuffer();
    this.result = gl.createFramebuffer();
  }

  resize(width, height) {
    const { gl, canvas } = this;
    if (canvas.width === width && canvas.height === height && this.ready) return;
    this.ready = true;
    [canvas.width, canvas.height] = [width, height];
    this.textures.forEach((texture, slot) => {
      gl.activeTexture(gl.TEXTURE0 + slot);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    });
    gl.bindRenderbuffer(gl.RENDERBUFFER, this.depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, width, height);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.buffers);
    const slots = [0, 1, 2].map((i) => gl.COLOR_ATTACHMENT0 + i);
    slots.forEach((slot, i) => gl.framebufferTexture2D(gl.FRAMEBUFFER, slot, gl.TEXTURE_2D, this.textures[i], 0));
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, this.depth);
    gl.drawBuffers(slots);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.result);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.textures[3], 0);
  }

  /** The first two passes, with `detail` pixels of the buffers per pixel of the page. */
  render({ operator, reach, limits, bends, detail }) {
    const { gl, view, first, second } = this;
    if (!gl) return;
    this.resize(Math.round(view.width * detail), Math.round(view.height * detail));
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.buffers);
    gl.clearBufferfv(gl.COLOR, 0, [...unit(colors.stage), 1]);
    gl.clearBufferfv(gl.COLOR, 1, [0, 0, 0, 1]);
    gl.clearBufferfv(gl.COLOR, 2, [128 / 255, 128 / 255, 128 / 255, 1]);
    gl.clearBufferfv(gl.DEPTH, 0, [1]);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.CULL_FACE);
    look(gl, first, view);
    gl.uniform1f(first.at.lift, 0);
    gl.uniform3fv(first.at.light, LIGHT);
    gl.uniform3fv(first.at["tiles[0]"], [0.62, 0.74, 0.88, 0.8, 0.87, 0.95]);
    gl.uniform4fv(first.at["balls[0]"], [-0.1, -0.05, -0.1, 0.62, -0.75, 0.08, -0.1, 0.34, 0.68, 0.92, -0.1, 0.4, 0.42, 0.02, -0.1, 0.42, -1, -0.32, 0.98, 0.36, 0.75, -0.55, 1.1, 0.42]);
    gl.bindVertexArray(this.scene);
    gl.drawArrays(gl.TRIANGLES, 0, this.count);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);

    gl.bindFramebuffer(gl.FRAMEBUFFER, this.result);
    this.start(second);
    gl.uniform1i(second.at.sobel, operator === "sobel" ? 1 : 0);
    gl.uniform1i(second.at.bends, bends ? 1 : 0);
    gl.uniform1i(second.at.reach, reach);
    gl.uniform3fv(second.at.limits, limits);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  start({ program, at }) {
    const { gl } = this;
    gl.useProgram(program);
    ["color", "nearness", "normals", "lines"].forEach((name, slot) => at[name] && gl.uniform1i(at[name], slot));
    gl.bindVertexArray(this.nothing);
  }

  /** The third pass. The picture is in `canvas` until the end of the frame. */
  show(what, { used = [1, 1, 1], cartoon = true } = {}) {
    const { gl, third } = this;
    if (!gl) return;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.start(third);
    gl.uniform1i(third.at.show, what);
    gl.uniform1i(third.at.cartoon, cartoon ? 1 : 0);
    gl.uniform3fv(third.at.used, used);
    gl.uniform3fv(third.at["tones[0]"], [colors.s1, colors.s2, colors.s3].flatMap(unit));
    gl.uniform3fv(third.at.ink, unit(dark(colors.ink) < dark(colors.stage) ? colors.ink : colors.stage));
    gl.uniform3fv(third.at.stage, unit(colors.stage));
    gl.uniform3fv(third.at.far, unit(colors["seq-0"]));
    gl.uniform3fv(third.at.close, unit(colors["seq-1"]));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  /** The part of the pixels where the shader and an `EdgeFilter` of Rust do not agree. */
  compare(filter) {
    const { gl, canvas: { width, height } } = this;
    const read = (buffer, slot = 0) => {
      const bytes = new Uint8Array(4 * width * height);
      gl.bindFramebuffer(gl.FRAMEBUFFER, buffer);
      gl.readBuffer(gl.COLOR_ATTACHMENT0 + slot);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
      return bytes;
    };
    const lines = filter.lines(width, read(this.buffers, 0), read(this.buffers, 1), read(this.buffers, 2));
    const drawn = read(this.result);
    let [wrong, inked] = [0, 0];
    for (let i = 0; i < width * height; i++) {
      const off = [0, 1, 2].some((k) => Math.abs(lines[3 * i + k] - drawn[4 * i + k]) > 3);
      wrong += off;
      inked += lines[3 * i] + lines[3 * i + 1] + lines[3 * i + 2] > 0;
    }
    return { wrong: wrong / (width * height), inked: inked / (width * height) };
  }
}
