// What the demos about texture coordinates share: a model with its map, and the picture of the map.

import { colors, fade, mix } from "./view.js";
import { box } from "./flat.js";
import { tone } from "./textured.js";
import { digits } from "./ui.js";

export const MODELS = {
  duck: { name: "Duck", target: [0, 0.32, 0], fit: [1.75, 1.3] },
  part: { name: "Cut part", target: [-0.2, 0.05, 0], fit: [1.75, 1.3] },
  ring: { name: "Ring", target: [0, 0, 0], fit: [1.6, 1.25] },
  knot: { name: "Knot", target: [0, 0, 0], fit: [1.75, 1.45] },
  ball: { name: "Ball", target: [0, 0, 0], fit: [1.5, 1.2] },
  cube: { name: "Cube", target: [0, 0, 0], fit: [1.7, 1.4] },
};
export const modelOptions = Object.entries(MODELS).map(([id, { name }]) => [id, name]);

export const MAPS = [
  ["unwrap", "Unwrapped"],
  ["planar", "From the front"],
  ["box", "From six sides"],
  ["cylinder", "Cylinder"],
  ["sphere", "Sphere"],
];

export const PAINTS = [
  ["board", "Checkerboard"],
  ["charts", "Charts"],
  ["angles", "Bent angles"],
  ["sizes", "Too large or small"],
];

/** Copies the numbers of a `UvAtlas` and frees it. */
export function unpackAtlas(atlas) {
  const names = ["positions", "uvs", "triangles", "charts", "stretch", "rings"];
  const copy = Object.fromEntries(names.map((name) => [name, atlas[name]()]));
  const [count, charts, seams, angles, sizes, used, twice] = atlas.numbers();
  copy.numbers = { count, charts, seams, angles, sizes, used, twice };
  copy.borders = bordersOf(copy.triangles);
  atlas.free();
  return copy;
}

/** Sides of triangles without a neighbor in the map, as pairs of corners. */
export function bordersOf(triangles) {
  const sides = new Set();
  const each = (work) => {
    for (let i = 0; i < triangles.length; i++) work(triangles[i], triangles[i % 3 === 2 ? i - 2 : i + 1]);
  };
  each((a, b) => sides.add(a * 0x4000000 + b));
  const out = [];
  each((a, b) => !sides.has(b * 0x4000000 + a) && out.push(a, b));
  return out;
}

/** A stretch as text. Triangles that a map squeezes to a line would make any number huge. */
export const times = (stretch) => (stretch > 50 ? "more than 50 ×" : `${digits(stretch, 3)} ×`);

/** 1 stays without a color, and twice as long as wide gets the full one. */
export const angleTone = (stretch) => mix(colors.shape, colors.s2, Math.min(1, stretch - 1));
/** Half the size is blue and twice the size is red. */
export const sizeTone = (size) => {
  const t = Math.max(-1, Math.min(1, Math.log2(Math.max(size, 1e-6))));
  return mix(colors.shape, t < 0 ? colors.high : colors.low, Math.abs(t));
};

/** Color of each triangle for one of the `PAINTS`, or null for the picture. */
export function paintOf(atlas, paint) {
  if (paint === "charts") return (t) => tone(atlas.charts[t]);
  if (paint === "angles") return (t) => angleTone(atlas.stretch[2 * t]);
  if (paint === "sizes") return (t) => sizeTone(atlas.stretch[2 * t + 1]);
  return () => null;
}

/** The square of a map on a sheet, and how to get there. */
export function square(view, margin = 10) {
  const side = Math.min(view.width, view.height) - 2 * margin;
  const [x, y] = [(view.width - side) / 2, (view.height - side) / 2];
  return { x, y, side, at: ([u, v]) => [x + u * side, y + v * side], from: ([px, py]) => [(px - x) / side, (py - y) / side] };
}

const corner = (atlas, v) => [atlas.uvs[2 * v], atlas.uvs[2 * v + 1]];

