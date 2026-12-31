// One light with real shadows and a floor, for things that WebGL draws below the lines of a `View`. The
// light draws everything first, into a map of depths. A place that is behind that map is in the shadow.

import { colors, mix, rgb } from "./view.js";
import { cross, normalize } from "./math.js";
import { PROJECT, look, program } from "./surface.js";

export const SUN = normalize([-0.42, 0.86, 0.36]);
/** The two directions across the light. */
const SIDE = normalize(cross([0, 1, 0], SUN));
const ACROSS = cross(SUN, SIDE);
/** Pixels of the map along each side. */
export const MAP = 1024;

/** For a vertex shader: where the light sees a place. */
export const FROM_SUN = `
uniform mat3 sunLook;
uniform vec3 center;  // of what the light sees
uniform float reach;  // half of its size
vec4 fromSun(vec3 p) {
  vec3 s = sunLook * (p - center) / reach;
  return vec4(s.xy, -s.z, 1.0);
}`;

/** For a fragment shader: how much light gets to a place. */
export const SHADED = `${FROM_SUN}
uniform highp sampler2DShadow shadows;
float lightAt(vec3 p) {
  vec3 q = 0.5 + 0.5 * fromSun(p).xyz - vec3(0.0, 0.0, 0.006);
  float sum = 0.0;
  for (int i = 0; i < 4; i++) sum += texture(shadows, q + vec3(vec2(i & 1, i >> 1) - 0.5, 0.0) * 1.6 / ${MAP}.0);
  return 0.25 * sum;
}`;

const FLOOR = [`${PROJECT}
uniform vec3 low, wide;
out vec3 place;
void main() {
  place = low + vec3(vec2(gl_VertexID & 1, gl_VertexID >> 1), 0.0).xzy * wide;
  gl_Position = project(place);
}`, `#version 300 es
precision highp float;
uniform vec3 ground;
uniform float dark;  // how dark a shadow is
uniform float tiles;  // in each meter
uniform float soft;  // the part of the floor that fades out at its border
uniform vec3 low, wide;
in vec3 place;
out vec4 pixel;
${SHADED}
void main() {
  vec2 line = abs(fract(place.xz * tiles + 0.5) - 0.5) / fwidth(place.xz * tiles);
  float tile = 1.0 - 0.1 * (1.0 - min(1.0, min(line.x, line.y)));
  vec2 border = 0.5 - abs((place.xz - low.xz) / wide.xz - 0.5);
  float cover = soft > 0.0 ? smoothstep(0.0, soft, min(border.x, border.y)) : 1.0;
  pixel = vec4(ground * tile * (1.0 - dark * (1.0 - lightAt(place))), 1.0) * cover;
}`];

export const unit = (hex) => rgb(hex).map((v) => v / 255);

export class LitScene {
  /**
   * The light shines on the box from `low` to `high`, in meters. Its lower side is the floor, with `tiles`
   * in each meter. `soft` is the part of the floor that fades out at its border.
   */
  constructor(view, { low, high, tiles = 10, soft = 0 }) {
    Object.assign(this, { view, tiles, soft });
    this.low = low;
    this.wide = high.map((v, k) => v - low[k]);
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.ground = program(gl, FLOOR, []);
    this.empty = gl.createVertexArray();
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, MAP, MAP);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
    for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.LINEAR);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
    this.map = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.map);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, texture, 0);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
  }

  /** Starts to use a program whose shaders have `PROJECT`, `FROM_SUN` or `SHADED`. Returns its uniforms. */
  use(shader) {
    const { gl, view, low, wide } = this;
    const { at } = shader;
    if (at.look) look(gl, shader, view);
    else gl.useProgram(shader.program);
    gl.uniform1f(at.lift ?? null, 0);
    gl.uniform3fv(at.sun ?? null, SUN);
    gl.uniformMatrix3fv(at.sunLook ?? null, false, [0, 1, 2].flatMap((k) => [SIDE[k], ACROSS[k], SUN[k]]));
    gl.uniform3fv(at.center ?? null, low.map((v, k) => v + wide[k] / 2));
    gl.uniform1f(at.reach ?? null, 0.56 * Math.hypot(...wide));
    return at;
  }

  /** `cast` draws everything that throws a shadow, and `show` everything else, above the floor. */
  draw(cast, show, dark = 0.38) {
    const { view, gl, canvas } = this;
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    gl.colorMask(true, true, true, true);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.map);
    gl.viewport(0, 0, MAP, MAP);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    cast();
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const at = this.use(this.ground);
    gl.bindVertexArray(this.empty);
    gl.uniform3fv(at.low, this.low);
    gl.uniform3fv(at.wide, this.wide);
    gl.uniform1f(at.dark, dark);
    gl.uniform1f(at.tiles, this.tiles);
    gl.uniform1f(at.soft, this.soft);
    gl.uniform3fv(at.ground, unit(mix(colors.stage, colors.shape, 0.45)));
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.bindVertexArray(null);
    show();
    view.push(-1e3, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }
}
