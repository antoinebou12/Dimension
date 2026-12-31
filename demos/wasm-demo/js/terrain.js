// A landscape with water on it: one height of the ground and one of the water for each square cell.
// The grid gives the shape, and the shaders add what is smaller than a cell: grass, rock, ripples and foam.

import { colors, mix, rgb } from "./view.js";
import { normalize } from "./math.js";
import { PROJECT, look, program } from "./surface.js";

/** A low sun, so that hills and walls throw shadows. */
const SUN = normalize([-0.62, 0.62, 0.34]);

const NOISE = `
float hash(vec2 p) {
  p = fract(p * vec2(0.1031, 0.1137));
  p += dot(p, p.yx + 33.33);
  return fract((p.x + p.y) * p.x * 17.0);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float layers(vec2 p) { return 0.55 * noise(p) + 0.3 * noise(2.3 * p + 7.0) + 0.15 * noise(5.1 * p + 3.0); }`;

// The color of the ground at a place, with its light. The water needs it too, for what lies below it.
const GROUND = `
uniform sampler2D groundMap;  // height, flatness, sun and open sky
uniform sampler2D markMap;    // moved earth, and ground that was wet
uniform vec2 size;
uniform float sea;
uniform vec3 light;
const vec3 SKY = vec3(0.40, 0.47, 0.58), SUNSHINE = vec3(1.0, 0.92, 0.77);
vec3 ground(vec2 xz) {
  vec4 g = texture(groundMap, xz / size);
  vec2 mark = texture(markMap, xz / size).xy;
  float large = layers(xz * 0.045), fine = layers(xz * 0.7), tiny = noise(xz * 3.1);
  vec3 grass = mix(vec3(0.27, 0.42, 0.16), vec3(0.52, 0.58, 0.25), smoothstep(0.25, 0.75, 0.6 * large + 0.4 * fine));
  float band = noise(vec2(g.x * 1.3 + 2.0 * large, 3.0));
  vec3 rock = mix(vec3(0.38, 0.35, 0.32), vec3(0.62, 0.58, 0.52), 0.55 * band + 0.45 * fine);
  vec3 earth = mix(vec3(0.33, 0.23, 0.15), vec3(0.50, 0.37, 0.25), fine);
  vec3 sand = mix(vec3(0.78, 0.68, 0.48), vec3(0.88, 0.80, 0.60), fine);
  vec3 color = mix(grass, rock, smoothstep(0.80, 0.66, g.y + 0.16 * (fine - 0.5)));
  color = mix(color, sand, smoothstep(sea + 2.6, sea + 1.2, g.x + 1.4 * (large - 0.5)));
  color = mix(color, earth, smoothstep(0.25, 0.6, mark.x + 0.3 * (fine - 0.5)));
  color *= (0.86 + 0.28 * tiny) * (1.0 - 0.42 * mark.y);
  return color * (SKY * g.w + SUNSHINE * g.z);
}`;

const LAND = [`${PROJECT}
in vec3 position;
out vec3 place;
void main() {
  gl_Position = project(position);
  place = position;
}`, `#version 300 es
precision highp float;
in vec3 place;
out vec4 pixel;
${NOISE}${GROUND}
void main() { pixel = vec4(ground(place.xz), 1.0); }`];

