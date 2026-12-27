// A closed surface whose colors follow a number at each vertex, with lines of equal value, arrows
// and ways on it. Drawn with WebGL below the lines and labels of a `View`.

import { LIGHT, colors, mix, rgb } from "./view.js";
import { cross, dot, mulAdd, normalize, sub } from "./math.js";
import { table } from "./fields.js";

export const PROJECT = `#version 300 es
precision highp float;
uniform mat3 look;
uniform vec3 middle;
uniform vec3 frame;  // pixels to clip space for x and y, and the distance of the eye
uniform float lift;
// The same projection as View.toView and View.project.
vec4 project(vec3 p) {
  vec3 v = look * (p - middle);
  float k = max(1.0 - v.z / frame.z, 0.05);
  return vec4(v.xy * frame.xy, 1.0339 * k - 0.1017 - lift * k, k);
}`;
const SURFACE = [`${PROJECT}
in vec3 position, normal;
in float value;
out vec3 facing;
out float number;
void main() {
  gl_Position = project(position);
  facing = normal;
  number = value;
}`, `#version 300 es
precision highp float;
uniform sampler2D palette;
uniform vec3 light, ink;
uniform float count;  // lines of equal value between 0 and 1
in vec3 facing;
in float number;
out vec4 pixel;
void main() {
  vec3 color = texture(palette, vec2(clamp(number, 0.002, 0.998), 0.5)).rgb;
  float lit = dot(normalize(facing), light);
  color = lit > 0.0 ? mix(color, vec3(1.0), 0.16 * lit) : mix(color, vec3(0.0), -0.3 * lit);
  float s = number * count;
  float far = (0.5 - abs(fract(s) - 0.5)) / max(fwidth(s), 1e-6);
  if (count > 0.0 && s > 0.5) color = mix(ink, color, smoothstep(0.4, 1.4, far));
  pixel = vec4(color, 1.0);
}`];
const FLAT = `#version 300 es
precision mediump float;
uniform vec4 color;
out vec4 pixel;
void main() { pixel = vec4(color.rgb * color.a, color.a); }`;
const ARROW = [`${PROJECT}
in vec3 position;
void main() { gl_Position = project(position); }`, FLAT];
// A piece of line with the same width in pixels everywhere.
const LINE = [`${PROJECT}
uniform vec2 size;
uniform float width;
in vec3 from, to;
in vec2 corner;
void main() {
  vec4 a = project(from), b = project(to);
  vec2 along = (b.xy / b.w - a.xy / a.w) * size;
  float d = length(along);
  along = d > 0.0 ? along / d : vec2(1.0, 0.0);
  gl_Position = corner.x < 0.5 ? a : b;
  // Half a width longer at both ends, so that there are no gaps at bends.
  vec2 shift = vec2(-along.y, along.x) * corner.y + along * (2.0 * corner.x - 1.0);
  gl_Position.xy += shift * width / size * gl_Position.w;
}`, FLAT];

const unit = (hex) => rgb(hex).map((v) => v / 255);

/** Copies a mesh from WebAssembly into what `Surface` draws. */
export function skin(mesh) {
  const [positions, triangles] = [mesh.positions, mesh.indices];
  const normals = new Float32Array(positions.length);
  for (let i = 0; i < triangles.length; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => at(positions, triangles[i + k]));
    // As long as twice the area, so that large triangles count more.
    const n = cross(sub(b, a), sub(c, a));
    for (let k = 0; k < 3; k++) for (let x = 0; x < 3; x++) normals[3 * triangles[i + k] + x] += n[x];
  }
  for (let i = 0; i < normals.length; i += 3) normals.set(normalize(at(normals, i / 3)), i);
  return { positions, triangles, normals, count: positions.length / 3 };
}

const at = (flat, i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
const piecesOf = ({ points, pieces }) => pieces ?? points.slice(1).map((p, i) => [points[i], p]);

/**
 * Corners of thin arrows on the surface, for a direction in each triangle. Only one in each cube of
 * `size`, so that they do not cover each other.
 */
export function arrows({ positions, triangles }, directions, size) {
  const taken = new Set();
  const out = [];
  for (let i = 0; i < triangles.length; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => at(positions, triangles[i + k]));
    const middle = a.map((v, k) => (v + b[k] + c[k]) / 3);
    const cube = middle.map((v) => Math.floor(v / size)).join();
    if (taken.has(cube)) continue;
    taken.add(cube);
    const d = at(directions, i / 3);
    if (dot(d, d) < 0.5) continue;
    const n = normalize(cross(sub(b, a), sub(c, a)));
    const side = cross(n, d);
    const corner = (along, across) => middle.map((v, k) => v + size * (along * d[k] + across * side[k] + 0.08 * n[k]));
    out.push(...corner(0.42, 0), ...corner(-0.38, 0.14), ...corner(-0.38, -0.14));
  }
  return new Float32Array(out);
}

