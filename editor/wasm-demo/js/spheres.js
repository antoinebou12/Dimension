// Small spheres that show what a shading does. Drawn once per kind, pixel by pixel.
import { h, paint } from "./dom.js";
import { icon } from "./icons.js";

const SIZE = 56;
const light = [-0.48, 0.62, 0.62];
const base = [0.86, 0.36, 0.24];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const times = (c, k) => c.map((v) => v * k);
const plus = (a, b) => a.map((v, i) => v + b[i]);
const gray = (v) => [v, v, v];
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const sky = (n) => [0.3 + 0.35 * n[1], 0.36 + 0.38 * n[1], 0.46 + 0.42 * n[1]].map((v) => Math.max(0.05, v));
const shine = (n, power) => Math.max(0, dot(n, [-0.26, 0.34, 0.9])) ** power;

/** Color of the sphere at the normal `n`, by the id of the shading. */
const LOOKS = {
  pbr: (n, d) => plus(plus(times(base, 0.2 + 0.85 * d), times(sky(n), 0.16 + 0.5 * (1 - n[2]) ** 3)), gray(1.1 * shine(n, 90) + 0.2 * shine(n, 12))),
  matte: (_n, d) => times(base, 0.24 + 0.72 * Math.sqrt(d)),
  phong: (n, d) => plus(times(base, 0.12 + 0.9 * d), gray(0.9 * shine(n, 26))),
  toon: (n, d) => (n[2] < 0.32 ? gray(0.06) : times(base, d > 0.72 ? 1.12 : d > 0.32 ? 0.78 : 0.42)),
  gooch: (n, d) => (n[2] < 0.3 ? gray(0.08) : plus(mix([0.16, 0.2, 0.52], [0.86, 0.62, 0.3], Math.min(1, 1.2 * d)), gray(0.5 * shine(n, 60)))),
  hatching: (n, d) => {
    if (n[2] < 0.26) return gray(0.1);
    const line = (a, b, least) => 1 - d > least && Math.abs(((a * n[0] + b * n[1]) * 5) % 1) < 0.34;
    return line(1, 1, 0.42) || line(1, -1, 0.72) ? gray(0.16) : [0.95, 0.93, 0.88];
  },
  ink: (n, d) => (n[2] < 0.26 ? gray(0.12) : mix(times(base, 0.62), [0.98, 0.88, 0.82], Math.round(d * 3 + 0.25 * Math.sin(9 * n[0]) * Math.sin(7 * n[1])) / 3)),
  halftone: (n, d) => {
    const a = (n[0] + n[1]) * 7, b = (n[0] - n[1]) * 7;
    return Math.hypot(a - Math.round(a), b - Math.round(b)) < 0.62 * Math.sqrt(1 - d) ? times(base, 0.35) : plus(times(base, 0.8), gray(0.2));
  },
  blueprint: (n, d) => (n[2] < 0.3 ? gray(0.95) : times([0.16, 0.36, 0.66], 0.75 + 0.4 * d)),
  xray: (n) => plus(times([0.35, 0.75, 1], 0.12 + 0.95 * (1 - n[2]) ** 1.6), [0.02, 0.05, 0.1]),
  clay: (_n, d) => gray(0.22 + 0.6 * d),
  flat: (n) => times(base, 0.2 + 0.85 * Math.max(0, dot(n.map((v) => Math.round(v * 2.4) / 2.4), light))),
  albedo: () => base,
  normals: (n) => n.map((v) => v * 0.5 + 0.5),
  depth: (n) => gray(0.15 + 0.8 * n[2]),
  roughness: (n) => gray(0.5 + 0.18 * Math.sin(n[0] * 9) * Math.sin(n[1] * 9)),
  metallic: (n) => gray(n[1] > 0.12 * Math.sin(n[0] * 6) ? 0.95 : 0.08),
  uv: (n) => {
    const u = Math.floor((Math.atan2(n[0], n[2]) / Math.PI) * 6 + 20), v = Math.floor((Math.asin(n[1]) / Math.PI) * 6 + 20);
    return (u + v) % 2 ? [0.9, 0.9, 0.92] : [0.25, 0.6, 0.85];
  },
  id: (n) => (n[0] + n[1] * 0.4 > 0.05 ? [0.95, 0.72, 0.25] : [0.35, 0.62, 0.95]),
  environment: (n) => sky([n[0], n[1] * 1.2, n[2]]),
};

const known = new Map();
/** Canvas with the sphere, or the icon if the shading is not known here. */
export function sphere(id, name = "sphere") {
  const look = LOOKS[id];
  if (!look) return icon(name);
  if (!known.has(id)) {
    const rgba = new Uint8ClampedArray(SIZE * SIZE * 4);
    const r = SIZE / 2;
    for (let i = 0; i < SIZE * SIZE; i++) {
      const x = ((i % SIZE) + 0.5 - r) / r, y = (r - Math.floor(i / SIZE) - 0.5) / r;
      const q = Math.hypot(x, y);
      if (q > 1) continue;
      const n = [x, y, Math.sqrt(1 - q * q)];
      const c = look(n, Math.max(0, dot(n, light)));
      for (let k = 0; k < 3; k++) rgba[i * 4 + k] = 255 * Math.min(1, c[k]) ** 0.88;
      rgba[i * 4 + 3] = 255 * Math.min(1, (1 - q) * r);
    }
    known.set(id, rgba);
  }
  return paint(h("canvas", { class: "ball", "aria-hidden": "true" }), known.get(id), SIZE, SIZE);
}
