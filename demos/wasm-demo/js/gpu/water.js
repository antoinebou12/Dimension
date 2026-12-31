// Draws the particles of `physics::gpu::GpuFluid`, as water with a smooth surface or as balls.
//
// The surface is made on the screen: draw all balls, but only how far away they are. Smooth that
// picture, and the bumps between the balls are gone. Then light it like glass.

import { colors } from "../view.js";
import { DEPTH, LIT, SHARED, light } from "./scene.js";

const DROPS = `
struct Drop {
  place: vec3f,
  crowd: f32,
  speed: vec3f,
  swirl: mat3x3f,
}
struct Look {
  shift: vec4f,  // of the tank, and meters per cell
  slow: vec4f,   // color, and the radius of a ball
  fast: vec4f,   // color, and how much water a ball adds to a line of sight
  deep: vec4f,   // what water leaves of the light on one meter
  sky: vec4f,    // color, and how many particles a cell of calm water has
}
@group(1) @binding(0) var<storage, read> drops: array<Drop>;
@group(1) @binding(1) var<uniform> look: Look;

struct Ball {
  @builtin(position) at: vec4f,
  @location(0) c: vec2f,
  @location(1) @interpolate(flat) middle: vec3f,
  @location(2) @interpolate(flat) speed: f32,
  @location(3) @interpolate(flat) spray: f32,  // fast and with much air around it
}

fn ball(k: u32, i: u32, size: f32) -> Ball {
  let c = corner(k);
  let middle = drops[i].place * look.shift.w + look.shift.xyz;
  let place = middle + size * (c.x * eye.right.xyz + c.y * eye.up.xyz);
  let speed = length(drops[i].speed) * look.shift.w;
  return Ball(to_screen(place), c, middle, speed, smoothstep(3.0, 9.0, speed) * smoothstep(0.85, 0.4, drops[i].crowd / look.sky.w));
}
`;

const BALLS = `${SHARED}${LIT}${DROPS}
struct Seen {
  @location(0) color: vec4f,
  @builtin(frag_depth) depth: f32,
}
@vertex fn drop_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Ball {
  return ball(k, i, 0.62 * look.slow.w);
}
@fragment fn drop_color(b: Ball) -> Seen {
  let far = length(b.c);
  let edge = clamp((1.0 - far) / max(fwidth(far), 1e-4) + 0.5, 0.0, 1.0);
  if (edge <= 0.0) { discard; }
  let front = normalize(cross(eye.right.xyz, eye.up.xyz));
  let normal = b.c.x * eye.right.xyz + b.c.y * eye.up.xyz + sqrt(max(1.0 - far * far, 0.0)) * front;
  let place = b.middle + normal * 0.62 * look.slow.w;
  let color = mix(look.slow.rgb, look.fast.rgb, smoothstep(0.5, 9.0, b.speed));
  let at = to_screen(place);
  return Seen(vec4f(screen_color(lit(color, place, normal, 0.25)), edge), at.z / at.w);
}`;

const SHADOW = `${SHARED}${DROPS}
@vertex fn drop_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Ball {
  var b = ball(k, i, 0.0);
  b.at = eye.sun_look * vec4f(b.middle, 1.0) + vec4f(b.c * 0.9 * look.slow.w / eye.sun.w, 0.0, 0.0);
  return b;
}
@fragment fn drop_color(b: Ball) {
  if (dot(b.c, b.c) > 1.0) { discard; }
}`;

