// Draws a sky with clouds on the graphics card. The density follows `Weather::density` in
// algorithms/src/rendering/clouds.rs, and the walk follows `march`.

import { program } from "./surface.js";

const COVER = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;

const SKY = `#version 300 es
precision highp float;
precision highp sampler3D;
uniform sampler3D noise;
uniform mat3 look;
uniform vec2 size;
uniform float zoom;
uniform vec3 sun, drift;
uniform float cover, detail, thick;
uniform int steps, turn;
uniform bool shaded, scatters, bounces, jitters, profiled;
out vec4 pixel;

const float LOW = 1.2, TILE = 4.0;

float from(float value, float low) { return clamp((value - low) / max(1.0 - low, 1e-6), 0.0, 1.0); }

float densityAt(vec3 p, bool fine) {
  float height = p.y - LOW;
  if (height < 0.0 || height > 1.0) return 0.0;
  float profile = profiled ? smoothstep(0.0, 0.1, height) * (1.0 - smoothstep(0.35, 1.0, height)) : 1.0;
  p = vec3(p.x, height, p.z) + drift;
  // A slow change over the sky, so that nobody sees how the cube repeats.
  float here = clamp(cover + 0.5 * (textureLod(noise, vec3(p.x, 0.0, p.z) / 27.0, 0.0).g - 0.45), 0.0, 1.0);
  float body = from(textureLod(noise, p / TILE, 0.0).r * profile, 1.0 - here);
  if (body <= 0.0 || !fine || detail <= 0.0) return body;
  vec4 cells = textureLod(noise, (p + 0.4 * drift) * 4.0 / TILE, 0.0);
  return from(body, detail * (1.0 - 0.6 * cells.b - 0.4 * cells.a));
}

float phase(float cosine, float g) { return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cosine, 1.5); }

vec3 sunColor() { return mix(vec3(1.0, 0.36, 0.1), vec3(1.0, 0.95, 0.88), smoothstep(0.02, 0.5, sun.y)); }

vec3 skyAt(vec3 way) {
  float up = max(way.y, 0.0);
  float day = smoothstep(-0.05, 0.4, sun.y);
  vec3 above = mix(vec3(0.05, 0.09, 0.24), vec3(0.09, 0.26, 0.66), day);
  vec3 edge = mix(vec3(0.62, 0.33, 0.22), vec3(0.5, 0.68, 0.9), day);
  float toSun = max(dot(way, sun), 0.0);
  vec3 color = mix(edge, above, pow(up, 0.5));
  color += sunColor() * (0.22 * pow(toSun, 8.0) + 0.5 * pow(toSun, 200.0)) * mix(1.0, 0.35, day);
  return color + sunColor() * 14.0 * smoothstep(0.9996, 0.9999, dot(way, sun));
}

/** How much of the sunlight gets to p, with a few steps that grow. */
float shadeAt(vec3 p) {
  float sum = 0.0, stride = 0.07, far = 0.0;
  for (int i = 0; i < 6; i++) {
    sum += densityAt(p + sun * (far + 0.5 * stride), i < 3) * stride;
    far += stride;
    stride *= 1.5;
  }
  return sum * thick;
}

void main() {
  vec2 at = (gl_FragCoord.xy - 0.5 * size) / size.y * zoom;
  vec3 way = normalize(look * vec3(at, -1.0));
  vec3 color = skyAt(way);
  if (way.y < 0.0) {
    // The ground, only to have a horizon.
    color = mix(skyAt(vec3(way.x, 0.0, way.z)) * 0.55, vec3(0.055, 0.075, 0.06) * (0.4 + sun.y), smoothstep(0.0, 0.05, -way.y));
  } else if (way.y > 0.012) {
    float start = LOW / way.y;
    float stride = min(1.0 / way.y, 7.0) / float(steps);
    // Without a random start, all rays would step at the same heights, and you would see bands.
    // The golden ratio puts the starts of the next pictures into the gaps between the last ones.
    float shift = jitters ? fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + 0.61803399 * float(turn)) : 0.5;
    float cosine = dot(way, sun);
    float left = 1.0;
    vec3 light = vec3(0.0);
    vec3 above = mix(vec3(0.2, 0.22, 0.34), vec3(0.42, 0.56, 0.78), smoothstep(0.0, 0.4, sun.y));
    for (int i = 0; i < steps; i++) {
      vec3 p = way * (start + (float(i) + shift) * stride);
      float density = densityAt(p, true);
      if (density <= 0.0) continue;
      float loss = shaded ? shadeAt(p) : 0.0;
      // Light that has met one drop. Then light that has met two, four and more: it loses its
      // direction, but it gets deeper into the cloud.
      float sent = scatters ? mix(phase(cosine, 0.78), phase(cosine, -0.2), 0.4) : 1.0;
      float arrives = exp(-loss) * sent;
      if (bounces) {
        float g = scatters ? 0.35 : 0.0;
        arrives += 0.5 * exp(-0.3 * loss) * phase(cosine, g) + 0.25 * exp(-0.09 * loss);
      }
      float height = p.y - LOW;
      vec3 here = sunColor() * arrives * 1.15 * smoothstep(-0.08, 0.12, sun.y) + above * (0.22 + 0.5 * height);
      float through = exp(-density * thick * stride);
      light += left * (1.0 - through) * here;
      left *= through;
      if (left < 0.01) break;
    }
    // Far away, there is so much air that the clouds take the color of the sky.
    float clear = exp(-0.055 * start) * smoothstep(0.012, 0.06, way.y);
    color = mix(color, light + color * left, clear);
  }
  // As on film, no light is ever completely white, so the bright clouds keep their shapes.
  color = 1.0 - exp(-max(color, 0.0));
  pixel = vec4(pow(color, vec3(1.0 / 2.2)), 1.0);
}`;

