// The bodies of a `WorldLab` with one light and real shadows. They work with `pullable` of
// joint-scene.js, too.

import { colors, mix } from "./view.js";
import { add, axisAngle, cross, multiply, normalize, rotate } from "./math.js";
import { PROJECT, program } from "./surface.js";
import { FROM_SUN, LitScene, SHADED, unit } from "./lit-scene.js";
import { solid } from "./solids.js";

const PLACED = `
uniform mat3 turn;
uniform vec3 at;
in vec3 position, normal;
vec3 placed() { return turn * position + at; }`;
const BODY = [`${PROJECT}${PLACED}
out vec3 place, facing;
void main() {
  place = placed();
  facing = turn * normal;
  gl_Position = project(place);
}`, `#version 300 es
precision highp float;
uniform mat3 look;
uniform vec3 sun, skin;
uniform float cover, bias;
in vec3 place, facing;
out vec4 pixel;
${SHADED}
void main() {
  vec3 eye = vec3(0.0, 0.0, 1.0) * look;
  vec3 n = normalize(facing);
  if (cover < 1.0 && dot(n, eye) < 0.0) n = -n;
  float light = lightAt(place + bias * n);
  float lit = max(0.0, dot(n, sun)) * light;
  float shine = pow(max(0.0, dot(n, normalize(sun + eye))), 40.0) * light;
  vec3 color = skin * (vec3(0.5, 0.52, 0.56) + 0.1 * n.y + vec3(0.6, 0.58, 0.53) * lit) + 0.16 * shine;
  pixel = vec4(min(color, 1.0), 1.0) * cover;
}`];
const DARK = [`#version 300 es
precision highp float;
${FROM_SUN}${PLACED}
void main() { gl_Position = fromSun(placed()); }`, `#version 300 es
precision mediump float;
void main() {}`];
const EDGE = [`${PROJECT}${PLACED}
void main() { gl_Position = project(placed()); }`, `#version 300 es
precision mediump float;
uniform vec3 skin;
out vec4 pixel;
void main() { pixel = vec4(skin, 1.0); }`];

/** A mesh of loose triangles, nine numbers each. Equal corners become one, so that round things look round. */
export function weld(flat) {
  const [points, triangles, known] = [[], [], new Map()];
  for (let i = 0; i < flat.length; i += 3) {
    const p = [flat[i], flat[i + 1], flat[i + 2]];
    const key = p.map((v) => Math.round(v * 2e4)).join();
    if (!known.has(key)) known.set(key, points.push(p) - 1);
    triangles.push(known.get(key));
  }
  return solid(points, triangles);
}

export class WorldScene extends LitScene {
  /** `low` and `high` are the part of the world with light and floor, in meters. */
  constructor(view, box) {
    super(view, box);
    this.lab = null;
    this.bodies = [];
    this.meshes = new Map();
    if (!this.gl) return;
    [this.body, this.dark, this.edge] = [BODY, DARK, EDGE].map((s) => program(this.gl, s, ["position", "normal"]));
  }

  /** Starts over with an empty world. */
  load(lab) {
    this.bodies.forEach(({ mesh }) => mesh && this.free(mesh));
    this.lab?.free();
    this.lab = lab;
    this.bodies = [];
    return this;
  }

  /** Gives a color to all bodies that the world has and this scene does not know yet. `null` hides them. */
  dress(color, mass = 1, options = {}) {
    for (let i = this.bodies.length; i < this.lab.bodyCount(); i++) {
      const skin = color === null ? [] : this.lab.skin(i);
      if (!skin.length) {
        this.bodies.push({ mass: 0, line: [[0, 0, 0], [0, 0, 0]], size: 0 });
        continue;
      }
      const mesh = weld(skin);
      const reach = [0, 1, 2].map((k) => Math.max(...mesh.points.map((p) => Math.abs(p[k]))));
      const long = reach.indexOf(Math.max(...reach));
      const size = Math.max(...reach.filter((_, k) => k !== long));
      const end = [0, 1, 2].map((k) => (k === long ? Math.max(0, reach[k] - size) : 0));
      this.bodies.push({ mesh, color, mass, size, reach, line: [end.map((v) => -v), end], ...options });
    }
    return this.bodies.length - 1;
  }

  /** Adds a floor without end. */
  floor(height = 0) {
    this.lab.addFloor(height);
    return this.dress("shape", 0);
  }

  /** Adds a body and returns its number. `kind` and `size` are those of `addBody`. */
  add(kind, size, at, { mass = 0, color = mass ? "s1" : "shape", turn = [], friction, bounce = 0, ...options } = {}) {
    const body = this.lab.addBody(kind, size, at, turn, mass);
    if (friction !== undefined) this.lab.setSurface(body, friction, bounce);
    this.dress(color, mass, options);
    return body;
  }

  /** Place and orientation of all bodies. */
  places() {
    const flat = this.lab.poses();
    return this.bodies.map((_, i) => ({ at: [...flat.subarray(7 * i, 7 * i + 3)], turn: [...flat.subarray(7 * i + 3, 7 * i + 7)] }));
  }

  /** A mesh that `make` builds once, for things that are not bodies. */
  shape(name, make) {
    if (!this.meshes.has(name)) this.meshes.set(name, make());
    return this.meshes.get(name);
  }

  /** The mesh of a body that is not in the world. `kind` and `size` are those of `addBody`. */
  part(kind, size) {
    return this.shape(`${kind} ${size}`, () => {
      const lab = new this.lab.constructor();
      const mesh = weld(lab.skin(lab.addBody(kind, size, [0, 0, 0], [], 1)));
      lab.free();
      return mesh;
    });
  }