const SURFACE = `${SHARED}${DROPS}
struct Front {
  @location(0) far: f32,
  @builtin(frag_depth) depth: f32,
}
@vertex fn front_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Ball {
  return ball(k, i, look.slow.w);
}
@fragment fn front_color(b: Ball) -> Front {
  let left = 1.0 - dot(b.c, b.c);
  if (left < 0.0) { discard; }
  let front = normalize(cross(eye.right.xyz, eye.up.xyz));
  let at = to_screen(b.middle + front * sqrt(left) * look.slow.w);
  return Front(at.w, at.z / at.w);
}
@vertex fn thick_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Ball {
  return ball(k, i, look.slow.w);
}
/** How much water lies behind each other, and how much of it is wild. */
@fragment fn thick_color(b: Ball) -> @location(0) vec4f {
  let left = 1.0 - dot(b.c, b.c);
  if (left < 0.0) { discard; }
  let thick = look.fast.w * sqrt(left);
  return vec4f(thick, thick * b.spray, 0.0, 1.0);
}`;

const SCREEN = `${SHARED}
struct Look {
  shift: vec4f,
  slow: vec4f,
  fast: vec4f,
  deep: vec4f,
  sky: vec4f,
}
@group(1) @binding(0) var front: texture_2d<f32>;
@group(1) @binding(1) var<uniform> look: Look;
@group(1) @binding(2) var<uniform> way: vec4f;

@vertex fn all_corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(corner(i), 0.5, 1.0);
}

/** Smooths along \`way\`, but not across the edge between a near and a far wave. */
@fragment fn smooth_color(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let here = vec2i(at.xy);
  let own = textureLoad(front, here, 0).x;
  if (own <= 0.0) { return vec4f(); }
  let reach = clamp(i32(3.2 * look.slow.w * eye.right.w * 0.5 * eye.size.x / own), 1, 24);
  var sum = 0.0;
  var weights = 0.0;
  for (var i = -reach; i <= reach; i++) {
    let far = textureLoad(front, clamp(here + i * vec2i(way.xy), vec2i(0), vec2i(eye.size.xy) - 1), 0).x;
    if (far <= 0.0) { continue; }
    let x = 2.0 * f32(i) / f32(reach);
    let step = (far - own) / (3.0 * look.slow.w);
    let weight = exp(-x * x - step * step);
    sum += weight * far;
    weights += weight;
  }
  return vec4f(sum / weights);
}`;

const FINISH = `${SCREEN}
@group(1) @binding(3) var picture: texture_2d<f32>;
@group(1) @binding(4) var thick: texture_2d<f32>;
@group(1) @binding(5) var behind: texture_depth_multisampled_2d;
@group(1) @binding(6) var soft: sampler;

fn far_at(p: vec2i) -> f32 {
  return textureLoad(front, clamp(p, vec2i(0), vec2i(eye.size.xy) - 1), 0).x;
}

fn place_at(p: vec2i, far: f32) -> vec3f {
  let screen = vec2f((f32(p.x) + 0.5) * eye.size.z * 2.0 - 1.0, 1.0 - (f32(p.y) + 0.5) * eye.size.w * 2.0) * far;
  let front = normalize(cross(eye.right.xyz, eye.up.xyz));
  return eye.place.xyz - far * front + eye.right.xyz * screen.x / eye.right.w + eye.up.xyz * screen.y / eye.up.w;
}

/** The smaller of the two steps to the neighbors, so that the edge of a wave stays sharp. */
fn slope(p: vec2i, far: f32, way: vec2i) -> vec3f {
  let here = place_at(p, far);
  let next = far_at(p + way);
  let last = far_at(p - way);
  let ahead = place_at(p + way, next) - here;
  let back = here - place_at(p - way, last);
  if (last <= 0.0 || (next > 0.0 && abs(next - far) < abs(far - last))) { return ahead; }
  return back;
}

@fragment fn water_color(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2i(at.xy);
  let uv = at.xy * eye.size.zw;
  let ground = textureSampleLevel(picture, soft, uv, 0.0);
  let far = far_at(p);
  if (far <= 0.0) { return ground; }
  let place = place_at(p, far);
  let mine = to_screen(place);
  if (textureLoad(behind, p, 0) < mine.z / mine.w) { return ground; }

  var normal = normalize(cross(slope(p, far, vec2i(1, 0)), slope(p, far, vec2i(0, -1))));
  let view = normalize(eye.place.xyz - place);
  if (any(normal != normal)) { normal = view; }
  let water = textureSampleLevel(thick, soft, uv, 0.0);
  let bend = vec2f(dot(normal, eye.right.xyz), -dot(normal, eye.up.xyz)) * 0.05 * min(water.x, 1.0);
  let below = pow(textureSampleLevel(picture, soft, uv - bend, 0.0).rgb, vec3f(2.2));
  let left = exp(-look.deep.rgb * water.x);
  let sun = max(dot(normal, eye.sun.xyz), 0.0);
  // The water itself also gives back a bit of light, more where it is deep.
  let body = look.slow.rgb * (0.35 + 0.65 * sun);
  var color = below * left + body * (1.0 - left);
  let mirror = reflect(-view, normal);
  let fresnel = 0.03 + 0.97 * pow(1.0 - max(dot(normal, view), 0.0), 5.0);
  color = mix(color, look.sky.rgb * (0.65 + 0.35 * mirror.y), fresnel);
  color += vec3f(pow(max(dot(mirror, eye.sun.xyz), 0.0), 180.0));
  let foam = 0.6 * smoothstep(0.05, 0.8, water.y / max(water.x, 0.2));
  color = mix(color, vec3f(0.8 + 0.2 * sun), foam);
  return vec4f(screen_color(color), 1.0);
}`;

