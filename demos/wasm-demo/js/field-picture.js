// Draws a distance field on the graphics card. Each pixel sends a ray, and the ray jumps as far as the
// field allows until it meets the surface.

import { LIGHT, colors, mix, rgb } from "./view.js";
import { program } from "./surface.js";

const COVER = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;

/** Numbers that fit into every graphics card with WebGL 2, with room for the other ones. */
const MOST = 200;

const PICTURE = (field) => `#version 300 es
precision highp float;
uniform float n[${MOST}];
uniform mat3 look;
uniform vec3 middle, light, stage;
uniform vec2 size;    // of the picture in pixels
uniform float scale;  // pixels per meter at the middle
uniform float far;    // from the middle to the eye
uniform float ground; // height of the floor
uniform float cut;    // everything in front of this z is cut away
uniform bool steps, lines;
out vec4 pixel;
${field}
float solid(vec3 p) { return max(field(p).a, p.z - cut); }
vec3 normalAt(vec3 p) {
  vec2 e = vec2(1.0, -1.0) * 0.0006;
  return normalize(e.xyy * solid(p + e.xyy) + e.yyx * solid(p + e.yyx) + e.yxy * solid(p + e.yxy) + e.xxx * solid(p + e.xxx));
}
float shadowAt(vec3 p) {
  float t = 0.02, best = 1.0;
  for (int i = 0; i < 48 && t < 4.0; i++) {
    float d = solid(p + light * t);
    best = min(best, 9.0 * d / t);
    if (best < 0.005) return 0.0;
    t += clamp(d, 0.012, 0.3);
  }
  return best;
}
float cornerAt(vec3 p, vec3 normal) {
  float hidden = 0.0, weight = 1.0;
  for (int i = 1; i <= 4; i++) {
    float t = 0.045 * float(i);
    hidden += weight * (t - solid(p + normal * t));
    weight *= 0.62;
  }
  return clamp(1.0 - 2.2 * hidden, 0.0, 1.0);
}
/** Lines at the same distance, as on a map. Red is inside and blue outside, as in the slice. */
vec3 mapOf(float d) {
  float wide = 1.3 / scale;
  vec3 paint = d < 0.0 ? vec3(0.93, 0.5, 0.48) : vec3(0.5, 0.72, 0.97);
  paint *= 1.0 - 0.45 * exp(-5.0 * abs(d));
  paint *= 1.0 - 0.28 * (1.0 - smoothstep(0.0, 1.4, abs(fract(d * 10.0 + 0.5) - 0.5) / (10.0 * wide)));
  return mix(paint, vec3(1.0), 1.0 - smoothstep(0.8, 2.0, abs(d) / wide));
}
void main() {
  vec2 at = (gl_FragCoord.xy - 0.5 * size) / scale;
  vec3 eye = middle + transpose(look) * vec3(0.0, 0.0, far);
  vec3 way = normalize(transpose(look) * vec3(at, -far));
  float t = 0.2 * far, d = 0.0;
  int count = 0;
  bool hit = false;
  for (; count < 160; count++) {
    d = solid(eye + way * t);
    if (d < 0.0004 * t) { hit = true; break; }
    t += d;
    if (t > 2.2 * far) break;
  }
  float floorAt = way.y < 0.0 ? (ground - eye.y) / way.y : 1e9;
  vec3 color = stage;
  if (hit && t < floorAt) {
    vec3 p = eye + way * t;
    vec4 here = field(p);
    vec3 normal = normalAt(p);
    bool face = p.z > cut - 0.002;
    // At the cut, the surface is not a surface of the shape, so it shows the distances.
    vec3 paint = face ? mapOf(here.a) : here.rgb;
    float sun = max(dot(normal, light), 0.0) * shadowAt(p + normal * 0.004);
    float sky = 0.5 + 0.5 * normal.y;
    float shine = pow(max(dot(normal, normalize(light - way)), 0.0), 50.0) * sun;
    float corner = cornerAt(p, normal);
    color = face ? paint * (0.72 + 0.28 * corner) : paint * (1.05 * sun + 0.42 * sky * corner + 0.1) + 0.22 * shine;
    color = face ? color : pow(color, vec3(1.0 / 1.6));
  } else if (floorAt < 1e8) {
    vec3 p = eye + way * floorAt;
    float near = 1.0 - smoothstep(1.6, 3.4, length(p.xz));
    float dark = 1.0 - 0.42 * near * (1.0 - shadowAt(p + vec3(0.0, 0.004, 0.0))) - 0.25 * near * (1.0 - cornerAt(p, vec3(0.0, 1.0, 0.0)));
    color = stage * dark;
    if (lines) color = mix(color, mapOf(field(p).a), 0.75 * near);
  }
  if (steps) {
    float share = float(count) / 70.0;
    color = mix(vec3(0.07, 0.09, 0.25), vec3(0.98, 0.45, 0.3), clamp(share * 1.6, 0.0, 1.0));
    color = mix(color, vec3(1.0, 0.98, 0.7), clamp(share * 1.6 - 1.0, 0.0, 1.0));
  }
  pixel = vec4(color, 1.0);
}`;

