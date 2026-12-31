// Draws with WebGPU below the lines and labels of a `View`: a floor, one light with shadows, and
// whatever a page adds. The picture is copied into the canvas of the view.

import { colors, rgb } from "../view.js";
import { cross, dot, normalize } from "../math.js";
import { SUN } from "../lit-scene.js";

const MAP = 2048;
export const SAMPLES = 4;
export const DEPTH = "depth32float";
const SIDE = normalize(cross([0, 1, 0], SUN));
const ACROSS = cross(SUN, SIDE);

/** Colors of the page as light. Sums of light are only right without the curve of the screen. */
export const light = (hex) => rgb(hex).map((v) => (v / 255) ** 2.2);

/** For all shaders: where the eye and the sun are. */
export const SHARED = `
struct Eye {
  look: mat4x4f,      // world to screen
  sun_look: mat4x4f,  // world to the map of the light
  place: vec4f,       // of the eye
  right: vec4f,       // and how much of the screen a length of 1 fills at the distance 1
  up: vec4f,
  sun: vec4f,         // direction to the light, and half of what it sees
  floor: vec4f,       // color, and how far it reaches
  stage: vec4f,       // color behind everything, and how dark a shadow is
  middle: vec4f,      // of the scene
  size: vec4f,        // of the picture in pixels, and one divided by them
}
@group(0) @binding(0) var<uniform> eye: Eye;

fn to_screen(p: vec3f) -> vec4f {
  return eye.look * vec4f(p, 1.0);
}

/** Two triangles that make a square from -1 to 1. */
fn corner(i: u32) -> vec2f {
  return vec2f(f32(i == 1u || i == 2u || i == 4u), f32(i == 2u || i > 3u)) * 2.0 - 1.0;
}

fn screen_color(c: vec3f) -> vec3f {
  return pow(clamp(c, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / 2.2));
}

/** Distance along a ray to a ball, or -1. */
fn hit_ball(start: vec3f, way: vec3f, middle: vec3f, radius: f32) -> f32 {
  let to = middle - start;
  let along = dot(to, way);
  let aside = to - along * way;
  let left = radius * radius - dot(aside, aside);
  return select(-1.0, along - sqrt(max(left, 0.0)), left > 0.0);
}
`;

/** For fragment shaders outside of the shadow map itself. */
export const LIT = `
@group(0) @binding(1) var shadows: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

fn sun_at(p: vec3f, normal: vec3f) -> f32 {
  let s = (eye.sun_look * vec4f(p + normal * eye.sun.w * 0.002, 1.0)).xyz;
  if (any(abs(s) > vec3f(1.0))) { return 1.0; }
  let at = vec2f(0.5 + 0.5 * s.x, 0.5 - 0.5 * s.y);
  var sum = 0.0;
  for (var i = 0; i < 9; i++) {
    let shift = vec2f(f32(i % 3 - 1), f32(i / 3 - 1)) * 1.3 / ${MAP}.0;
    sum += textureSampleCompareLevel(shadows, shadow_sampler, at + shift, s.z - 0.0008);
  }
  return sum / 9.0;
}

fn lit(color: vec3f, p: vec3f, normal: vec3f, shine: f32) -> vec3f {
  let sun = max(dot(normal, eye.sun.xyz), 0.0) * sun_at(p, normal);
  let sky = 0.36 + 0.2 * normal.y;
  let way = normalize(eye.place.xyz - p);
  let half = normalize(way + eye.sun.xyz);
  let gloss = shine * pow(max(dot(normal, half), 0.0), 60.0) * sun;
  return color * (sky + 0.86 * sun) + vec3f(gloss);
}
`;

const FLOOR = `${SHARED}${LIT}
struct Spot {
  @builtin(position) at: vec4f,
  @location(0) place: vec3f,
}
@vertex fn floor_corner(@builtin(vertex_index) i: u32) -> Spot {
  let p = corner(i) * eye.floor.w;
  let place = vec3f(eye.middle.x + p.x, 0.0, eye.middle.z - p.y);
  return Spot(to_screen(place), place);
}
@fragment fn floor_color(spot: Spot) -> @location(0) vec4f {
  let line = abs(fract(spot.place.xz + 0.5) - 0.5) / fwidth(spot.place.xz);
  let tile = 1.0 - 0.07 * (1.0 - min(1.0, min(line.x, line.y)));
  let dark = 1.0 - eye.stage.w * (1.0 - sun_at(spot.place, vec3f(0.0, 1.0, 0.0)));
  let far = length(spot.place.xz - eye.middle.xz) / eye.floor.w;
  let color = mix(eye.floor.rgb * tile * dark, eye.stage.rgb, smoothstep(0.55, 1.0, far));
  return vec4f(screen_color(color), 1.0);
}`;

export class Scene {
  /** The light covers a ball with the radius `reach` around the target of the view. */
  constructor(card, view, { reach, floor = 3 * reach, things = [] }) {
    Object.assign(this, { card, view, reach, floor, things });
    const { device } = card;
    this.canvas = document.createElement("canvas");
    this.format = navigator.gpu.getPreferredCanvasFormat();
    this.context = this.canvas.getContext("webgpu");
    this.context.configure({ device, format: this.format });
    this.eye = card.uniform(new Float32Array(64));
    this.shadows = device.createTexture({ size: [MAP, MAP], format: DEPTH, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING }).createView();
    const { VERTEX, FRAGMENT } = GPUShaderStage;
    const eye = { binding: 0, visibility: VERTEX | FRAGMENT, buffer: {} };
    // The map cannot be read while it is drawn, so its shaders only know the eye.
    this.darkLayout = device.createBindGroupLayout({ entries: [eye] });
    this.layout = device.createBindGroupLayout({
      entries: [eye, { binding: 1, visibility: FRAGMENT, texture: { sampleType: "depth" } }, { binding: 2, visibility: FRAGMENT, sampler: { type: "comparison" } }],
    });
    const own = { binding: 0, resource: { buffer: this.eye } };
    this.darkGroup = device.createBindGroup({ layout: this.darkLayout, entries: [own] });
    this.group = device.createBindGroup({
      layout: this.layout,
      entries: [own, { binding: 1, resource: this.shadows }, { binding: 2, resource: device.createSampler({ compare: "less", magFilter: "linear", minFilter: "linear" }) }],
    });
    this.ground = this.pipeline(FLOOR, "floor", { bias: true });
  }