export class Water {
  /**
   * `world` has the two buffers `drops` and the `turn` that tells which one counts, `count` particles,
   * and `full` of them in a `cell` of calm water. `radius` of a ball in meters.
   */
  constructor(scene, world, radius) {
    const { card } = scene;
    const { device } = card;
    Object.assign(this, { scene, card, world, radius, balls: false, shift: [0, 0, 0] });
    this.look = card.uniform(new Float32Array(20));
    this.ways = [[1, 0], [0, 1]].map((way) => card.uniform(new Float32Array([...way, 0, 0])));
    const { VERTEX, FRAGMENT } = GPUShaderStage;
    const drops = device.createBindGroupLayout({
      entries: [{ binding: 0, visibility: VERTEX, buffer: { type: "read-only-storage" } }, { binding: 1, visibility: VERTEX | FRAGMENT, buffer: {} }],
    });
    this.groups = world.drops.map((buffer) => device.createBindGroup({
      layout: drops, entries: [buffer, this.look].map((b, binding) => ({ binding, resource: { buffer: b } })),
    }));
    this.lit = scene.pipeline(BALLS, "drop", { more: drops, smooth: true });
    this.dark = scene.pipeline(SHADOW, "drop", { more: drops, dark: true });

    const plain = (code, corner, color, group, format, extra = {}) => device.createRenderPipeline({
      layout: device.createPipelineLayout({ bindGroupLayouts: [scene.darkLayout, group] }),
      vertex: { module: card.module(code), entryPoint: corner },
      fragment: { module: card.module(code), entryPoint: color, targets: [{ format, ...(extra.blend ? { blend: extra.blend } : {}) }] },
      ...(extra.depth ? { depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: "less" } } : {}),
    });
    const sum = { operation: "add", srcFactor: "one", dstFactor: "one" };
    this.front = plain(SURFACE, "front_corner", "front_color", drops, "r32float", { depth: true });
    this.thick = plain(SURFACE, "thick_corner", "thick_color", drops, "rgba16float", { blend: { color: sum, alpha: sum } });
    const texture = (binding, sampleType, multisampled = false) => ({ binding, visibility: FRAGMENT, texture: { sampleType, multisampled } });
    const number = (binding) => ({ binding, visibility: FRAGMENT, buffer: {} });
    this.smoothLayout = device.createBindGroupLayout({ entries: [texture(0, "unfilterable-float"), number(1), number(2)] });
    this.finishLayout = device.createBindGroupLayout({
      entries: [texture(0, "unfilterable-float"), number(1), number(2), texture(3, "float"), texture(4, "float"), texture(5, "depth", true), { binding: 6, visibility: FRAGMENT, sampler: {} }],
    });
    this.smooth = plain(SCREEN, "all_corner", "smooth_color", this.smoothLayout, "r32float");
    this.last = plain(FINISH, "all_corner", "water_color", this.finishLayout, scene.format);
    this.sampler = device.createSampler({ magFilter: "linear", minFilter: "linear" });
    this.paint();
  }

  paint() {
    const { world, radius, shift } = this;
    const dark = document.documentElement.dataset.theme === "dark";
    // The balls are larger than their share of the water, so that they close the gaps.
    const own = (world.cell ** 3 / world.full) / ((4 / 3) * Math.PI * radius ** 3);
    const [slow, sky] = this.balls ? [light(colors.s1), [1, 1, 1]] : [light(dark ? "#1d6fb8" : "#2f8fd0"), dark ? [0.25, 0.32, 0.42] : [0.85, 0.93, 1]];
    this.card.write(this.look, new Float32Array([
      ...shift.map((v) => v - world.corner), world.cell, ...slow, radius, ...light("#eaf6ff"), 2 * radius * own, 0.85, 0.3, 0.16, 1, ...sky, world.full,
    ]));
  }

  resize(width, height) {
    const { device } = this.card;
    for (const texture of this.textures ?? []) texture.destroy();
    this.textures = [];
    const make = (format, part = 1) => {
      const texture = device.createTexture({ size: [Math.ceil(width / part), Math.ceil(height / part)], format, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING });
      this.textures.push(texture);
      return texture.createView();
    };
    this.picture = make(this.scene.format);
    [this.a, this.b] = [make("r32float"), make("r32float")];
    this.near = make(DEPTH);
    this.amount = make("rgba16float", 2);
    const smooth = (from, way) => device.createBindGroup({
      layout: this.smoothLayout, entries: [from, { buffer: this.look }, { buffer: this.ways[way] }].map((resource, binding) => ({ binding, resource })),
    });
    this.rounds = [[smooth(this.a, 0), this.b], [smooth(this.b, 1), this.a]];
    this.all = device.createBindGroup({
      layout: this.finishLayout,
      entries: [this.a, { buffer: this.look }, { buffer: this.ways[0] }, this.picture, this.amount, this.scene.depth.createView(), this.sampler].map((resource, binding) => ({ binding, resource })),
    });
  }

  shadow(pass) {
    pass.setPipeline(this.dark);
    pass.setBindGroup(1, this.groups[this.world.turn]);
    pass.draw(6, this.world.count);
  }

  draw(pass) {
    if (!this.balls) return;
    pass.setPipeline(this.lit);
    pass.setBindGroup(1, this.groups[this.world.turn]);
    pass.draw(6, this.world.count);
  }

  /** Balls are drawn with everything else. Only water needs the picture behind it. */
  get finish() {
    return this.balls ? null : this.pour;
  }

  pour(encoder, screen) {
    const { world, groups } = this;
    const run = (pipeline, group, view, { count = 1, depth } = {}) => {
      const pass = encoder.beginRenderPass({
        colorAttachments: [{ view, loadOp: "clear", storeOp: "store" }],
        ...(depth ? { depthStencilAttachment: { view: depth, depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "discard" } } : {}),
      });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, this.scene.darkGroup);
      pass.setBindGroup(1, group);
      pass.draw(6, count);
      pass.end();
    };
    run(this.front, groups[world.turn], this.a, { count: world.count, depth: this.near });
    run(this.thick, groups[world.turn], this.amount, { count: world.count });
    for (let i = 0; i < 3; i++) for (const [group, target] of this.rounds) run(this.smooth, group, target);
    run(this.last, this.all, screen);
  }

  destroy() {
    for (const texture of this.textures ?? []) texture.destroy();
  }
}
