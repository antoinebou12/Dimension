// Draws the balls and boxes of `physics::gpu::GpuRigid`, straight from the buffers in which they move.

import { colors, mix } from "../view.js";
import { LIT, SHARED, light } from "./scene.js";

const BODIES = `
struct Body {
  place: vec3f,
  lightness: f32,
  turn: vec4f,
  speed: vec3f,
  spin: vec3f,
}
struct Looks {
  how: vec4f,  // 1 to show the speed, and how high the walls look
  slow: vec4f,
  fast: vec4f,
  colors: array<vec4f, 8>,
}
@group(1) @binding(0) var<storage, read> bodies: array<Body>;
@group(1) @binding(1) var<storage, read> shapes: array<vec4f>;
@group(1) @binding(2) var<storage, read> kinds: array<u32>;
@group(1) @binding(3) var<uniform> looks: Looks;

fn rotate(q: vec4f, v: vec3f) -> vec3f {
  let t = 2.0 * cross(q.xyz, v);
  return v + q.w * t + cross(q.xyz, t);
}

fn color_of(i: u32) -> vec3f {
  if (looks.how.x > 0.5 && bodies[i].lightness > 0.0) {
    return mix(looks.slow.rgb, looks.fast.rgb, 1.0 - exp(-0.35 * length(bodies[i].speed)));
  }
  let own = f32((i * 2654435761u) >> 24u) / 255.0;
  return looks.colors[kinds[i]].rgb * (0.82 + 0.32 * own);
}

struct Side {
  @builtin(position) at: vec4f,
  @location(0) place: vec3f,
  @location(1) @interpolate(flat) normal: vec3f,
  @location(2) @interpolate(flat) color: vec3f,
  @location(3) across: vec4f,
}

/** Walls look lower than they are, so that nothing hides behind them. */
fn cut(i: u32, place: vec3f) -> vec3f {
  return select(place, min(place, vec3f(1e9, looks.how.y, 1e9)), bodies[i].lightness == 0.0);
}

/** The square of side i / 6, in the frame of the box. */
fn side_of(corner_index: u32) -> array<vec3f, 3> {
  let side = corner_index / 6u;
  let c = corner(corner_index % 6u);
  var normal = vec3f();
  var u = vec3f();
  var v = vec3f();
  let way = select(1.0, -1.0, side > 2u);
  normal[side % 3u] = way;
  u[(side + 1u) % 3u] = way * c.x;
  v[(side + 2u) % 3u] = c.y;
  return array<vec3f, 3>(normal, normal + u + v, vec3f(c, f32(side % 3u)));
}
`;

const BOX = `${SHARED}${LIT}${BODIES}
@vertex fn box_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Side {
  let side = side_of(k);
  let half = shapes[i].xyz;
  let place = cut(i, bodies[i].place + rotate(bodies[i].turn, side[1] * half));
  let axis = u32(side[2].z);
  let wide = vec2f(half[(axis + 1u) % 3u], half[(axis + 2u) % 3u]);
  return Side(to_screen(place), place, rotate(bodies[i].turn, side[0]), color_of(i), vec4f(side[2].xy * wide, wide));
}
@fragment fn box_color(side: Side) -> @location(0) vec4f {
  // Darker edges, so that boxes of one color stay apart.
  let rim = side.across.zw - abs(side.across.xy);
  let edge = smoothstep(0.0, 0.05, min(rim.x, rim.y));
  return vec4f(screen_color(lit(side.color * (0.72 + 0.28 * edge), side.place, side.normal, 0.06)), 1.0);
}`;

const BOX_SHADOW = `${SHARED}${BODIES}
@vertex fn box_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
  return eye.sun_look * vec4f(cut(i, bodies[i].place + rotate(bodies[i].turn, side_of(k)[1] * shapes[i].xyz)), 1.0);
}
@fragment fn box_color() {}`;

