// Thousands of small spheres in a glass tank, with one light and real shadows. Each sphere is one point
// for WebGL, and the shader makes it round. Water is see-through: only its nearest spheres are drawn.

import { colors, fade, mix } from "./view.js";
import { PROJECT, program } from "./surface.js";
import { FROM_SUN, LitScene, MAP, SHADED, unit } from "./lit-scene.js";

const KINDS = 8;

const GRAIN = [`${PROJECT}
uniform vec3 palette[${KINDS}];
uniform vec3 low, high;
uniform vec2 range;   // values for the colors low and high, or twice the same for the palette
uniform vec2 pixels;  // of one meter, and of the widest point
uniform float cut, wet;
in vec3 place;
in float kind, value, radius;
flat out vec3 color, middleOf;
flat out vec2 size;   // radius, and w of the middle
void main() {
  bool water = kind == 4.0;
  float r = water && wet > 0.0 ? 1.25 * radius : radius;
  gl_Position = project(place);
  if (place.z > cut || (wet >= 0.0 && water != (wet > 0.0))) gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
  gl_PointSize = min(2.0 * r * pixels.x / gl_Position.w, pixels.y);
  float dice = fract(float(gl_VertexID) * 0.618034);
  bool ball = kind > 4.5;
  color = range.x == range.y || ball ? palette[int(kind)] * (ball ? 1.0 : 0.86 + 0.26 * dice)
    : mix(low, high, clamp((value - range.x) / (range.y - range.x), 0.0, 1.0));
  middleOf = place;
  size = vec2(r, gl_Position.w);
}`, `#version 300 es
precision highp float;
uniform mat3 look;
uniform vec3 frame, sun;
uniform float wet;
flat in vec3 color, middleOf;
flat in vec2 size;
out vec4 pixel;
${SHADED}
void main() {
  vec2 p = vec2(2.0, -2.0) * gl_PointCoord + vec2(-1.0, 1.0);
  float far = dot(p, p);
  if (far > 1.0) discard;
  vec3 n = vec3(p, sqrt(1.0 - far));
  float k = size.y - size.x * n.z / frame.z;
  gl_FragDepth = 0.5 + 0.5 * (1.0339 - 0.1017 / k);
  n = n * look;
  vec3 at = middleOf + size.x * n;
  if (wet > 0.0) n = normalize(mix(n, vec3(0.0, 1.0, 0.0), 0.72));
  float light = lightAt(at);
  float lit = max(0.0, dot(n, sun)) * light;
  vec3 shade = color * (vec3(0.42, 0.45, 0.5) + 0.14 * n.y + vec3(0.72, 0.69, 0.62) * lit);
  float shine = pow(max(0.0, dot(n, normalize(sun + vec3(0.0, 0.0, 1.0) * look))), wet > 0.0 ? 60.0 : 24.0) * light;
  shade += (size.x > 0.03 || wet > 0.0 ? 0.3 : 0.04) * shine;
  pixel = vec4(min(shade, 1.0), 1.0) * (wet > 0.0 ? 0.62 : 1.0);
}`];

const DARK = [`#version 300 es
precision highp float;
${FROM_SUN}
uniform float cut;
in vec3 place;
in float kind, value, radius;
void main() {
  gl_Position = fromSun(place);
  // Water lets most of the light through.
  if (place.z > cut || kind == 4.0) gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
  gl_PointSize = radius / reach * ${MAP}.0;
}`, `#version 300 es
precision mediump float;
void main() { if (length(gl_PointCoord - 0.5) > 0.5) discard; }`];

export class Grains extends LitScene {
  /** `tank` is the size of the box in meters, with glass between its `parts`, and `radius` the one of a particle. */
  constructor(view, { tank, radius, parts = 1 }) {
    super(view, { low: [0, 0, 0], high: tank });
    Object.assign(this, { tank, radius, parts });
    const { gl } = this;
    if (!gl) return;
    const inputs = ["place", "kind", "value", "radius"];
    [this.grain, this.dark] = [program(gl, GRAIN, inputs), program(gl, DARK, inputs)];
    this.widest = gl.getParameter(gl.ALIASED_POINT_SIZE_RANGE)[1];
    this.points = gl.createVertexArray();
    this.buffers = [0, 1, 2, 3].map(() => gl.createBuffer());
  }