const WATER = [`${PROJECT}
in vec3 position, normal;
out vec3 place, facing;
void main() {
  gl_Position = project(position);
  place = position;
  facing = normal;
}`, `#version 300 es
precision highp float;
uniform sampler2D waterMap;  // depth, foam and the speed along x and z
uniform vec3 eye;
uniform vec4 warm;
uniform float time, tall;
in vec3 place, facing;
out vec4 pixel;
${NOISE}${GROUND}
// Ripples: how much a rough surface leans at a place.
vec2 lean(vec2 p) {
  const float d = 0.35;
  float here = layers(p);
  return vec2(layers(p + vec2(d, 0)) - here, layers(p + vec2(0, d)) - here) / d;
}
vec3 sky(vec3 way) { return mix(vec3(0.80, 0.88, 0.95), vec3(0.24, 0.47, 0.78), sqrt(max(way.y, 0.0))); }
void main() {
  vec2 xz = place.xz;
  vec4 water = texture(waterMap, xz / size);
  float depth = water.x;
  if (depth <= 0.0) discard;
  float speed = length(water.zw);
  // Ripples and foam go with the water. Two copies take turns, so that none gets pulled too long.
  float turn = 0.45 * time;
  vec2 first = xz - water.zw * (fract(turn) - 0.5) * 1.6, second = xz - water.zw * (fract(turn + 0.5) - 0.5) * 1.6 + 17.0;
  float share = abs(2.0 * fract(turn) - 1.0);
  vec2 wind = vec2(0.55, 0.3) * time;
  vec2 ripple = mix(lean(0.42 * first + wind), lean(0.42 * second + wind), share) + 0.5 * lean(0.9 * xz - 0.7 * wind.yx);
  ripple *= (0.10 + 0.32 * min(speed / 5.0, 1.0)) * smoothstep(0.0, 0.5, depth);
  vec3 n = normalize(normalize(facing) - vec3(ripple.x, 0.0, ripple.y));
  vec3 toEye = normalize(eye - place);
  float facingEye = max(dot(n, toEye), 0.0);

  // Light from the ground: bent at the surface, and weaker on its way through the water. Red goes first.
  vec3 down = refract(-toEye, n, 0.75);
  vec2 shift = down.xz / max(-down.y, 0.35) * min(depth, 6.0) * 0.8;
  float shade = texture(groundMap, xz / size).z;
  float web = pow(1.0 - abs(2.0 * layers(0.5 * (xz + shift) + 0.6 * wind) - 1.0), 7.0);
  vec3 below = ground(xz + shift) * (1.0 + 0.9 * web * exp(-0.5 * depth) * smoothstep(0.05, 0.6, depth));
  vec3 left = exp(-depth * 1.5 * vec3(0.46, 0.125, 0.085));
  vec3 body = vec3(0.035, 0.20, 0.27) * (0.55 + 0.75 * shade);
  vec3 color = below * left + body * (1.0 - left);

  // The sky and the sun in the surface.
  float mirror = 0.02 + 0.98 * pow(1.0 - facingEye, 5.0);
  vec3 back = reflect(-toEye, n);
  color = mix(color, sky(back), mirror);
  float sun = max(dot(back, light), 0.0);
  color += SUNSHINE * smoothstep(0.1, 0.6, shade) * (1.6 * pow(sun, 420.0) + 0.16 * pow(sun, 30.0));

  if (warm.a > 0.0) {
    float fast = speed / sqrt(9.81 * max(depth, 0.02));
    color = mix(color, warm.rgb * (0.6 + 0.4 * shade), 0.75 * smoothstep(0.92, 1.08, fast));
  }
  // Foam with holes in it, and a thin edge where the water runs up the land.
  float lace = mix(layers(0.9 * first), layers(0.9 * second), share);
  float edge = 0.75 * smoothstep(0.35, 0.05, depth) * smoothstep(0.2, 1.2, speed);
  float foam = clamp(max(water.y, edge), 0.0, 1.0);
  float cover = smoothstep(1.02 - foam, 1.3 - foam, lace + 0.12) * smoothstep(0.0, 0.1, foam);
  color = mix(color, vec3(0.96, 0.98, 1.0) * (0.55 + 0.45 * shade), 0.92 * cover);
  float alpha = smoothstep(0.0, 0.07, depth);
  pixel = vec4(color * alpha, alpha);
}`];

