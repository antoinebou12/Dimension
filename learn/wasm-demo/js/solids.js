// Solid meshes with a depth buffer, drawn with WebGL below the lines and labels of a `View`.
//
// `View` paints triangles from far to near, which needs small and even ones. After a cut, one
// triangle can be as long as the whole shape, so here every pixel decides what is in front.

import { LIGHT, colors, mix, rgb } from "./view.js";
import { add, cross, dot, normalize, rotate, sub } from "./math.js";

const VERTEX = `
attribute vec3 position, normal;
attribute float cut;
uniform mat3 turn, look;
uniform vec3 place, middle;
uniform mediump vec3 light; // The same precision as in the other shader, or they do not link.
uniform vec3 frame;   // pixels to clip space for x and y, and the distance of the eye
uniform float lift, shadow;
varying vec3 facing;
varying float inner;
void main() {
  vec3 p = turn * position + place;
  p -= shadow * light * (p.y / light.y);
  vec3 v = look * (p - middle);
  float k = max(1.0 - v.z / frame.z, 0.05);
  gl_Position = vec4(v.xy * frame.xy, 1.0339 * k - 0.1017 - lift * k, k);
  facing = turn * normal;
  inner = cut;
}`;
const FRAGMENT = `
precision mediump float;
uniform vec3 skin, core, light;
uniform float plain;
varying vec3 facing;
varying float inner;
void main() {
  vec3 color = inner > 0.5 ? core : skin;
  float lit = dot(normalize(facing), light);
  vec3 shaded = lit > 0.0 ? mix(color, vec3(1.0), 0.22 * lit) : mix(color, vec3(0.0), -0.3 * lit);
  gl_FragColor = vec4(plain > 0.5 ? skin : shaded, 1.0);
}`;
/** Faces that meet at a smaller angle than this look like one smooth surface. */
const SMOOTH = Math.cos((32 * Math.PI) / 180);

/**
 * What `Solids` needs of a mesh: triangles with smooth normals, and its sharp edges as lines.
 * `isCut(points)` may tell which triangles get the second color.
 */
