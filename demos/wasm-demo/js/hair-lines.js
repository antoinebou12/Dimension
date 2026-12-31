// Very many thin lines with the shine of hair, drawn with WebGL in a `WorldScene`.

import { PROJECT, program } from "./surface.js";
import { FROM_SUN, SHADED, unit } from "./lit-scene.js";

const POINTS = `
uniform int per;  // points in a hair
in vec3 before, position, after;`;
const HAIR = [`${PROJECT}${POINTS}
out vec3 place, along;
out float tone, way;
void main() {
  int k = gl_VertexID % per;
  place = position;
  along = (k == per - 1 ? position : after) - (k == 0 ? position : before);
  way = float(k) / float(per - 1);
  tone = fract(sin(float(gl_VertexID / per) * 12.9898) * 43758.5);
  gl_Position = project(position);
}`, `#version 300 es
precision highp float;
uniform mat3 look;
uniform vec3 sun, skin;
uniform float bright;
in vec3 place, along;
in float tone, way;
out vec4 pixel;
${SHADED}
void main() {
  // A hair is a thin cylinder. It has a normal in every direction across, so only its own direction
  // tells how much light it sends to the eye.
  vec3 t = normalize(along);
  vec3 eye = vec3(0.0, 0.0, 1.0) * look;
  float a = dot(t, sun), b = dot(t, normalize(sun + eye));
  float light = mix(lightAt(place + 0.012 * sun), 1.0, 0.5 * bright);
  float lit = sqrt(max(0.0, 1.0 - a * a)) * light;
  // Two bands: a sharp white one, and a wide one with the color of the hair, a bit closer to the tip.
  float wide = dot(normalize(t + 0.18 * eye), normalize(sun + eye));
  float gloss = pow(max(0.0, 1.0 - b * b), 60.0), glow = pow(max(0.0, 1.0 - wide * wide), 12.0);
  vec3 color = skin * (0.34 + 0.26 * tone + 0.75 * lit) * mix(0.6, 1.0, smoothstep(0.0, 0.2, way));
  color += (0.34 * gloss + 0.5 * glow * skin) * (0.25 + 0.75 * light) * (0.6 + 0.4 * tone) * (1.0 - bright);
  pixel = vec4(min(color, 1.0), 1.0);
}`];
const DARK = [`#version 300 es
precision highp float;
${FROM_SUN}${POINTS}
void main() { gl_Position = fromSun(position); }`, `#version 300 es
precision mediump float;
void main() {}`];
const INPUTS = ["before", "position", "after"];

export class HairLines {
  /** `bright` from 0 for hair to 1 for lines that must be seen well. */
  constructor(scene, bright = 0) {
    Object.assign(this, { scene, bright, color: "#000000" });
    const { gl } = scene;
    if (!gl) return;
    [this.hair, this.dark] = [HAIR, DARK].map((s) => program(gl, s, INPUTS));
    [this.array, this.points, this.order] = [gl.createVertexArray(), gl.createBuffer(), gl.createBuffer()];
  }

  /** `flat` has the points of all hairs, `per` for each hair. */
  set(flat, per, color) {
    const { gl } = this.scene;
    const count = flat.length / 3 / per;
    const same = per === this.per && count === this.count;
    Object.assign(this, { flat, per, count, color });
    if (!gl) return;
    if (!same) this.build();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.points);
    gl.bufferSubData(gl.ARRAY_BUFFER, 12, flat);
  }

  build() {
    const { scene: { gl }, flat, per, count } = this;
    // The highest number ends a line.
    const order = new Uint32Array(count * (per + 1)).fill(0xffffffff);
    for (let i = 0; i < count; i++) for (let k = 0; k < per; k++) order[i * (per + 1) + k] = i * per + k;
    gl.bindVertexArray(this.array);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.order);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, order, gl.STATIC_DRAW);
    // One point more on both sides, so that all points have a neighbor before and after them.
    gl.bindBuffer(gl.ARRAY_BUFFER, this.points);
    gl.bufferData(gl.ARRAY_BUFFER, 4 * flat.length + 24, gl.DYNAMIC_DRAW);
    INPUTS.forEach((_, slot) => {
      gl.enableVertexAttribArray(slot);
      gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 12, 12 * slot);
    });
    gl.bindVertexArray(null);
  }

  lines() {
    const { gl } = this.scene;
    gl.bindVertexArray(this.array);
    gl.drawElements(gl.LINE_STRIP, this.count * (this.per + 1), gl.UNSIGNED_INT, 0);
    gl.bindVertexArray(null);
  }

  /** Throws the shadow of the hairs. */
  cast() {
    this.scene.use(this.dark);
    this.lines();
  }

  show() {
    const { scene, bright } = this;
    const { gl } = scene;
    const at = scene.use(this.hair);
    gl.uniform1i(at.per, this.per);
    gl.uniform1f(at.bright, bright);
    gl.uniform1f(at.lift, bright * 0.0006);
    gl.uniform3fv(at.skin, unit(this.color));
    this.lines();
  }

  /** Without WebGL, the view draws some of them. */
  paint(view) {
    const { flat, per, count } = this;
    for (let i = 0; i < count; i += Math.ceil(count / 400)) {
      const at = (k) => [...flat.subarray(3 * (i * per + k), 3 * (i * per + k) + 3)];
      view.path(Array.from({ length: per }, (_, k) => at(k)), this.color, 1);
    }
  }
}