// The cut through earth and water at the four sides, houses, trees, and water in the air.
const THING = [`${PROJECT}
in vec3 position, normal;
in vec4 paint;
out vec3 place, facing;
out vec4 color;
void main() {
  gl_Position = project(position);
  place = position;
  facing = normal;
  color = paint;
}`, `#version 300 es
precision highp float;
uniform vec3 light, eye;
uniform float strata;
in vec3 place, facing;
in vec4 color;
out vec4 pixel;
${NOISE}
void main() {
  vec3 n = normalize(facing);
  vec3 own = color.rgb;
  if (strata > 0.0) {
    float along = place.x + place.z;
    float y = place.y + 1.6 * layers(vec2(0.06 * along, 1.0));
    own *= 0.78 + 0.34 * noise(vec2(0.9 * y, 5.0)) + 0.16 * noise(vec2(0.35 * along, 2.2 * place.y));
  }
  vec3 lit = own * (vec3(0.44, 0.50, 0.60) + vec3(0.95, 0.88, 0.74) * max(dot(n, light), 0.0));
  if (color.a < 0.99) {
    // Water: brighter where it is seen at a flat angle.
    vec3 toEye = normalize(eye - place);
    lit += 0.35 * pow(1.0 - max(dot(n, toEye), 0.0), 3.0) + 0.5 * pow(max(dot(reflect(-toEye, n), light), 0.0), 60.0);
  }
  pixel = vec4(min(lit, 1.0) * color.a, color.a);
}`];

const clamp = (x, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, x));
const SOIL = [0.45, 0.35, 0.26];
const DEEP = [0.07, 0.34, 0.5];
/** Numbers per corner of a thing: place, normal and color. */
const CORNER = 10;

/** Triangles for houses, trees and other small things. */
export class Shapes {
  numbers = [];

  triangle(a, b, c, color) {
    const [u, v] = [b.map((x, k) => x - a[k]), c.map((x, k) => x - a[k])];
    const n = normalize([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]);
    for (const p of [a, b, c]) this.numbers.push(...p, ...n, ...color);
  }

  quad(a, b, c, d, color) {
    this.triangle(a, b, c, color);
    this.triangle(a, c, d, color);
  }

  /** A box from one corner to the opposite one. */
  box([x, y, z], [u, v, w], color) {
    this.quad([x, v, z], [x, v, w], [u, v, w], [u, v, z], color);
    this.quad([x, y, w], [u, y, w], [u, v, w], [x, v, w], color);
    this.quad([u, y, z], [x, y, z], [x, v, z], [u, v, z], color);
    this.quad([u, y, w], [u, y, z], [u, v, z], [u, v, w], color);
    this.quad([x, y, z], [x, y, w], [x, v, w], [x, v, z], color);
  }

  /** Walls and a roof. `along` is true if its ridge goes along x. */
  house([x, y, z], [u, v, w], ridge, along, wall, roof) {
    this.box([x, y - 3, z], [u, v, w], wall);
    const o = 0.5; // the roof is a bit larger than the walls
    const place = (p, h, q) => (along ? [p, h, q] : [q, h, p]);
    const [a, b, c, d] = along ? [x, u, z, w] : [z, w, x, u];
    const middle = (c + d) / 2;
    const slope = (ridge - v) / ((d - c) / 2);
    const low = v - o * slope;
    const [r, s] = [place(a - o, ridge, middle), place(b + o, ridge, middle)];
    const near = [place(a - o, low, d + o), place(b + o, low, d + o), s, r];
    const far = [place(b + o, low, c - o), place(a - o, low, c - o), r, s];
    for (const side of [near, far]) this.quad(...(along ? side : [...side].reverse()), roof);
    const ends = [[place(a, v, c), place(a, v, d), place(a, ridge, middle)], [place(b, v, d), place(b, v, c), place(b, ridge, middle)]];
    for (const end of ends) this.triangle(...(along ? end : [...end].reverse()), wall);
  }

  /** A round shape: `rings` are pairs of a height and a radius. */
  turned([x, y, z], rings, sides, color) {
    const at = ([h, r], k) => [x + r * Math.cos((2 * Math.PI * k) / sides), y + h, z + r * Math.sin((2 * Math.PI * k) / sides)];
    for (let i = 0; i + 1 < rings.length; i++) {
      for (let k = 0; k < sides; k++) this.quad(at(rings[i], k), at(rings[i + 1], k), at(rings[i + 1], k + 1), at(rings[i], k + 1), color);
    }
  }
}