const unit = (hex) => rgb(hex).map((v) => v / 255);

export class FieldPicture {
  constructor(view) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.gl = this.canvas.getContext("webgl2", { antialias: false, alpha: false, preserveDrawingBuffer: true });
    /** Pixels of the picture per pixel of the stage. Slow graphics cards get fewer. */
    this.detail = 1;
    this.program = null;
    this.text = "";
  }

  /** Takes a `FieldModel`. A new program is only needed if the tree has other nodes. */
  load(model) {
    const text = model.glsl();
    this.numbers = new Float32Array(MOST);
    this.numbers.set(model.numbers());
    if (!this.gl || text === this.text) return;
    if (this.program) this.gl.deleteProgram(this.program.program);
    this.program = program(this.gl, [COVER, PICTURE(text)], []);
    this.text = text;
  }

  /** Draws, and returns the milliseconds until the picture was ready. */
  draw({ ground, cut = 1e3, steps = false, lines = false }) {
    const { gl, canvas, view } = this;
    if (!gl) return null;
    const [width, height] = [view.canvas.width, view.canvas.height].map((v) => Math.max(1, Math.round(v * this.detail)));
    if (canvas.width !== width || canvas.height !== height) [canvas.width, canvas.height] = [width, height];
    const start = performance.now();
    const { at } = this.program;
    gl.useProgram(this.program.program);
    gl.viewport(0, 0, width, height);
    const [sy, cy, sp, cp] = [Math.sin(view.yaw), Math.cos(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch)];
    gl.uniformMatrix3fv(at.look, false, [cy, -sp * sy, cp * sy, 0, cp, sp, -sy, -sp * cy, cp * cy]);
    gl.uniform1fv(at["n[0]"], this.numbers);
    gl.uniform3fv(at.middle, view.target);
    gl.uniform3fv(at.light, LIGHT);
    gl.uniform3fv(at.stage, unit(mix(colors.stage, "#808080", 0.08)));
    gl.uniform2f(at.size, width, height);
    gl.uniform1f(at.scale, (view.scale * width) / view.width);
    gl.uniform1f(at.far, view.far);
    gl.uniform1f(at.ground, ground);
    gl.uniform1f(at.cut, cut);
    gl.uniform1i(at.steps, steps ? 1 : 0);
    gl.uniform1i(at.lines, lines ? 1 : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    // Reading one pixel waits for the graphics card, so the time is real.
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    const spent = performance.now() - start;
    view.context.imageSmoothingEnabled = true;
    view.context.drawImage(canvas, 0, 0, view.width, view.height);
    if (spent > 45 && this.detail > 0.3) this.detail *= 0.75;
    else if (spent < 7 && this.detail < 1) this.detail = Math.min(1, this.detail * 1.25);
    return spent;
  }
}
