// Boxes and round pillars that only stand there, for example the frame of a tank.

import { rgb } from "../view.js";
import { LIT, SHARED } from "./scene.js";

const SIDES = 48; // of a pillar
const MOST = 32;

const PROP = `
struct Prop {
  place: vec4f,  // and 1 for a pillar
  half: vec4f,
  color: vec4f,
}
@group(1) @binding(0) var<storage, read> props: array<Prop>;

struct Side {
  @builtin(position) at: vec4f,
  @location(0) place: vec3f,
  @location(1) normal: vec3f,
  @location(2) @interpolate(flat) color: vec3f,
}

fn on_box(k: u32) -> array<vec3f, 2> {
  let side = k / 6u;
  let c = corner(k % 6u);
  var normal = vec3f();
  normal[side % 3u] = select(1.0, -1.0, side > 2u);
  var place = normal;
  place[(side + 1u) % 3u] = c.x;
  place[(side + 2u) % 3u] = c.y;
  return array<vec3f, 2>(place, normal);
}

fn on_pillar(k: u32) -> array<vec3f, 2> {
  let wedge = k / 9u;
  let i = k % 9u;
  let c = corner(i % 6u);
  let turn = f32(wedge + u32(select(c.x, f32(i == 7u), i > 5u) > 0.0)) * ${(2 * Math.PI) / SIDES};
  let out = vec3f(cos(turn), 0.0, sin(turn));
  if (i < 6u) {
    return array<vec3f, 2>(out + vec3f(0.0, c.y, 0.0), out);
  }
  return array<vec3f, 2>(select(out, vec3f(), i == 8u) + vec3f(0.0, 1.0, 0.0), vec3f(0.0, 1.0, 0.0));
}

fn side_of(k: u32, i: u32) -> array<vec3f, 2> {
  let prop = props[i];
  if (prop.place.w < 0.5 && k > 35u) { return array<vec3f, 2>(); }
  var side = on_box(k);
  if (prop.place.w > 0.5) { side = on_pillar(k); }
  return array<vec3f, 2>(prop.place.xyz + prop.half.xyz * side[0], side[1]);
}
`;

const LOOK = `${SHARED}${LIT}${PROP}
@vertex fn prop_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> Side {
  let side = side_of(k, i);
  return Side(to_screen(side[0]), side[0], side[1], props[i].color.rgb);
}
@fragment fn prop_color(side: Side) -> @location(0) vec4f {
  return vec4f(screen_color(lit(side.color, side.place, normalize(side.normal), 0.1)), 1.0);
}`;

const DARK = `${SHARED}${PROP}
@vertex fn prop_corner(@builtin(vertex_index) k: u32, @builtin(instance_index) i: u32) -> @builtin(position) vec4f {
  return eye.sun_look * vec4f(side_of(k, i)[0], 1.0);
}
@fragment fn prop_color() {}`;

export class Props {
  constructor(scene) {
    const { card } = scene;
    const { VERTEX, FRAGMENT } = GPUShaderStage;
    this.card = card;
    this.buffer = card.buffer(48 * MOST);
    const more = card.device.createBindGroupLayout({ entries: [{ binding: 0, visibility: VERTEX | FRAGMENT, buffer: { type: "read-only-storage" } }] });
    this.group = card.device.createBindGroup({ layout: more, entries: [{ binding: 0, resource: { buffer: this.buffer } }] });
    this.lit = scene.pipeline(LOOK, "prop", { more });
    this.dark = scene.pipeline(DARK, "prop", { more, dark: true });
    this.count = 0;
  }

  /** `list` has `{ place, half, color, round }`. */
  set(list) {
    this.count = list.length;
    this.corners = list.some(({ round }) => round) ? 9 * SIDES : 36;
    this.card.write(this.buffer, new Float32Array(list.flatMap(({ place, half, color, round }) => [...place, Number(Boolean(round)), ...half, 0, ...rgb(color).map((v) => (v / 255) ** 2.2), 1])));
  }

  all(pass, pipeline) {
    if (!this.count) return;
    pass.setPipeline(pipeline);
    pass.setBindGroup(1, this.group);
    pass.draw(this.corners, this.count);
  }

  shadow(pass) {
    this.all(pass, this.dark);
  }

  draw(pass) {
    this.all(pass, this.lit);
  }

  destroy() {
    this.buffer.destroy();
  }
}