export class Terrain {
  /** `tall` is how much higher everything looks than it is. */
  constructor(view, { columns, rows, spacing, tall = 1 }) {
    const count = columns * rows;
    Object.assign(this, { view, columns, rows, spacing, tall, count });
    /** Height of the houses and walls that are drawn as things and not as ground, and moved earth, for each cell. */
    this.things = new Float32Array(count);
    this.moved = new Float32Array(count);
    this.wet = new Float32Array(count);
    this.foam = new Float32Array(count);
    this.spare = new Float32Array(count);
    this.bare = new Float32Array(count);
    this.floor = 0;
    this.canvas = document.createElement("canvas");
    this.canvas.addEventListener("webglcontextlost", () => (this.gl = null));
    const triangles = [];
    for (let j = 0; j + 1 < rows; j++) {
      for (let i = 0; i + 1 < columns; i++) {
        const k = j * columns + i;
        triangles.push(k, k + columns, k + 1, k + 1, k + columns, k + columns + 1);
      }
    }
    this.triangles = triangles.length;
    this.land = this.grid();
    this.water = { places: this.grid(), normals: new Float32Array(3 * count) };
    this.maps = { ground: new Float32Array(4 * count), water: new Float32Array(4 * count), marks: new Uint8Array(4 * count) };
    const [n, m] = [columns, rows];
    this.border = [
      [Array.from({ length: n }, (_, i) => i), [0, 0, -1]], [Array.from({ length: n }, (_, i) => (m - 1) * n + i), [0, 0, 1]],
      [Array.from({ length: m }, (_, j) => j * n), [-1, 0, 0]], [Array.from({ length: m }, (_, j) => j * n + n - 1), [1, 0, 0]],
    ];

    const gl = this.canvas.getContext("webgl2", { antialias: true, alpha: true });
    this.gl = gl;
    if (!gl) return;
    this.programs = { land: program(gl, LAND, ["position"]), water: program(gl, WATER, ["position", "normal"]), thing: program(gl, THING, ["position", "normal", "paint"]) };
    this.buffers = Object.fromEntries(["triangles", "land", "level", "normals", "sides", "cut", "things", "extra"].map((name) => [name, gl.createBuffer()]));
    this.counts = {};
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.buffers.triangles);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(triangles), gl.STATIC_DRAW);
    this.textures = {};
    ["ground", "water", "marks"].forEach((name, unit) => {
      this.textures[name] = gl.createTexture();
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, this.textures[name]);
      for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
      for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, filter, gl.LINEAR);
    });
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  grid() {
    const places = new Float32Array(3 * this.count);
    for (let k = 0; k < this.count; k++) {
      places[3 * k] = ((k % this.columns) + 0.5) * this.spacing;
      places[3 * k + 2] = (Math.floor(k / this.columns) + 0.5) * this.spacing;
    }
    return places;
  }

  /** The cell at a place, and the height of the ground without things there. */
  cell(x, z) {
    const { columns, rows, spacing } = this;
    return clamp(Math.floor(z / spacing), 0, rows - 1) * columns + clamp(Math.floor(x / spacing), 0, columns - 1);
  }

  upload(name, data, place = 0) {
    const { gl, buffers } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffers[name]);
    if (data) gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(place);
    gl.vertexAttribPointer(place, 3, gl.FLOAT, false, 0, 0);
  }

  picture(unit, format, type, data) {
    const { gl } = this;
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.texImage2D(gl.TEXTURE_2D, 0, format, this.columns, this.rows, 0, gl.RGBA, type, data);
  }

  /** Takes new heights of the ground. The light only gets calculated again here. */
  setGround(heights) {
    const { columns: n, rows: m, count, tall, spacing, bare, things, land } = this;
    let highest = -Infinity;
    let lowest = Infinity;
    for (let k = 0; k < count; k++) {
      bare[k] = heights[k] - things[k];
      land[3 * k + 1] = tall * bare[k];
      highest = Math.max(highest, heights[k]);
      lowest = Math.min(lowest, bare[k]);
    }
    this.floor = Math.min(this.floor, lowest - 5);
    // How far the sun is visible: go toward it, and look how close the ground comes to the ray.
    const flat = Math.hypot(SUN[0], SUN[2]);
    const [stepX, stepZ] = [SUN[0] / flat, SUN[2] / flat];
    const rise = (SUN[1] / flat / tall) * spacing;
    const smooth = blur(heights, n, m, 3);
    const { ground } = this.maps;
    for (let j = 0; j < m; j++) {
      for (let i = 0; i < n; i++) {
        const k = j * n + i;
        const own = bare[k] + 0.05;
        let open = 1;
        for (let far = 1; own + far * rise < highest; far++) {
          const [x, z] = [i + far * stepX, j + far * stepZ];
          if (x < 0 || z < 0 || x > n - 1 || z > m - 1) break;
          const [a, b] = [Math.min(n - 2, x | 0), Math.min(m - 2, z | 0)];
          const [s, t] = [x - a, z - b];
          const q = b * n + a;
          const top = (heights[q] * (1 - s) + heights[q + 1] * s) * (1 - t) + (heights[q + n] * (1 - s) + heights[q + n + 1] * s) * t;
          open = Math.min(open, 0.5 + (own + far * rise - top) / (0.35 * far + 0.6));
          if (open <= 0) break;
        }
        const [l, r, u, d] = [i ? k - 1 : k, i + 1 < n ? k + 1 : k, j ? k - n : k, j + 1 < m ? k + n : k];
        const slopeX = (tall * (bare[r] - bare[l])) / (spacing * (r - l));
        const slopeZ = (tall * (bare[d] - bare[u])) / (spacing * ((d - u) / n));
        const up = 1 / Math.sqrt(slopeX * slopeX + slopeZ * slopeZ + 1);
        const lit = Math.max(0, (SUN[1] - SUN[0] * slopeX - SUN[2] * slopeZ) * up);
        ground[4 * k] = bare[k];
        ground[4 * k + 1] = up;
        ground[4 * k + 2] = lit * clamp(open);
        ground[4 * k + 3] = clamp(1 - 0.11 * (smooth[k] - bare[k]), 0.45, 1.15);
      }
    }
    if (!this.gl) return;
    this.upload("land", land);
    this.picture(0, this.gl.RGBA16F, this.gl.FLOAT, ground);
    this.fillThings("sides", this.sides((k) => bare[k], () => this.floor, () => [...SOIL, 1], () => true));
  }

  /** Walls below the border, from one height to another one. */
  sides(top, bottom, color, visible) {
    const shapes = new Shapes();
    const at = (k, y) => [((k % this.columns) + 0.5) * this.spacing, y * this.tall, (Math.floor(k / this.columns) + 0.5) * this.spacing];
    for (const [cells, normal] of this.border) {
      for (let i = 0; i + 1 < cells.length; i++) {
        const [a, b] = [cells[i], cells[i + 1]];
        if (!visible(a, b)) continue;
        const paint = color(a);
        for (const [k, y] of [[a, bottom(a)], [b, bottom(b)], [b, top(b)], [a, bottom(a)], [b, top(b)], [a, top(a)]]) shapes.numbers.push(...at(k, y), ...normal, ...paint);
      }
    }
    return shapes;
  }

  /** Takes a new set of triangles: "things" for houses and trees, or "extra" for water in the air. */
  fillThings(name, shapes) {
    const { gl, buffers, counts } = this;
    if (!gl) return;
    counts[name] = shapes.numbers.length / CORNER;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffers[name]);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(shapes.numbers), gl.DYNAMIC_DRAW);
  }

  /** Carries the foam along, and adds some where the water runs together or stands steep. */
  foams({ depths, levels, flows }, time) {
    const { columns: n, rows: m, spacing, foam, spare, wet } = this;
    const [stay, dry] = [Math.exp(-time / 3.5), Math.exp(-time / 60)];
    for (let j = 0; j < m; j++) {
      for (let i = 0; i < n; i++) {
        const k = j * n + i;
        const h = depths[k];
        wet[k] = h > 0.05 ? 1 : wet[k] * dry;
        if (h < 0.02) {
          spare[k] = 0;
          continue;
        }
        const x = clamp(i - (flows[2 * k] * time) / spacing, 0, n - 1.001);
        const z = clamp(j - (flows[2 * k + 1] * time) / spacing, 0, m - 1.001);
        const [a, b] = [x | 0, z | 0];
        const [s, t] = [x - a, z - b];
        const q = b * n + a;
        let now = ((foam[q] * (1 - s) + foam[q + 1] * s) * (1 - t) + (foam[q + n] * (1 - s) + foam[q + n + 1] * s) * t) * stay;
        if (i && j && i + 1 < n && j + 1 < m && h > 0.08) {
          const [l, r, u, d] = [k - 1, k + 1, k - n, k + n];
          const together = -(flows[2 * r] - flows[2 * l] + flows[2 * d + 1] - flows[2 * u + 1]) / (2 * spacing);
          const slope = (one, other) => (depths[one] > 0.05 && depths[other] > 0.05 ? Math.abs(levels[one] - levels[other]) / (2 * spacing) : 0);
          const steep = Math.max(slope(l, r), slope(u, d));
          const speed = Math.hypot(flows[2 * k], flows[2 * k + 1]);
          const source = 1.6 * clamp(together - 0.25, 0, 1.2) + 2.2 * clamp(steep - 0.16, 0, 0.6) + 0.35 * clamp(speed / Math.sqrt(9.81 * h) - 1.15);
          now += source * time * clamp(speed);
        }
        spare[k] = Math.min(1, now);
      }
    }
    [this.foam, this.spare] = [spare, foam];
  }

  /** The surface of the water, which must not climb onto dry houses and walls. */
  surface({ levels, depths }) {
    const { things, bare, columns: n, count } = this;
    const out = Float32Array.from(levels);
    for (let k = 0; k < count; k++) {
      if (!things[k] || depths[k] > 0.003) continue;
      const wet = [k - 1, k + 1, k - n, k + n].filter((q) => depths[q] > 0.003 && !(things[q] > 0));
      out[k] = wet.length ? wet.reduce((sum, q) => sum + levels[q], 0) / wet.length : bare[k] - 0.3;
    }
    return out;
  }

  /** Draws all. `warm` is a color for water that is faster than its waves, and `time` moves the ripples. */
  draw(picture, { sea = -1e3, warm = null, time = 0 }) {
    const { view, gl, canvas, columns: n, rows: m, count, tall, spacing, bare, water, maps, counts } = this;
    // Seen from below, the picture would be wrong.
    view.pitch = Math.max(0.12, view.pitch);
    if (!gl) return this.paintSlowly(picture);
    const levels = this.surface(picture);
    const { flows } = picture;
    const { places, normals } = water;
    for (let k = 0; k < count; k++) {
      const i = k % n;
      const [l, r] = [i ? k - 1 : k, i + 1 < n ? k + 1 : k];
      const [u, d] = [k >= n ? k - n : k, k + n < count ? k + n : k];
      places[3 * k + 1] = tall * levels[k];
      normals[3 * k] = (tall * (levels[l] - levels[r])) / (spacing * (r - l));
      normals[3 * k + 1] = 1;
      normals[3 * k + 2] = (tall * (levels[u] - levels[d])) / (spacing * ((d - u) / n));
      maps.water[4 * k] = levels[k] - bare[k];
      maps.water[4 * k + 1] = this.foam[k];
      maps.water[4 * k + 2] = flows[2 * k];
      maps.water[4 * k + 3] = flows[2 * k + 1];
      maps.marks[4 * k] = 255 * this.moved[k];
      maps.marks[4 * k + 1] = 255 * this.wet[k];
    }
    if (canvas.width !== view.canvas.width || canvas.height !== view.canvas.height) {
      canvas.width = view.canvas.width;
      canvas.height = view.canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    this.picture(1, gl.RGBA16F, gl.FLOAT, maps.water);
    this.picture(2, gl.RGBA8, gl.UNSIGNED_BYTE, maps.marks);
    const eye = view.fromView([0, 0, view.far]).map((v, k) => v + view.target[k]);
    const start = (shape) => {
      look(gl, shape, view);
      const { at } = shape;
      gl.uniform1f(at.lift, 0);
      gl.uniform3fv(at.light, SUN);
      gl.uniform3fv(at.eye, eye);
      gl.uniform2f(at.size, n * spacing, m * spacing);
      gl.uniform1f(at.sea, sea);
      gl.uniform1i(at.groundMap, 0);
      gl.uniform1i(at.waterMap, 1);
      gl.uniform1i(at.markMap, 2);
      return at;
    };
    for (const slot of [1, 2]) gl.disableVertexAttribArray(slot);
    start(this.programs.land);
    this.upload("land", null);
    gl.drawElements(gl.TRIANGLES, this.triangles, gl.UNSIGNED_INT, 0);

    const things = (names) => {
      const at = start(this.programs.thing);
      for (const name of names) {
        if (!counts[name]) continue;
        gl.uniform1f(at.strata, name === "sides" ? 1 : 0);
        gl.bindBuffer(gl.ARRAY_BUFFER, this.buffers[name]);
        [[3, 0], [3, 12], [4, 24]].forEach(([size, from], slot) => {
          gl.enableVertexAttribArray(slot);
          gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 4 * CORNER, from);
        });
        gl.drawArrays(gl.TRIANGLES, 0, counts[name]);
      }
    };
    things(["sides", "things"]);

    gl.disableVertexAttribArray(2);
    const at = start(this.programs.water);
    gl.uniform1f(at.time, time);
    gl.uniform1f(at.tall, tall);
    gl.uniform4f(at.warm, ...(warm ? [...rgb(warm).map((v) => v / 255), 1] : [0, 0, 0, 0]));
    this.upload("level", places);
    this.upload("normals", normals, 1);
    gl.drawElements(gl.TRIANGLES, this.triangles, gl.UNSIGNED_INT, 0);

    // The water at the sides of the block that face the eye.
    const wet = (k) => picture.depths[k] > 0.05;
    this.fillThings("cut", this.sides((k) => levels[k], (k) => Math.min(levels[k], bare[k]), () => [...DEEP, 0.78], (a, b) => wet(a) && wet(b)));
    things(["cut", "extra"]);
    view.push(-1e6, (c) => c.drawImage(canvas, 0, 0, view.width, view.height));
  }

  /** Without WebGL: squares of two cells, sorted by the view. */
  paintSlowly({ levels, depths }) {
    const { view, columns: n, rows: m, bare, land } = this;
    const { ground } = this.maps;
    const corner = (k, y) => [land[3 * k], y * this.tall, land[3 * k + 2]];
    for (let j = 0; j + 2 < m; j += 2) {
      for (let i = 0; i + 2 < n; i += 2) {
        const k = j * n + i;
        const wet = depths[k] > 0.05;
        const color = wet ? mix("#5db4e0", "#14508f", 1 - Math.exp(-depths[k] / 5)) : mix(colors.ink, ground[4 * k + 1] > 0.72 ? "#7fa857" : "#8c8279", 0.5 + 0.5 * ground[4 * k + 2]);
        view.polygon([k, k + 2, k + 2 * n + 2, k + 2 * n].map((q) => corner(q, wet ? levels[q] : bare[q])), { fill: color });
      }
    }
  }

  /** Where the pointer meets the ground or the water, as x and z, or null. */
  under(event, heights) {
    const { view, columns, rows, spacing, tall } = this;
    const { origin, direction } = view.ray(event);
    const at = (t) => origin.map((v, k) => v + t * direction[k]);
    const above = ([x, y, z]) => {
      const [i, j] = [Math.floor(x / spacing), Math.floor(z / spacing)];
      return i < 0 || j < 0 || i >= columns || j >= rows ? null : y - heights[j * columns + i] * tall;
    };
    for (let t = 0.5; t < 2; t += 0.002) {
      const p = at(t);
      const d = above(p);
      if (d !== null && d <= 0) return [p[0], p[2]];
    }
    return null;
  }
}

/** The mean of the squares around each cell. */
function blur(values, n, m, reach) {
  const pass = (from, count, lines, step, line) => {
    const to = new Float32Array(from.length);
    for (let j = 0; j < lines; j++) {
      const at = (i) => from[j * line + clamp(i, 0, count - 1) * step];
      let sum = 0;
      for (let i = -reach; i <= reach; i++) sum += at(i);
      for (let i = 0; i < count; i++) {
        to[j * line + i * step] = sum / (2 * reach + 1);
        sum += at(i + reach + 1) - at(i - reach);
      }
    }
    return to;
  };
  return pass(pass(values, n, m, 1, n), m, n, n, 1);
}