  /** Shaders `<name>_corner` and `<name>_color`. `more` is the layout of what only they need. */
  pipeline(code, name, { more, smooth = false, dark = false, bias = false } = {}) {
    const { device } = this.card;
    const module = this.card.module(code);
    return device.createRenderPipeline({
      layout: device.createPipelineLayout({ bindGroupLayouts: [dark ? this.darkLayout : this.layout, ...(more ? [more] : [])] }),
      vertex: { module, entryPoint: `${name}_corner` },
      fragment: { module, entryPoint: `${name}_color`, targets: dark ? [] : [{ format: this.format }] },
      multisample: dark ? {} : { count: SAMPLES, alphaToCoverageEnabled: smooth },
      depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: "less", ...(bias ? { depthBias: 2, depthBiasSlopeScale: 1 } : {}) },
      primitive: { topology: "triangle-list" },
    });
  }

  resize() {
    const { width, height } = this.view.canvas;
    if (this.canvas.width === width && this.canvas.height === height && this.color) return;
    Object.assign(this.canvas, { width, height });
    const make = (format, usage = 0) => this.card.device.createTexture({ size: [width, height], sampleCount: SAMPLES, format, usage: GPUTextureUsage.RENDER_ATTACHMENT | usage });
    this.color?.destroy();
    this.depth?.destroy();
    this.color = make(this.format);
    this.depth = make(DEPTH, GPUTextureUsage.TEXTURE_BINDING);
    for (const thing of this.things) thing.resize?.(width, height);
  }

  /** The same projection as the one of the view. */
  numbers() {
    const { target: t, yaw, pitch, scale, far, width, height } = this.view;
    const [sy, cy, sp, cp] = [Math.sin(yaw), Math.cos(yaw), Math.sin(pitch), Math.cos(pitch)];
    const [right, up, back] = [[cy, 0, -sy], [-sp * sy, cp, -sp * cy], [cp * sy, sp, cp * cy]];
    const [fx, fy] = [(2 * scale * far) / width, (2 * scale * far) / height];
    const [near, end] = [0.1 * far, 6 * far];
    const k = end / (end - near);
    const rows = [
      [...right.map((v) => v * fx), -fx * dot(right, t)],
      [...up.map((v) => v * fy), -fy * dot(up, t)],
      [...back.map((v) => -v * k), k * (far - near + dot(back, t))],
      [...back.map((v) => -v), far + dot(back, t)],
    ];
    const r = this.reach;
    const sun = [
      [...SIDE.map((v) => v / r), -dot(SIDE, t) / r],
      [...ACROSS.map((v) => v / r), -dot(ACROSS, t) / r],
      [...SUN.map((v) => -v / (2 * r)), 0.5 + dot(SUN, t) / (2 * r)],
      [0, 0, 0, 1],
    ];
    const columns = (m) => [0, 1, 2, 3].flatMap((c) => m.map((row) => row[c]));
    const dark = document.documentElement.dataset.theme === "dark";
    const stage = light(colors.stage);
    const ground = stage.map((v, i) => (dark ? v * 1.5 + 0.004 : v * [0.8, 0.83, 0.87][i]));
    const [w, h] = [this.canvas.width, this.canvas.height];
    return new Float32Array([
      ...columns(rows), ...columns(sun), ...t.map((v, i) => v + far * back[i]), 0, ...right, fx, ...up, fy, ...SUN, r,
      ...ground, this.floor, ...stage, dark ? 0.6 : 0.45, ...t, 0, w, h, 1 / w, 1 / h,
    ]);
  }

  /** Draws everything and copies it into the canvas of the view. */
  draw() {
    this.resize();
    const { card, view } = this;
    card.write(this.eye, this.numbers());
    const encoder = card.device.createCommandEncoder();
    const depth = (at) => ({ view: at, depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "store" });
    const map = encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: depth(this.shadows) });
    map.setBindGroup(0, this.darkGroup);
    for (const thing of this.things) thing.shadow?.(map);
    map.end();

    const screen = this.context.getCurrentTexture().createView();
    const last = this.things.find((thing) => thing.finish);
    const [r, g, b] = rgb(colors.stage).map((v) => v / 255);
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ view: this.color.createView(), resolveTarget: last ? last.picture : screen, clearValue: { r, g, b, a: 1 }, loadOp: "clear", storeOp: "discard" }],
      depthStencilAttachment: depth(this.depth.createView()),
    });
    pass.setBindGroup(0, this.group);
    for (const thing of this.things) thing.draw?.(pass);
    pass.setPipeline(this.ground);
    pass.draw(6);
    pass.end();
    last?.finish(encoder, screen, this);
    card.device.queue.submit([encoder.finish()]);
    view.context.drawImage(this.canvas, 0, 0, view.width, view.height);
  }

  destroy() {
    this.color?.destroy();
    this.depth?.destroy();
    this.context.unconfigure();
  }
}
