// A body out of pieces that can come apart: see-through glass, glazed ceramics or metal. All pieces are
// one mesh, and a texture has the place and the turn of each. The sides between two pieces stay hidden
// until the bond between them breaks.

import { colors } from "./view.js";
import { add, cross, dot, normalize, rotate, sub } from "./math.js";
import { PROJECT, program } from "./surface.js";
import { FROM_SUN, LitScene, SHADED, unit } from "./lit-scene.js";
import { sphere } from "./cloth-skin.js";
import { solid } from "./solids.js";
import { boxShape } from "./shapes.js";

const NUMBERS = 8;
/** Sides that meet at a smaller angle look like one smooth surface. */
const SMOOTH = Math.cos((32 * Math.PI) / 180);
const STYLES = { glass: 0, ceramic: 1, metal: 2 };

const POSED = `
uniform highp sampler2D poses, loads;
in vec3 position, normal;
in vec2 owner;  // the piece, and the bond behind this side or -1
vec4 row(int k) { return texelFetch(poses, ivec2(k, int(owner.x)), 0); }
vec3 turned(vec3 v) {
  vec4 q = row(1);
  return v + 2.0 * cross(q.yzw, cross(q.yzw, v) + q.x * v);
}
bool hidden() { return owner.y >= 0.0 && texelFetch(loads, ivec2(int(owner.y), 0), 0).r >= 0.0; }
const vec4 NOWHERE = vec4(2.0, 2.0, 2.0, 1.0);`;

const BODY = [`${PROJECT}${POSED}
out vec3 place, facing;
flat out float inner, load;
void main() {
  place = turned(position) + row(0).xyz;
  facing = turned(normal);
  inner = float(owner.y >= 0.0);
  load = row(0).w;
  gl_Position = hidden() ? NOWHERE : project(place);
}`, `#version 300 es
precision highp float;
uniform mat3 look;
uniform vec3 sun, skin, core, hot;
uniform int style;
uniform float heat;
in vec3 place, facing;
flat in float inner, load;
out vec4 pixel;
${SHADED}
void main() {
  vec3 eye = vec3(0.0, 0.0, 1.0) * look;
  vec3 n = normalize(facing);
  bool glass = style == 0;
  if (glass && dot(n, eye) < 0.0) n = -n;
  float light = lightAt(place + 0.0006 * n);
  float lit = max(0.0, dot(n, sun)) * light;
  float shine = max(0.0, dot(n, normalize(sun + eye))) * light;
  vec3 color = mix(skin, core, inner);
  float glow = heat * smoothstep(0.02, 0.9, load);
  color = mix(color, hot, 0.85 * glow);
  if (glass) {
    float edge = pow(1.0 - abs(dot(n, eye)), 2.5);
    float strong = pow(shine, 90.0);
    float cover = clamp(0.13 + 0.5 * edge + 0.28 * inner + 0.6 * glow + strong, 0.0, 0.95);
    pixel = vec4(color * (0.72 + 0.28 * lit) + strong, 1.0) * cover;
    return;
  }
  float metal = float(style == 2);
  color *= vec3(0.44, 0.47, 0.52) + 0.1 * n.y + vec3(0.68, 0.66, 0.6) * lit;
  color += (1.0 - 0.8 * inner * (1.0 - metal)) * mix(0.35 * pow(shine, 70.0), 0.4 * pow(shine, 14.0), metal);
  pixel = vec4(min(color, 1.0), 1.0);
}`];

const DARK = [`#version 300 es
precision highp float;
${FROM_SUN}${POSED}
void main() { gl_Position = fromSun(turned(position) + row(0).xyz); }`, `#version 300 es
precision mediump float;
void main() {}`];

const LINE = [`${PROJECT}${POSED}
void main() { gl_Position = hidden() ? NOWHERE : project(turned(position) + row(0).xyz); }`, `#version 300 es
precision mediump float;
uniform vec4 ink;
out vec4 pixel;
void main() { pixel = vec4(ink.rgb * ink.a, ink.a); }`];