/** Builds a program from its two sources. `at` has the place of each uniform. */
export function program(gl, sources, inputs) {
  const program = gl.createProgram();
  [gl.VERTEX_SHADER, gl.FRAGMENT_SHADER].forEach((type, i) => {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, sources[i]);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  });
  inputs.forEach((name, i) => gl.bindAttribLocation(program, i, name));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program));
  const names = Array.from({ length: gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS) }, (_, i) => gl.getActiveUniform(program, i).name);
  return { program, at: Object.fromEntries(names.map((n) => [n, gl.getUniformLocation(program, n)])) };
}

/** Starts to use a program whose first shader has `PROJECT`, with the projection of a view. */
export function look(gl, { program, at }, view) {
  const [sy, cy, sp, cp] = [Math.sin(view.yaw), Math.cos(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch)];
  gl.useProgram(program);
  gl.uniformMatrix3fv(at.look, false, [cy, -sp * sy, cp * sy, 0, cp, sp, -sy, -sp * cy, cp * cy]);
  gl.uniform3fv(at.middle, view.target);
  gl.uniform3f(at.frame, (2 * view.scale) / view.width, (2 * view.scale) / view.height, view.far);
}

export class Surface {
  constructor(view) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.surface = this.program(SURFACE, ["position", "normal", "value"]);
    this.arrow = this.program(ARROW, ["position"]);
    this.line = this.program(LINE, ["from", "to", "corner"]);
    this.palette = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.palette);
    for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.LINEAR);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
    gl.enable(gl.DEPTH_TEST);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  program(sources, inputs) {
    return program(this.gl, sources, inputs);
  }

  /** Changes the shape. Takes what `skin` returns. */
  setSkin(skin) {
    this.skin = skin;
    this.values = new Float32Array(skin.count);
    this.changed = true;
    this.wire = null;
  }

  /** The edges of all triangles, each once. Only made when somebody wants to see them. */
  outline() {
    const { skin } = this;
    const { triangles } = skin;
    const pieces = [];
    for (let i = 0; i < triangles.length; i++) {
      const [v, w] = [triangles[i], triangles[i % 3 === 2 ? i - 2 : i + 1]];
      if (v < w) pieces.push([at(skin.positions, v), at(skin.positions, w)]);
    }
    return this.pieces(pieces);
  }

  /** Six corners with eight numbers each for every piece of line. */
  pieces(pieces) {
    const out = new Float32Array(48 * pieces.length);
    pieces.forEach(([a, b], i) => {
      [[0, -1], [1, -1], [1, 1], [0, -1], [1, 1], [0, 1]].forEach((corner, k) => out.set([...a, ...b, ...corner], 48 * i + 8 * k));
    });
    return out;
  }

  /** Changes the numbers, which should be from 0 to 1. */
  setValues(values) {
    this.values = values;
    this.valued = true;
  }

  /**
   * `palette` has 256 colors as bytes and `lines` is the number of lines of equal value. `darts` are
   * corners from `arrows`, and `ways` are `{ points, color, width }`. A part of a way that is
   * hidden behind the shape shines through, unless `hidden` is false. A way can also have loose
   * `pieces` with two ends each. A piece with both ends in one place is a dot.
   */
  draw({ palette, lines = 0, wire = false, darts, dartColor = colors.ink, ways = [] }) {
    const { view, gl, canvas, skin } = this;
    if (!gl) return this.paint(palette, ways);
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const { surface, arrow, line } = this;
    const ratio = canvas.width / view.width;
    for (const one of [surface, arrow, line]) look(gl, one, view);

    gl.useProgram(surface.program);
    gl.uniform3fv(surface.at.light, LIGHT);
    gl.uniform3fv(surface.at.ink, unit(mix(colors.stage, colors.ink, 0.75)));
    gl.uniform1f(surface.at.count, lines);
    gl.uniform1f(surface.at.lift, 0);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, 256, 1, 0, gl.RGB, gl.UNSIGNED_BYTE, palette);
    if (this.changed) {
      this.send("positions", skin.positions);
      this.send("normals", skin.normals);
      this.send("triangles", skin.triangles, gl.ELEMENT_ARRAY_BUFFER);
    }
    if (this.changed || this.valued) this.send("numbers", this.values);
    this.changed = this.valued = false;
    this.input(0, 3, "positions");
    this.input(1, 3, "normals");
    this.input(2, 1, "numbers");
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.triangles);
    gl.drawElements(gl.TRIANGLES, skin.triangles.length, gl.UNSIGNED_INT, 0);

    if (darts) {
      gl.useProgram(arrow.program);
      this.send("darts", darts);
      this.input(0, 3, "darts");
      gl.disableVertexAttribArray(1);
      gl.disableVertexAttribArray(2);
      gl.uniform1f(arrow.at.lift, 0.001);
      gl.uniform4f(arrow.at.color, ...unit(dartColor), 1);
      gl.drawArrays(gl.TRIANGLES, 0, darts.length / 3);
    }

    gl.useProgram(line.program);
    gl.enable(gl.BLEND);
    gl.uniform2f(line.at.size, canvas.width, canvas.height);
    if (wire) {
      if (!this.wire) {
        this.wire = this.outline();
        this.send("edges", this.wire);
      }
      gl.uniform1f(line.at.lift, 0.0008);
      this.pull("edges", this.wire.length / 8, colors.ink, 0.5 * ratio, 0.4);
    }
    for (const way of ways) {
      const { color, width } = way;
      const pieces = this.pieces(piecesOf(way));
      this.send("way", pieces);
      gl.depthMask(false);
      gl.depthFunc(gl.GREATER);
      gl.uniform1f(line.at.lift, 0.004);
      if (way.hidden !== false) this.pull("way", pieces.length / 8, color, 0.4 * width * ratio, 0.35);
      gl.depthFunc(gl.LEQUAL);
      this.pull("way", pieces.length / 8, color, width * ratio, 1);
      gl.depthMask(true);
    }
    gl.disable(gl.BLEND);
    // Above the floor of the view and below everything else.
    view.push(-1e3, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }

  send(name, data, kind = this.gl.ARRAY_BUFFER) {
    const { gl } = this;
    this[name] ??= gl.createBuffer();
    gl.bindBuffer(kind, this[name]);
    gl.bufferData(kind, data, gl.DYNAMIC_DRAW);
  }

  input(slot, size, name, stride = 0, offset = 0) {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, this[name]);
    gl.enableVertexAttribArray(slot);
    gl.vertexAttribPointer(slot, size, gl.FLOAT, false, stride, offset);
  }

  /** Draws pieces of line. */
  pull(name, corners, color, width, alpha) {
    const { gl } = this;
    const { at } = this.line;
    this.input(0, 3, name, 32, 0);
    this.input(1, 3, name, 32, 12);
    this.input(2, 2, name, 32, 24);
    gl.uniform4f(at.color, ...unit(color), alpha);
    gl.uniform1f(at.width, width);
    gl.drawArrays(gl.TRIANGLES, 0, corners);
  }

  /** Without WebGL, the view sorts the triangles. That is right for most of them. */
  paint(palette, ways) {
    const { positions, triangles, count } = this.skin;
    const points = Array.from({ length: count }, (_, i) => at(positions, i));
    const color = (i) => {
      const mean = [0, 1, 2].reduce((s, k) => s + this.values[triangles[3 * i + k]], 0) / 3;
      const slot = 3 * Math.round(255 * Math.min(1, Math.max(0, mean)));
      return `#${[0, 1, 2].map((k) => palette[slot + k].toString(16).padStart(2, "0")).join("")}`;
    };
    this.view.mesh(points, triangles, colors.shape, { colorOf: color, edges: false });
    for (const way of ways) for (const [a, b] of piecesOf(way)) this.view.line(a, b, way.color, way.width, { lift: 1 });
  }
}