/** The average of some pictures. `soft` mixes each pixel with the eight around it. */
const SHOW = `#version 300 es
precision highp float;
precision highp sampler2D;
uniform sampler2D sum;
uniform float count, soft;
out vec4 pixel;
void main() {
  ivec2 at = ivec2(gl_FragCoord.xy), last = textureSize(sum, 0) - 1;
  vec3 around = vec3(0.0);
  for (int i = 0; i < 9; i++) around += texelFetch(sum, clamp(at + ivec2(i % 3, i / 3) - 1, ivec2(0), last), 0).rgb;
  pixel = vec4(mix(texelFetch(sum, at, 0).rgb, around / 9.0, soft) / count, 1.0);
}`;

/** While nothing changes, so many pictures go into the average. */
const TURNS = 16;
/** Places along each side of the cube. */
export const SIDE = 64;
let made = null;
/** The noise, which both pictures of the page share, and the milliseconds that it took. */
export function noiseOf(CloudNoise) {
  if (!made) {
    const start = performance.now();
    made = { noise: new CloudNoise(SIDE), time: performance.now() - start };
  }
  return made;
}

export class CloudPicture {
  constructor(view) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.gl = this.canvas.getContext("webgl2", { antialias: false, alpha: false, preserveDrawingBuffer: true });
    /** Pixels of the picture per pixel of the stage. Slow graphics cards get fewer. */
    this.detail = 0.6;
    this.count = 0;
    if (!this.gl) return;
    const { gl } = this;
    this.program = program(gl, [COVER, SKY], []);
    this.show = program(gl, [COVER, SHOW], []);
    this.exact = Boolean(gl.getExtension("EXT_color_buffer_float") ?? gl.getExtension("EXT_color_buffer_half_float"));
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, (this.sum = gl.createTexture()));
    for (const name of ["MIN", "MAG"]) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}_FILTER`], gl.NEAREST);
    gl.activeTexture(gl.TEXTURE0);
    this.target = gl.createFramebuffer();
  }

  /** Takes the bytes of the cube. */
  load(bytes, side) {
    const { gl } = this;
    if (!gl) return;
    gl.bindTexture(gl.TEXTURE_3D, gl.createTexture());
    gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGBA8, side, side, side, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    for (const name of ["MIN", "MAG"]) gl.texParameteri(gl.TEXTURE_3D, gl[`TEXTURE_${name}_FILTER`], gl.LINEAR);
    for (const name of ["S", "T", "R"]) gl.texParameteri(gl.TEXTURE_3D, gl[`TEXTURE_WRAP_${name}`], gl.REPEAT);
  }

  /** Draws, and returns the milliseconds until the picture was ready, or nothing if the last one is still good. */
  draw(scene) {
    const { gl, canvas, view } = this;
    if (!gl) return null;
    const spent = this.compute(scene);
    view.context.imageSmoothingEnabled = true;
    view.context.drawImage(canvas, 0, 0, view.width, view.height);
    if (spent > 28 && this.detail > 0.15) this.detail *= 0.8;
    else if (spent !== null && spent < 7 && this.detail < 1) this.detail = Math.min(1, this.detail * 1.1);
    return spent;
  }

  compute(scene) {
    const { gl, canvas, view } = this;
    const { yaw, pitch, sun, drift, cover, detail, thick, steps, uses } = scene;
    const [width, height] = [view.canvas.width, view.canvas.height].map((v) => Math.max(1, Math.round(v * this.detail)));
    const key = JSON.stringify([width, height, scene]);
    if (key !== this.key) [this.key, this.count] = [key, 0];
    if (this.count >= (this.exact && uses.jitters ? TURNS : 1)) return null;
    const start = performance.now();
    if (this.size !== `${width} ${height}`) {
      this.size = `${width} ${height}`;
      [canvas.width, canvas.height] = [width, height];
      gl.activeTexture(gl.TEXTURE1);
      gl.texImage2D(gl.TEXTURE_2D, 0, this.exact ? gl.RGBA16F : gl.RGBA8, width, height, 0, gl.RGBA, this.exact ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE, null);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.target);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.sum, 0);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.target);
    if (this.count) gl.enable(gl.BLEND);
    else gl.disable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    const { at } = this.program;
    gl.useProgram(this.program.program);
    gl.viewport(0, 0, width, height);
    const [sy, cy, sp, cp] = [Math.sin(yaw), Math.cos(yaw), Math.sin(pitch), Math.cos(pitch)];
    // What is to the right of the eye, above it, and behind it.
    gl.uniformMatrix3fv(at.look, false, [cy, 0, sy, -sy * sp, cp, cy * sp, -sy * cp, -sp, cy * cp]);
    gl.uniform2f(at.size, width, height);
    gl.uniform1f(at.zoom, 1.25);
    gl.uniform3fv(at.sun, sun);
    gl.uniform3fv(at.drift, drift);
    gl.uniform1f(at.cover, cover);
    gl.uniform1f(at.detail, uses.detail ? detail : 0);
    gl.uniform1f(at.thick, thick);
    gl.uniform1i(at.steps, steps);
    gl.uniform1i(at.turn, this.count);
    for (const name of ["shaded", "scatters", "bounces", "jitters", "profiled"]) gl.uniform1i(at[name], uses[name] ? 1 : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    this.count += 1;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.disable(gl.BLEND);
    gl.useProgram(this.show.program);
    gl.uniform1i(this.show.at.sum, 1);
    gl.uniform1f(this.show.at.count, this.count);
    gl.uniform1f(this.show.at.soft, uses.jitters ? 1 - (this.count - 1) / (TURNS - 1) : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    // Reading one pixel waits for the graphics card, so the time is real.
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    return performance.now() - start;
  }
}