  free(mesh) {
    if (!mesh.arrays) return;
    mesh.arrays.forEach(({ array, buffer }) => (this.gl?.deleteVertexArray(array), this.gl?.deleteBuffer(buffer)));
    mesh.arrays = null;
  }

  send(mesh, which) {
    const { gl } = this;
    mesh.arrays ??= [[mesh.faces, 7], [mesh.lines, 3]].map(([data, numbers]) => {
      const [array, buffer] = [gl.createVertexArray(), gl.createBuffer()];
      gl.bindVertexArray(array);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      for (const [slot, start] of [[0, 0], [1, 12]].slice(0, numbers > 3 ? 2 : 1)) {
        gl.enableVertexAttribArray(slot);
        gl.vertexAttribPointer(slot, 3, gl.FLOAT, false, 4 * numbers, start);
      }
      return { array, buffer, count: data.length / numbers };
    });
    const { array, count } = mesh.arrays[which];
    gl.bindVertexArray(array);
    gl.drawArrays(which ? gl.LINES : gl.TRIANGLES, 0, count);
  }

  /**
   * Draws all bodies, whose meshes may have an own `spin`, and `extra` things:
   * `{ mesh, at, turn, color, cover }`, where a `cover` below 1 is see-through. `colorOf(body)` may
   * give another color, and `null` hides the body. `lines` draw themselves: `cast()` the shadow,
   * `show()` the lines, and `paint(view)` without WebGL.
   */
  render({ extra = [], colorOf, lines = [] } = {}) {
    const items = [];
    this.places().forEach(({ at, turn }, i) => {
      const { mesh, color, spin, cover = 1 } = this.bodies[i];
      const own = colorOf?.(i);
      if (mesh && own !== null) items.push({ mesh, at, turn: spin ? multiply(turn, spin) : turn, color: own ?? colors[color] ?? color, cover });
    });
    items.push(...extra);
    this.hand();
    if (!this.gl) {
      lines.forEach((line) => line.paint(this.view));
      return this.paint(items);
    }
    const { gl } = this;
    const solidItems = items.filter(({ cover = 1 }) => cover >= 1);
    const clear = items.filter(({ cover = 1 }) => cover < 1);
    const put = (at, { mesh, at: place = [0, 0, 0], turn = [1, 0, 0, 0] }, which = 0) => {
      gl.uniformMatrix3fv(at.turn, false, [[1, 0, 0], [0, 1, 0], [0, 0, 1]].flatMap((axis) => rotate(turn, axis)));
      gl.uniform3fv(at.at, place);
      this.send(mesh, which);
    };
    this.draw(() => {
      const at = this.use(this.dark);
      for (const item of solidItems) put(at, item);
      lines.forEach((line) => line.cast());
    }, () => {
      const at = this.use(this.body);
      gl.uniform1f(at.bias, 0.0012 * Math.hypot(...this.wide));
      gl.uniform1f(at.cover, 1);
      // Faces go back a little, so that their edges are in front of them but not of thin things.
      gl.enable(gl.POLYGON_OFFSET_FILL);
      gl.polygonOffset(1.5, 2);
      for (const item of solidItems) {
        gl.uniform3fv(at.skin, unit(item.color));
        put(at, item);
      }
      gl.disable(gl.POLYGON_OFFSET_FILL);
      const edge = this.use(this.edge);
      gl.uniform1f(edge.lift, 0.00004);
      for (const item of solidItems) {
        gl.uniform3fv(edge.skin, unit(mix(item.color, "#000000", 0.42)));
        put(edge, item, 1);
      }
      lines.forEach((line) => line.show());
      if (!clear.length) return;
      this.use(this.body);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      for (const item of clear) {
        gl.uniform1f(at.cover, item.cover);
        gl.uniform3fv(at.skin, unit(item.color));
        put(at, item);
      }
      gl.depthMask(true);
      gl.bindVertexArray(null);
    });
  }

  hand() {
    const hand = this.lab.hand();
    if (!hand.length) return;
    const [from, to] = [[...hand.subarray(0, 3)], [...hand.subarray(3, 6)]];
    this.view.line(from, to, colors.ink, 2, { dash: [4, 4], lift: 50 });
    this.view.dot(from, 5, colors.ink, { lift: 51 });
    this.view.dot(to, 5, colors.ink, { lift: 51 });
  }

  /** Without WebGL, the view sorts the triangles. */
  paint(items) {
    for (const { mesh, at = [0, 0, 0], turn = [1, 0, 0, 0], color } of items) {
      this.view.mesh(mesh.points.map((p) => add(rotate(turn, p), at)), mesh.triangles, color, { edges: false });
    }
  }
}

/** The turn that brings the y axis to a direction. */
export function toward(way) {
  const to = normalize(way);
  const axis = cross([0, 1, 0], to);
  const sin = Math.hypot(...axis);
  if (sin < 1e-6) return to[1] > 0 ? [1, 0, 0, 0] : [0, 1, 0, 0];
  return axisAngle(axis, Math.atan2(sin, to[1]));
}

/** Steps of the same length, however long a frame is. Returns how many steps are due. */
export function clock(step = 1 / 60) {
  let left = 0;
  return (dt) => {
    left = Math.min(left + dt, 4 * step);
    const due = Math.floor(left / step + 1e-6);
    left -= due * step;
    return due;
  };
}