/** Lets the reader click on the surface. Turning the picture does not count as a click. */
export function clickable(view, onClick) {
  let start = null;
  view.canvas.addEventListener("pointerdown", (e) => (start = view.busy ? null : [e.clientX, e.clientY]));
  view.canvas.addEventListener("pointerup", (e) => {
    if (start && Math.hypot(e.clientX - start[0], e.clientY - start[1]) < 5) onClick(e);
    start = null;
  });
}

/** One color for all values. */
export const plain = (color) => table(color, color);

/** The shapes of the pages about surfaces, and how to look at them. */
export const SHAPES = {
  duck: { name: "Duck", target: [0, 0.32, 0] },
  knot: { name: "Knot", target: [0, 0, 0] },
  ring: { name: "Ring", target: [0, 0, 0] },
  ball: { name: "Ball", target: [0, 0, 0] },
};
export const SHAPE_VIEW = { target: [0, 0.32, 0], fit: [1.8, 1.3], yaw: 0.45, pitch: 0.3 };
export const shapeOptions = Object.entries(SHAPES).map(([id, { name }]) => [id, name]);

/** Finds points on a mesh. Each has its numbers for WebAssembly, its place and its normal. */
export function picker(view, pickSurface) {
  const hit = (mesh, origin, direction) => {
    const found = pickSurface(mesh, new Float32Array(origin), new Float32Array(direction));
    return found.length ? { at: found, place: [found[4], found[5], found[6]], normal: [found[7], found[8], found[9]] } : null;
  };
  const under = (mesh, event) => {
    const { origin, direction } = view.ray(event);
    return hit(mesh, origin, direction);
  };
  /** The point at a position on the screen, from -1 to 1 in both directions. */
  const onScreen = (mesh, x, y) => {
    const box = view.canvas.getBoundingClientRect();
    const [w, h] = view.fit.map((v) => v * view.scale);
    return under(mesh, { clientX: box.left + view.width / 2 + x * w, clientY: box.top + view.height / 2 - y * h });
  };
  return {
    under,
    onScreen,
    /** The point next to one on another mesh of the same shape. */
    beside: (mesh, { place, normal }) => hit(mesh, mulAdd(place, normal, 0.1), mulAdd([0, 0, 0], normal, -1)),
    /** Any point that the reader can see. */
    anywhere(mesh) {
      for (;;) {
        const found = onScreen(mesh, 2 * Math.random() - 1, 2 * Math.random() - 1);
        if (found) return found;
      }
    },
  };
}