/** Triangles and lines of all pieces, from what the simulation tells at the start. */
function build({ triangles, owners, poses }) {
  const count = owners.length / 2;
  const at = (k) => [triangles[3 * k], triangles[3 * k + 1], triangles[3 * k + 2]];
  const world = (piece, p) => {
    const pose = [...poses.subarray(8 * piece, 8 * piece + 8)];
    return add(rotate(pose.slice(4), p), pose.slice(0, 3));
  };
  const name = (p) => p.map((v) => Math.round(v * 2e5)).join();
  // The surface of the body looks smooth from piece to piece, so equal corners share a normal.
  const wide = [];
  const around = new Map();
  for (let i = 0; i < count; i++) {
    const t = [at(3 * i), at(3 * i + 1), at(3 * i + 2)];
    wide.push(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    if (owners[2 * i + 1] >= 0) continue;
    for (const p of t) {
      const key = name(world(owners[2 * i], p));
      around.set(key, [...(around.get(key) ?? []), i]);
    }
  }
  const flat = wide.map((n) => (Math.hypot(...n) > 0 ? normalize(n) : [0, 1, 0]));
  const faces = new Float32Array(3 * NUMBERS * count);
  const beside = new Map();
  const lines = [];
  for (let i = 0; i < count; i++) {
    const owner = [owners[2 * i], owners[2 * i + 1]];
    for (let k = 0; k < 3; k++) {
      const p = at(3 * i + k);
      let n = flat[i];
      if (owner[1] < 0) {
        const near = around.get(name(world(owner[0], p))).filter((j) => dot(flat[j], flat[i]) > SMOOTH);
        n = normalize(near.reduce((sum, j) => add(sum, wide[j]), [0, 0, 0]));
      }
      faces.set([...p, ...n, ...owner], NUMBERS * (3 * i + k));
      // An edge that only one triangle of a side has is at the border of this side.
      const q = at(3 * i + ((k + 1) % 3));
      const key = `${owner} ${[name(p), name(q)].sort()}`;
      if (beside.has(key)) beside.delete(key);
      else if (owner[1] >= 0) beside.set(key, [p, q, owner]);
    }
  }
  for (const [p, q, owner] of beside.values()) lines.push(...p, 0, 0, 0, ...owner, ...q, 0, 0, 0, ...owner);
  return { faces, lines: new Float32Array(lines) };
}

export class Shards extends LitScene {
  constructor(view, box) {
    super(view, box);
    const { gl } = this;
    if (!gl) return;
    const inputs = ["position", "normal", "owner"];
    [this.body, this.dark, this.line] = [BODY, DARK, LINE].map((sources) => program(gl, sources, inputs));
    this.meshes = [0, 1, 2].map(() => ({ array: gl.createVertexArray(), buffer: gl.createBuffer(), count: 0 }));
    this.tables = [0, 1].map(() => gl.createTexture());
  }

  /** Takes over the pieces of a new body. `radius` is the one of the ball, and `posts` are steel boxes: middle and half size. */
  load(shape, radius, posts = []) {
    const { gl } = this;
    this.pieces = shape.poses.length / 8;
    this.bonds = shape.loads.length;
    /** The two pieces of each bond. */
    this.ends = Array.from({ length: this.bonds }, () => []);
    for (let i = 0; i < shape.owners.length; i += 2) {
      const ends = this.ends[shape.owners[i + 1]];
      if (ends && !ends.includes(shape.owners[i])) ends.push(shape.owners[i]);
    }
    const { faces, lines } = build(shape);
    const steel = [];
    const put = (mesh, owner, place) => {
      for (let i = 0; i < mesh.faces.length; i += 7) {
        const p = mesh.faces.subarray(i, i + 6);
        steel.push(...place.map((v, k) => v + p[k]), p[3], p[4], p[5], owner, -1);
      }
    };
    put(sphere(radius, 16, 32), this.pieces, [0, 0, 0]);
    for (const { middle, half } of posts) {
      const { points, triangles } = boxShape(half);
      put(solid(points, triangles), this.pieces + 1, middle);
    }
    this.shape = shape;
    if (!gl) return;
    [faces, lines, new Float32Array(steel)].forEach((data, i) => {
      const mesh = this.meshes[i];
      mesh.count = data.length / NUMBERS;
      gl.bindVertexArray(mesh.array);
      gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      [[3, 0], [3, 12], [2, 24]].forEach(([size, start], slot) => {
        gl.enableVertexAttribArray(slot);
        gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 4 * NUMBERS, start);
      });
    });
    gl.bindVertexArray(null);
  }

  /** `ball` has its place and orientation, or is empty. `heat` shows the load of each piece, from 0 to 1. */
  render({ poses, loads, ball, material, heat = 0, skin, core }) {
    const { gl, view } = this;
    if (!gl) return this.paint(poses, skin);
    const rows = this.pieces + 2;
    const table = new Float32Array(8 * rows);
    table.set(poses);
    loads.forEach((load, k) => {
      for (const i of this.ends[k]) table[8 * i + 3] = Math.max(table[8 * i + 3], load);
    });
    // Without a ball, it waits below the floor, where nobody sees it.
    const [x, y, z, ...turn] = ball.length ? ball : [0, -99, 0, 1, 0, 0, 0];
    table.set([x, y, z, 0, ...turn.slice(0, 4), 0, 0, 0, 0, 1, 0, 0, 0], 8 * this.pieces);
    [[table, gl.RGBA32F, gl.RGBA, 2, rows], [loads, gl.R32F, gl.RED, this.bonds, 1]].forEach(([data, inside, format, wide, high], k) => {
      gl.activeTexture(gl.TEXTURE1 + k);
      gl.bindTexture(gl.TEXTURE_2D, this.tables[k]);
      gl.texImage2D(gl.TEXTURE_2D, 0, inside, wide, high, 0, format, gl.FLOAT, data);
      for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.NEAREST);
    });
    gl.activeTexture(gl.TEXTURE0);
    const [faces, lines, steel] = this.meshes;
    const put = (mesh, kind = gl.TRIANGLES) => {
      gl.bindVertexArray(mesh.array);
      gl.drawArrays(kind, 0, mesh.count);
    };
    const begin = (shader) => {
      const at = this.use(shader);
      gl.uniform1i(at.poses, 1);
      gl.uniform1i(at.loads ?? null, 2);
      return at;
    };
    const glass = material === "glass";
    this.draw(() => {
      begin(this.dark);
      put(faces);
      put(steel);
    }, () => {
      const at = begin(this.body);
      gl.uniform3fv(at.hot, unit(colors.s2));
      gl.uniform1i(at.style, STYLES.metal);
      gl.uniform1f(at.heat, 0);
      gl.uniform3fv(at.skin, unit("#7f8b99"));
      gl.uniform3fv(at.core, unit("#7f8b99"));
      put(steel);
      gl.uniform1i(at.style, STYLES[material]);
      gl.uniform1f(at.heat, heat);
      gl.uniform3fv(at.skin, unit(skin));
      gl.uniform3fv(at.core, unit(core));
      if (glass) {
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.depthMask(false);
      }
      put(faces);
      const line = begin(this.line);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.uniform1f(line.lift, 0.0008);
      gl.uniform4fv(line.ink, glass ? [...unit(core).map((v) => 0.55 * v), 0.6] : [0.1, 0.1, 0.12, 0.65]);
      put(lines, gl.LINES);
      gl.depthMask(true);
      gl.bindVertexArray(null);
    }, glass ? 0.14 : 0.38);
  }

  /** Without WebGL: all triangles, sorted by the view. */
  paint(poses, skin) {
    const { triangles, owners } = this.shape;
    for (let i = 0; i < owners.length / 2; i++) {
      if (owners[2 * i + 1] >= 0) continue;
      const pose = [...poses.subarray(8 * owners[2 * i], 8 * owners[2 * i] + 8)];
      const corner = (k) => add(rotate(pose.slice(4), [...triangles.subarray(9 * i + 3 * k, 9 * i + 3 * k + 3)]), pose.slice(0, 3));
      this.view.polygon([corner(0), corner(1), corner(2)], { fill: skin });
    }
  }
}