/** Draws the flat map. `picture` is a canvas, and `chosen` a list of triangles to mark. */
export function drawMap(view, atlas, { paint = () => null, picture, chosen = [], edges = true, margin = 10 }) {
  const c = view.context;
  const area = square(view, margin);
  view.clear();
  c.save();
  box(c, area.x, area.y, area.side, area.side, { fill: mix(colors.stage, colors.shape, 0.18), radius: 0 });
  c.beginPath();
  c.rect(area.x - 1, area.y - 1, area.side + 2, area.side + 2);
  c.clip();
  // The picture repeats, so a map that goes past its right end comes in again on the left.
  const past = atlas.uvs.some((u, i) => i % 2 === 0 && u > 1.001);
  const shifts = past ? [0, -1] : [0];
  const path = (list, shift) => {
    const way = new Path2D();
    for (const t of list) {
      const p = [0, 1, 2].map((k) => {
        const [u, v] = corner(atlas, atlas.triangles[3 * t + k]);
        return area.at([u + shift, v]);
      });
      // Triangles that lie the other way round would make holes where they cover others.
      const turned = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) < (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
      if (turned) p.reverse();
      way.moveTo(...p[0]);
      way.lineTo(...p[1]);
      way.lineTo(...p[2]);
      way.closePath();
    }
    return way;
  };
  const all = Array.from({ length: atlas.triangles.length / 3 }, (_, t) => t);
  const groups = new Map();
  for (const t of all) {
    const color = paint(t);
    groups.has(color) ? groups.get(color).push(t) : groups.set(color, [t]);
  }
  for (const shift of shifts) {
    for (const [color, list] of groups) {
      const way = path(list, shift);
      if (color) {
        c.fillStyle = color;
        c.fill(way);
        c.strokeStyle = color;
        c.lineWidth = 0.6;
        c.stroke(way);
      } else if (picture) {
        c.save();
        c.clip(way);
        c.drawImage(picture, area.x, area.y, area.side, area.side);
        c.restore();
      }
    }
    if (edges) {
      c.strokeStyle = fade(colors.ink, 0.28);
      c.lineWidth = 0.5;
      c.stroke(path(all, shift));
    }
    const line = new Path2D();
    for (let i = 0; i < atlas.borders.length; i += 2) {
      const [a, b] = [corner(atlas, atlas.borders[i]), corner(atlas, atlas.borders[i + 1])].map(([u, v]) => area.at([u + shift, v]));
      line.moveTo(...a);
      line.lineTo(...b);
    }
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.25;
    c.stroke(line);
    if (chosen.length) {
      const way = path(chosen, shift);
      c.fillStyle = colors.bad;
      c.fill(way);
      c.strokeStyle = colors.bad;
      c.lineWidth = 4;
      c.lineJoin = "round";
      c.stroke(way);
    }
  }
  c.restore();
  box(c, area.x, area.y, area.side, area.side, { stroke: colors.line, radius: 0 });
}

const inside = (p, [a, b, c]) => {
  const side = (q, r) => (r[0] - q[0]) * (p[1] - q[1]) - (r[1] - q[1]) * (p[0] - q[0]);
  const [x, y, z] = [side(a, b), side(b, c), side(c, a)];
  return (x >= 0 && y >= 0 && z >= 0) || (x <= 0 && y <= 0 && z <= 0);
};

/** All triangles that lie at a place of the map. */
export function underPlace(atlas, place) {
  const found = [];
  for (let t = 0; t < atlas.triangles.length / 3; t++) {
    const p = [0, 1, 2].map((k) => corner(atlas, atlas.triangles[3 * t + k]));
    if (inside(place, p) || inside([place[0] + 1, place[1]], p)) found.push(t);
  }
  return found;
}

/** Where a corner is on the screen while the model unfolds, the same as in textured.js. */
export function onScreen(view, atlas, v, flatness, side) {
  const [x, y, z] = view.toView([0, 1, 2].map((k) => atlas.positions[3 * v + k]));
  const [u, w] = corner(atlas, v);
  const to = [(u - 0.5) * side[0], (0.5 - w) * side[1], 0];
  const p = [x, y, z].map((value, k) => value + (to[k] - value) * flatness);
  const scale = (view.scale * view.far) / Math.max(view.far - p[2], 0.05 * view.far);
  return [view.width / 2 + p[0] * scale, view.height / 2 - p[1] * scale, p[2]];
}

/** The nearest triangle under a pixel that faces the reader. */
export function underPixel(view, atlas, pixel, flatness, side) {
  const screen = Array.from({ length: atlas.positions.length / 3 }, (_, v) => onScreen(view, atlas, v, flatness, side));
  let best = null;
  for (let t = 0; t < atlas.triangles.length / 3; t++) {
    const p = [0, 1, 2].map((k) => screen[atlas.triangles[3 * t + k]]);
    if (!inside(pixel, p)) continue;
    const depth = (p[0][2] + p[1][2] + p[2][2]) / 3;
    if (!best || depth > best.depth) best = { t, depth };
  }
  return best ? [best.t] : [];
}