  /**
   * `places` has three numbers for each particle, `kinds` one of `palette` (4 is water), and `balls` is a
   * list of `{ place, radius, kind }`. `values` with `range` and `[low, high]` colors replace the palette.
   * Everything in front of `cut` meters is left out.
   */
  render({ places, kinds, palette, balls = [], values = null, range = [0, 0], scale = [], cut = 1e3 }) {
    const { view, gl, canvas, tank } = this;
    if (!gl) {
      this.paint(places, kinds, palette, balls, cut);
      return this.glass();
    }
    const count = kinds.length + balls.length;
    const put = () => {
      gl.bindVertexArray(this.points);
      gl.drawArrays(gl.POINTS, 0, count);
      gl.bindVertexArray(null);
    };
    gl.bindVertexArray(this.points);
    this.fill(0, 3, [places, balls.flatMap((b) => b.place)], count);
    this.fill(1, 1, [kinds, balls.map((b) => b.kind)], count);
    this.fill(2, 1, [values ?? [], []], count);
    this.fill(3, 1, [new Float32Array(kinds.length).fill(this.radius), balls.map((b) => b.radius)], count);
    this.draw(() => {
      gl.uniform1f(this.use(this.dark).cut, cut);
      put();
    }, () => {
      const at = this.use(this.grain);
      gl.uniform1f(at.cut, cut);
      gl.uniform2fv(at.range, values ? range : [0, 0]);
      gl.uniform2f(at.pixels, (view.scale * canvas.width) / view.width, this.widest);
      gl.uniform3fv(at["palette[0]"], Array.from({ length: KINDS }, (_, i) => unit(palette[i] ?? palette[0])).flat());
      gl.uniform3fv(at.low, unit(scale[0] ?? palette[0]));
      gl.uniform3fv(at.high, unit(scale[1] ?? palette[0]));
      // With a cut, water is solid, so that the reader sees the values inside.
      const clear = cut >= tank[2] && !values;
      gl.uniform1f(at.wet, clear ? 0 : -1);
      put();
      if (!clear || !kinds.includes(4)) return;
      gl.uniform1f(at.wet, 1);
      gl.colorMask(false, false, false, false);
      put();
      gl.colorMask(true, true, true, true);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      put();
    });
    this.glass();
  }

  fill(slot, size, [first, second], count) {
    const { gl } = this;
    const data = new Float32Array(size * count);
    data.set(first);
    data.set(second, count * size - second.length);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[slot]);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
    gl.enableVertexAttribArray(slot);
    gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 0, 0);
  }

  /** Without WebGL: flat dots, sorted by the view. */
  paint(places, kinds, palette, balls, cut) {
    for (let i = 0; i < kinds.length; i++) {
      const place = places.slice(3 * i, 3 * i + 3);
      if (place[2] <= cut) this.view.dot(place, this.radius * this.view.scale, palette[kinds[i]], { ring: false });
    }
    for (const { place, radius, kind } of balls) this.view.ball(place, radius, palette[kind]);
  }

  /** The edges of the tank. Those in front of the material are drawn above it. */
  glass() {
    const { view, tank: [w, h, d], parts } = this;
    const corner = (n) => [n & 1 ? w : 0, n & 2 ? h : 0, n & 4 ? d : 0];
    const depth = (p) => view.toView(p)[2];
    const middle = depth([w / 2, h / 2, d / 2]);
    for (let n = 0; n < 8; n++) {
      for (const bit of [1, 2, 4]) {
        if (n & bit) continue;
        const [a, b] = [corner(n), corner(n | bit)];
        const front = (depth(a) + depth(b)) / 2 > middle;
        view.line(a, b, fade(colors["ink-2"], front ? 0.5 : 0.28), front ? 1.4 : 1, { lift: front ? 1e3 : -2e3 });
      }
    }
    for (let i = 1; i < parts; i++) {
      const x = (w * i) / parts;
      const wall = [[x, 0, 0], [x, 0, d], [x, h, d], [x, h, 0]];
      view.polygon(wall, { stroke: fade(colors["ink-2"], 0.35), fill: fade(colors["ink-2"], 0.05), lift: 900 });
    }
  }
}