const BALL = `${SHARED}${LIT}${BODIES}
struct Card {
  @builtin(position) at: vec4f,
  @location(0) place: vec3f,
  @location(1) @interpolate(flat) i: u32,
}
struct Seen {
  @location(0) color: vec4f,
  @builtin(frag_depth) depth: f32,
}
@vertex fn ball_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Card {
  let c = corner(k) * shapes[i].x * 1.08;
  let place = bodies[i].place + c.x * eye.right.xyz + c.y * eye.up.xyz;
  return Card(to_screen(place), place, i);
}
@fragment fn ball_color(card: Card) -> Seen {
  let radius = shapes[card.i].x;
  let middle = bodies[card.i].place;
  let way = normalize(card.place - eye.place.xyz);
  let to = middle - eye.place.xyz;
  let aside = length(to - dot(to, way) * way);
  let edge = clamp((radius - aside) / max(fwidth(aside), 1e-6) + 0.5, 0.0, 1.0);
  if (edge <= 0.0) { discard; }
  let far = hit_ball(eye.place.xyz, way, middle, radius);
  let place = eye.place.xyz + way * select(dot(to, way), far, far > 0.0);
  let normal = normalize(place - middle);
  let q = bodies[card.i].turn;
  let own = rotate(vec4f(-q.xyz, q.w), normal);
  // A stripe shows how the ball rolls.
  let stripe = smoothstep(0.3, 0.3 - fwidth(own.y) - 1e-4, abs(own.y));
  let color = mix(color_of(card.i), vec3f(0.85), 0.75 * stripe);
  let at = to_screen(place);
  return Seen(vec4f(screen_color(lit(color, place, normal, 0.35)), edge), at.z / at.w);
}`;

const BALL_SHADOW = `${SHARED}${BODIES}
struct Card {
  @builtin(position) at: vec4f,
  @location(0) c: vec2f,
  @location(1) @interpolate(flat) radius: f32,
}
@vertex fn ball_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Card {
  let c = corner(k);
  var at = eye.sun_look * vec4f(bodies[i].place, 1.0);
  return Card(at + vec4f(c * shapes[i].x / eye.sun.w, 0.0, 0.0), c, shapes[i].x);
}
@fragment fn ball_color(card: Card) -> @builtin(frag_depth) f32 {
  let left = 1.0 - dot(card.c, card.c);
  if (left < 0.0) { discard; }
  return card.at.z - sqrt(left) * card.radius / (2.0 * eye.sun.w);
}`;

export class Bodies {
  /** `bodies` and `shapes` are on the card. `parts` are `{ ball, first, count }`: ranges with one shape. */
  constructor(scene, { bodies, shapes, kinds, parts, edge }) {
    const { card } = scene;
    const { device } = card;
    Object.assign(this, { card, parts, edge, speed: false });
    this.looks = card.uniform(new Float32Array(44));
    const { VERTEX, FRAGMENT } = GPUShaderStage;
    const storage = { type: "read-only-storage" };
    const more = device.createBindGroupLayout({
      entries: [0, 1, 2, 3].map((binding) => ({ binding, visibility: VERTEX | FRAGMENT, buffer: binding < 3 ? storage : {} })),
    });
    this.kinds = card.buffer(kinds);
    this.group = device.createBindGroup({
      layout: more,
      entries: [bodies, shapes, this.kinds, this.looks].map((buffer, binding) => ({ binding, resource: { buffer } })),
    });
    const four = (box, ball, dark) => [scene.pipeline(box, "box", { more, dark }), scene.pipeline(ball, "ball", { more, dark, smooth: !dark })];
    this.lit = four(BOX, BALL, false);
    this.dark = four(BOX_SHADOW, BALL_SHADOW, true);
    this.paint();
  }

  /** Takes the colors of the page. */
  paint() {
    const palette = [colors.shape, colors.s1, colors.s2, colors.s3, mix(colors.s1, "#ffffff", 0.45), mix(colors.s2, "#ffffff", 0.4), "#e8c14a", "#3a4250"];
    const flat = [[Number(this.speed), this.edge, 0], light(colors.s1), light("#ffd84d"), ...palette.map(light)];
    this.card.write(this.looks, new Float32Array(flat.flatMap((c) => [...c, 1])));
  }

  all(pass, pipelines) {
    pass.setBindGroup(1, this.group);
    for (const { ball, first, count } of this.parts) {
      if (!count) continue;
      pass.setPipeline(pipelines[Number(ball)]);
      pass.draw(ball ? 6 : 36, count, 0, first);
    }
  }

  shadow(pass) {
    this.all(pass, this.dark);
  }

  draw(pass) {
    this.all(pass, this.lit);
  }

  destroy() {
    this.kinds.destroy();
  }
}