export function solid(points, triangles, isCut = () => false) {
  const count = triangles.length / 3;
  const corner = (i, k) => points[triangles[3 * i + k]];
  const wide = []; // Normals as long as twice the area, so that slivers hardly count.
  const normals = [];
  const cuts = [];
  const around = points.map(() => []);
  for (let i = 0; i < count; i++) {
    const t = [corner(i, 0), corner(i, 1), corner(i, 2)];
    wide.push(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    normals.push(normalize(wide[i]));
    cuts.push(isCut(t));
    for (let k = 0; k < 3; k++) around[triangles[3 * i + k]].push(i);
  }
  const together = (i, j) => cuts[i] === cuts[j] && dot(normals[i], normals[j]) > SMOOTH;
  const faces = new Float32Array(21 * count);
  const beside = new Map();
  const lines = [];
  for (let i = 0; i < count; i++) {
    for (let k = 0; k < 3; k++) {
      const v = triangles[3 * i + k];
      let n = wide[i];
      for (const j of around[v]) if (j !== i && together(i, j)) n = add(n, wide[j]);
      faces.set([...points[v], ...normalize(n), Number(cuts[i])], 21 * i + 7 * k);
      const w = triangles[3 * i + ((k + 1) % 3)];
      const key = v < w ? `${v} ${w}` : `${w} ${v}`;
      const other = beside.get(key);
      if (other === undefined) beside.set(key, i);
      else if (!together(i, other)) lines.push(...points[v], ...points[w]);
    }
  }
  return { points, triangles, cuts, faces, lines: new Float32Array(lines) };
}

/**
 * The surface of a soft body, for `Solids`. It keeps its triangles while its points move.
 * `triangles` holds numbers of points, and `cuts` tells which triangles get the second color.
 */
export class Skin {
  constructor(triangles, cuts, positions) {
    const count = triangles.length / 3;
    const at = (v) => [positions[3 * v], positions[3 * v + 1], positions[3 * v + 2]];
    const normals = Array.from({ length: count }, (_, i) => {
      const [a, b, c] = [0, 1, 2].map((k) => at(triangles[3 * i + k]));
      return normalize(cross(sub(b, a), sub(c, a)));
    });
    const around = new Map();
    triangles.forEach((v, k) => (around.get(v) ?? around.set(v, []).get(v)).push(Math.floor(k / 3)));
    const together = (i, j) => i === j || (!cuts[i] === !cuts[j] && dot(normals[i], normals[j]) > SMOOTH);
    // For each corner of each triangle, the triangles that look like one surface with it there.
    this.smooth = Array.from(triangles, (v, k) => around.get(v).filter((j) => together(Math.floor(k / 3), j)));
    const beside = new Map();
    this.ends = [];
    triangles.forEach((v, k) => {
      const i = Math.floor(k / 3);
      const w = triangles[3 * i + ((k + 1) % 3)];
      const key = v < w ? `${v} ${w}` : `${w} ${v}`;
      const other = beside.get(key);
      if (other === undefined) beside.set(key, i);
      else if (!together(i, other)) this.ends.push(v, w);
    });
    Object.assign(this, { triangles, cuts, wide: new Float32Array(3 * count) });
    this.faces = new Float32Array(21 * count);
    this.lines = new Float32Array(3 * this.ends.length);
    this.move(positions);
  }

  /** Takes over new positions, three numbers for each point. */
  move(positions) {
    const { triangles, wide, faces, lines, ends, smooth, cuts } = this;
    this.positions = positions;
    for (let i = 0; i < wide.length; i += 3) {
      const [a, b, c] = [3 * triangles[i], 3 * triangles[i + 1], 3 * triangles[i + 2]];
      const [ux, uy, uz] = [positions[b] - positions[a], positions[b + 1] - positions[a + 1], positions[b + 2] - positions[a + 2]];
      const [vx, vy, vz] = [positions[c] - positions[a], positions[c + 1] - positions[a + 1], positions[c + 2] - positions[a + 2]];
      wide[i] = uy * vz - uz * vy;
      wide[i + 1] = uz * vx - ux * vz;
      wide[i + 2] = ux * vy - uy * vx;
    }
    for (let k = 0; k < triangles.length; k++) {
      let [x, y, z] = [0, 0, 0];
      for (const j of smooth[k]) {
        x += wide[3 * j];
        y += wide[3 * j + 1];
        z += wide[3 * j + 2];
      }
      const size = Math.hypot(x, y, z) || 1;
      const [v, to] = [3 * triangles[k], 7 * k];
      faces[to] = positions[v];
      faces[to + 1] = positions[v + 1];
      faces[to + 2] = positions[v + 2];
      faces[to + 3] = x / size;
      faces[to + 4] = y / size;
      faces[to + 5] = z / size;
      faces[to + 6] = cuts[Math.floor(k / 3)];
    }
    for (let k = 0; k < ends.length; k++) for (let c = 0; c < 3; c++) lines[3 * k + c] = positions[3 * ends[k] + c];
    this.moved = true;
  }

  /** Only needed without WebGL. */
  get points() {
    return Array.from({ length: this.positions.length / 3 }, (_, i) => [...this.positions.subarray(3 * i, 3 * i + 3)]);
  }
}

export class Solids {
  constructor(view) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    ["position", "normal", "cut"].forEach((name, i) => gl.bindAttribLocation(program, i, name));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      this.gl = null;
      return;
    }
    gl.useProgram(program);
    gl.enable(gl.DEPTH_TEST);
    this.at = (name) => gl.getUniformLocation(program, name);
    this.uniforms = Object.fromEntries(
      ["turn", "look", "place", "middle", "light", "frame", "lift", "shadow", "skin", "core", "plain"].map((n) => [n, this.at(n)]),
    );
  }

  /** Frees the memory of a mesh on the graphics card. */
  free(mesh) {
    if (!mesh.buffers) return;
    mesh.buffers.forEach((b) => this.gl?.deleteBuffer(b));
    mesh.buffers = null;
  }

  /**
   * Draws `{ mesh, place, turn, color, core }` objects: a mesh from `solid` or a `Skin`, its position, its
   * orientation as a quaternion, and the colors of its skin and its cut faces.
   */
  draw(items, { shadows = false } = {}) {
    const { view, gl } = this;
    if (!gl) {
      this.paint(items);
      return;
    }
    if (this.canvas.width !== view.canvas.width || this.canvas.height !== view.canvas.height) {
      this.canvas.width = view.canvas.width;
      this.canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const u = this.uniforms;
    const [sy, cy, sp, cp] = [Math.sin(view.yaw), Math.cos(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch)];
    // The same projection as `View.toView` and `View.project`.
    gl.uniformMatrix3fv(u.look, false, [cy, -sp * sy, cp * sy, 0, cp, sp, -sy, -sp * cy, cp * cy]);
    gl.uniform3fv(u.middle, view.target);
    gl.uniform3fv(u.light, LIGHT);
    gl.uniform3f(u.frame, (2 * view.scale) / view.width, (2 * view.scale) / view.height, view.far);
    if (shadows) {
      gl.uniform1f(u.plain, 1);
      gl.uniform1f(u.shadow, 1);
      gl.uniform1f(u.lift, 0);
      gl.uniform3fv(u.skin, unit(mix(colors.stage, "#000000", 0.13)));
      gl.uniform3fv(u.core, unit(mix(colors.stage, "#000000", 0.13)));
      for (const item of items) this.send(item, 0, gl.TRIANGLES);
      gl.uniform1f(u.shadow, 0);
      // Nothing can be below the shadows.
      gl.clear(gl.DEPTH_BUFFER_BIT);
    }
    for (const item of items) {
      const { color, core = color } = item;
      gl.uniform1f(u.plain, 0);
      gl.uniform1f(u.lift, 0);
      gl.uniform3fv(u.skin, unit(color));
      gl.uniform3fv(u.core, unit(core));
      this.send(item, 0, gl.TRIANGLES);
      gl.uniform1f(u.plain, 1);
      gl.uniform1f(u.lift, 0.0006);
      gl.uniform3fv(u.skin, unit(mix(color, "#000000", 0.45)));
      this.send(item, 1, gl.LINES);
    }
    // Above the floor of the view and below everything else.
    view.push(-1e3, (c) => c.drawImage(this.canvas, 0, 0, view.width, view.height));
  }

  send({ mesh, place = [0, 0, 0], turn = [1, 0, 0, 0] }, which, kind) {
    const { gl, uniforms: u } = this;
    if (!mesh.buffers) {
      mesh.buffers = [mesh.faces, mesh.lines].map((data) => {
        const buffer = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
        return buffer;
      });
    }
    if (mesh.moved) {
      mesh.moved = false;
      [mesh.faces, mesh.lines].forEach((data, i) => {
        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffers[i]);
        gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
      });
    }
    const axes = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].flatMap((axis) => rotate(turn, axis));
    gl.uniformMatrix3fv(u.turn, false, axes);
    gl.uniform3fv(u.place, place);
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffers[which]);
    const [stride, size] = which === 0 ? [28, mesh.faces.length / 7] : [12, mesh.lines.length / 3];
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, stride, 0);
    for (const [slot, width, offset] of [[1, 3, 12], [2, 1, 24]]) {
      if (which === 0) {
        gl.enableVertexAttribArray(slot);
        gl.vertexAttribPointer(slot, width, gl.FLOAT, false, stride, offset);
      } else {
        gl.disableVertexAttribArray(slot);
        gl.vertexAttrib3f(slot, 0, 0, 0);
      }
    }
    gl.drawArrays(kind, 0, size);
  }

  /** Without WebGL, the view sorts the triangles. That is right for most of them. */
  paint(items) {
    for (const { mesh, place = [0, 0, 0], turn = [1, 0, 0, 0], color, core = color } of items) {
      const points = mesh.points.map((p) => add(rotate(turn, p), place));
      this.view.mesh(points, mesh.triangles, color, { colorOf: (i) => (mesh.cuts[i] ? core : color), edges: false });
    }
  }
}

const unit = (hex) => rgb(hex).map((v) => v / 255);
