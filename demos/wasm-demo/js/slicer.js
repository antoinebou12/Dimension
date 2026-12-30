// What the pages of both slicers draw: layers from above, and a part that grows line by line.

import { Pixels } from "./pixels.js";
import { View, colors, fade, mix } from "./view.js";

/** Splits a list of lines from Rust into `{ tag, points }`. */
export function unpackLines(flat) {
  const lines = [];
  for (let i = 0; i < flat.length;) {
    const [tag, count] = [flat[i], flat[i + 1]];
    const points = [];
    for (let k = 0; k < count; k++) points.push([flat[i + 2 + 2 * k], flat[i + 3 + 2 * k]]);
    lines.push({ tag, points });
    i += 2 + 2 * count;
  }
  return lines;
}

/** Splits a list of triangles into three corners each. */
export function unpackTriangles(flat) {
  return Array.from({ length: flat.length / 9 }, (_, t) =>
    [0, 1, 2].map((k) => [flat[9 * t + 3 * k], flat[9 * t + 3 * k + 1], flat[9 * t + 3 * k + 2]]));
}

/** Half the width along x and y, and the height, of a list of triangles. */
export function sizeOf(triangles) {
  const size = [0, 0, 0];
  for (const p of triangles.flat()) p.forEach((v, k) => (size[k] = Math.max(size[k], Math.abs(v))));
  return size;
}

/** In the printer z points up, in the view it is y. */
export const upright = ([x, y, z]) => [x, z, -y];
/** The same part upside down, as it hangs in a resin printer. */
export const hanging = ([x, y, z]) => [x, -z, y];

/** Draws with shadows of the background around the letters, so that text is readable anywhere. */
export function label(c, text, x, y, { color = colors.ink, align = "left", size = 13, halo = colors.stage } = {}) {
  c.font = `600 ${size}px system-ui, sans-serif`;
  c.textAlign = align;
  c.textBaseline = "alphabetic";
  c.lineJoin = "round";
  c.lineWidth = 4;
  c.strokeStyle = halo;
  c.strokeText(text, x, y);
  c.fillStyle = color;
  c.fillText(text, x, y);
  c.textAlign = "left";
}

/** A layer seen from above, in millimeters. */
export class Sheet {
  constructor(canvas) {
    this.view = new View(canvas, { flat: true });
  }

  get c() {
    return this.view.context;
  }

  /** Shows this many millimeters to each side of the middle. */
  fit(x, y) {
    const { view } = this;
    if (view.fit[0] === x && view.fit[1] === y) return;
    view.fit = [x, y];
    view.resize();
  }

  at([x, y]) {
    const { view, lens } = this;
    const [px, py] = lens ? lens.place : [0, 0];
    const more = lens ? lens.zoom : 1;
    const [u, v] = [px + more * (x - px), py + more * (y - py)];
    return [view.width / 2 + u * view.scale, view.height / 2 - v * view.scale];
  }

  /** Draws again inside of a circle, larger. The place in its middle stays where it is. */
  magnify(place, zoom, radius, draw) {
    const { c } = this;
    const [x, y] = this.at(place);
    const circle = () => {
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
    };
    c.save();
    circle();
    c.fillStyle = colors.stage;
    c.fill();
    c.clip();
    this.lens = { place, zoom };
    draw();
    this.lens = null;
    c.restore();
    circle();
    c.strokeStyle = colors.s2;
    c.lineWidth = 3;
    c.stroke();
  }

  /** Draws an image of the screen of a resin printer. */
  image(pixels, screen) {
    const [x, y] = this.at([screen.x, screen.y + screen.height * screen.pixel]);
    const [right, bottom] = this.at([screen.x + screen.width * screen.pixel, screen.y]);
    pixels.draw(this.c, x, y, right - x, bottom - y);
  }

  /** From the pixels of a pointer event to millimeters. */
  place(event) {
    const [x, y] = this.view.unproject(event);
    return [x, y];
  }

  /** Clears the sheet and draws a grid with 5 mm, and a bar with 10 mm. */
  clear(title) {
    const { view, c } = this;
    view.clear();
    c.lineWidth = 1;
    c.strokeStyle = colors.line;
    c.beginPath();
    const [wide, high] = [view.width / 2 / view.scale, view.height / 2 / view.scale];
    for (let v = -5 * Math.floor(wide / 5); v <= wide; v += 5) {
      const [x] = this.at([v, 0]);
      c.moveTo(x, 0);
      c.lineTo(x, view.height);
    }
    for (let v = -5 * Math.floor(high / 5); v <= high; v += 5) {
      const [, y] = this.at([0, v]);
      c.moveTo(0, y);
      c.lineTo(view.width, y);
    }
    c.stroke();
    this.title = title;
  }

  /** Title and scale, on top of everything else. */
  finish() {
    const { view, c } = this;
    if (this.title) label(c, this.title, 12, 22);
    const [x, y] = [12, view.height - 12];
    const long = 10 * view.scale;
    c.beginPath();
    c.moveTo(x, y - 5);
    c.lineTo(x, y);
    c.lineTo(x + long, y);
    c.lineTo(x + long, y - 5);
    c.strokeStyle = colors["ink-2"];
    c.lineWidth = 1.5;
    c.stroke();
    label(c, "10 mm", x + long + 8, y + 1, { color: colors["ink-2"], size: 12 });
  }

  trace(points, close) {
    const { c } = this;
    points.forEach((p, i) => (i ? c.lineTo(...this.at(p)) : c.moveTo(...this.at(p))));
    if (close) c.closePath();
  }

  /** Fills the inside of loops. Holes run the other way around, so they stay empty. */
  fill(lines, color) {
    const { c } = this;
    c.beginPath();
    for (const { points } of lines) this.trace(points, true);
    c.fillStyle = color;
    c.fill("nonzero");
  }

  /** Draws lines with a width in pixels, or in millimeters if `real` is set. */
  stroke(lines, color, width = 2, { close = false, dash, real = false } = {}) {
    const { c, view } = this;
    c.beginPath();
    for (const { points } of lines) this.trace(points, close);
    c.strokeStyle = color;
    c.lineWidth = real ? Math.max(1, width * view.scale) : width;
    c.lineCap = "round";
    c.lineJoin = "round";
    c.setLineDash(dash ?? []);
    c.stroke();
    c.setLineDash([]);
  }

  dot(p, radius, color, ring = colors.stage) {
    const { c } = this;
    c.beginPath();
    c.arc(...this.at(p), radius, 0, 7);
    c.strokeStyle = ring;
    c.lineWidth = 3;
    c.stroke();
    c.fillStyle = color;
    c.fill();
  }

  /** Small arrowheads along a loop, about every `gap` pixels. */
  heads(points, color, gap = 70) {
    const { c, view } = this;
    let rest = gap / 2;
    c.fillStyle = color;
    points.forEach((a, i) => {
      const b = points[(i + 1) % points.length];
      const [p, q] = [this.at(a), this.at(b)];
      const long = Math.hypot(q[0] - p[0], q[1] - p[1]);
      const [ux, uy] = [(q[0] - p[0]) / long, (q[1] - p[1]) / long];
      while (rest < long) {
        const [x, y] = [p[0] + ux * rest, p[1] + uy * rest];
        c.beginPath();
        c.moveTo(x + 7 * ux, y + 7 * uy);
        c.lineTo(x - 4 * ux - 5 * uy, y - 4 * uy + 5 * ux);
        c.lineTo(x - 4 * ux + 5 * uy, y - 4 * uy - 5 * ux);
        c.fill();
        rest += gap;
      }
      rest -= long;
    });
    return view;
  }
}

/** The color of each kind of move: travel, support, wall, infill. */
export const kindColor = (kind) => [colors.muted, colors.shape, colors.s1, colors.s3][kind];

/** The way of a nozzle, ready to draw. Each move is x, y, z, kind, filament and seconds. */
export class NozzlePath {
  constructor(moves, starts, width, thickness) {
    Object.assign(this, { moves, starts, width, thickness });
    this.count = moves.length / 6;
    this.times = new Float64Array(this.count + 1);
    this.filament = new Float64Array(this.count + 1);
    for (let i = 0; i < this.count; i++) {
      this.times[i + 1] = this.times[i] + moves[6 * i + 5];
      this.filament[i + 1] = this.filament[i] + moves[6 * i + 4];
    }
  }

  /** Seconds for everything. */
  get seconds() {
    return this.times[this.count];
  }

  first(layer) {
    return layer < this.starts.length ? this.starts[layer] : this.count;
  }

  kind(i) {
    return this.moves[6 * i + 3];
  }

  /** Where move `i` starts. */
  from(i) {
    return i > 0 ? this.to(i - 1) : [0, 0, 0];
  }

  to(i) {
    return [this.moves[6 * i], this.moves[6 * i + 1], this.moves[6 * i + 2]];
  }

  /** The move at a time, and the share of it that is done. */
  at(time) {
    let [low, high] = [0, this.count - 1];
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      if (this.times[middle] <= time) low = middle;
      else high = middle - 1;
    }
    const long = this.times[low + 1] - this.times[low];
    const share = long > 0 ? Math.min(1, (time - this.times[low]) / long) : 1;
    return { move: low, share, place: this.between(low, share) };
  }

  between(i, share) {
    const [a, b] = [this.from(i), this.to(i)];
    return a.map((v, k) => v + share * (b[k] - v));
  }

  layerOf(move) {
    let layer = 0;
    while (layer + 1 < this.starts.length && this.starts[layer + 1] <= move) layer++;
    return layer;
  }
}

/** How many shades of light a line can have, by its direction. */
const SHADES = 6;

/** Draws printed lines in 3D. Finished layers are kept as an image until the view turns. */
export class PrintPainter {
  constructor(view) {
    this.view = view;
    this.cache = document.createElement("canvas");
    this.key = "";
    this.done = 0;
  }

  /** Draws all moves before `until`, which can end in the middle of a move. */
  draw(path, until, { supports = true } = {}) {
    const { view, cache } = this;
    const layer = path.layerOf(Math.min(Math.floor(until), path.count - 1));
    const key = [view.yaw, view.pitch, view.width, view.height, view.fit, view.target, colors.s1, colors.stage, supports].join();
    const c = cache.getContext("2d");
    if (key !== this.key || path !== this.path || layer < this.done) {
      Object.assign(this, { key, path, done: 0 });
      [cache.width, cache.height] = [view.canvas.width, view.canvas.height];
      this.project(path);
    }
    const ratio = cache.width / view.width;
    c.setTransform(ratio, 0, 0, ratio, 0, 0);
    for (; this.done < layer; this.done++) this.layer(c, this.done, path.first(this.done + 1), supports);
    view.context.drawImage(cache, 0, 0, view.width, view.height);
    this.layer(view.context, layer, until, supports);
  }

  /** Places of all points on the screen: the middle of a line, and its lower side. */
  project(path) {
    const { view } = this;
    this.points = new Float32Array(4 * (path.count + 1));
    for (let i = 0; i <= path.count; i++) {
      const [x, y, z] = path.from(i);
      const [px, py, , k] = view.project(upright([x, y, z]));
      const low = view.project(upright([x, y, z - path.thickness]));
      this.points.set([px, py, low[0], low[1]], 4 * i);
      if (i === 0) this.k = k;
    }
  }

  layer(c, layer, until, supports) {
    const { path, points, view } = this;
    const first = path.first(layer);
    const last = Math.min(Math.ceil(until), path.first(layer + 1));
    const groups = new Map();
    for (let i = first; i < last; i++) {
      const kind = path.kind(i);
      if (kind === 0 || (kind === 1 && !supports)) continue;
      const [a, b] = [path.from(i), path.to(i)];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const long = Math.hypot(dx, dy) || 1;
      // Light comes from the front left. A line has two sides, so only the axis counts.
      // Supports are all alike, so every other wall is darker to tell them apart.
      const lit = kind === 1 ? Math.round(a[0] / (3 * path.width)) & 1 : Math.abs(0.8 * dy + 0.6 * dx) / long;
      const name = 10 * kind + Math.min(SHADES - 1, Math.floor(lit * SHADES));
      if (!groups.has(name)) groups.set(name, []);
      groups.get(name).push(i);
    }
    const width = Math.max(1, path.width * view.scale * 0.98);
    c.lineCap = "round";
    c.lineJoin = "round";
    const order = [...groups].sort((a, b) => a[0] - b[0]);
    for (const side of [2, 0]) {
      for (const [name, moves] of order) {
        const base = kindColor(Math.floor(name / 10));
        const dark = name < 20 ? 0.24 : 0.42;
        const lit = (name % 10) / (SHADES - 1);
        c.strokeStyle = side ? mix(base, "#000000", dark - 0.2 * lit) : mix(base, "#ffffff", 0.06 + 0.2 * lit);
        c.lineWidth = side ? width : 0.86 * width;
        c.beginPath();
        let end = -1;
        for (const i of moves) {
          const [p, q] = [4 * i + side, 4 * (i + 1) + side];
          if (end !== i) c.moveTo(points[p], points[p + 1]);
          const share = Math.min(1, until - i);
          c.lineTo(points[p] + share * (points[q] - points[p]), points[p + 1] + share * (points[q + 1] - points[p + 1]));
          end = i + 1;
        }
        c.stroke();
      }
    }
  }
}

/** A nozzle with its tip at a place on the screen. */
export function drawNozzle(c, x, y, size = 1) {
  const s = 11 * size;
  const shape = (points, color) => {
    c.beginPath();
    points.forEach(([dx, dy], i) => (i ? c.lineTo(x + s * dx, y + s * dy) : c.moveTo(x + s * dx, y + s * dy)));
    c.closePath();
    c.fillStyle = color;
    c.strokeStyle = colors.stage;
    c.lineWidth = 1.5;
    c.lineJoin = "round";
    c.stroke();
    c.fill();
  };
  shape([[-0.18, 0], [0.18, 0], [0.8, -1], [-0.8, -1]], colors.s2);
  shape([[-1.25, -1], [1.25, -1], [1.25, -2.2], [-1.25, -2.2]], mix(colors["ink-2"], colors.stage, 0.15));
  shape([[-0.45, -2.2], [0.45, -2.2], [0.45, -3.4], [-0.45, -3.4]], mix(colors["ink-2"], colors.stage, 0.45));
}

/** The plate of a printer, as a grid of 5 mm. */
export function drawPlate(view, size, height = 0) {
  const c = view.context;
  const at = (x, y) => view.project([x, height, -y]);
  const corners = [at(-size, -size), at(size, -size), at(size, size), at(-size, size)];
  c.beginPath();
  corners.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.closePath();
  c.fillStyle = fade(colors.shape, 0.2);
  c.strokeStyle = colors.muted;
  c.lineWidth = 1;
  c.fill();
  c.stroke();
  c.beginPath();
  for (let v = -size + 5; v < size; v += 5) {
    for (const [a, b] of [[at(v, -size), at(v, size)], [at(-size, v), at(size, v)]]) {
      c.moveTo(a[0], a[1]);
      c.lineTo(b[0], b[1]);
    }
  }
  c.strokeStyle = colors.line;
  c.stroke();
}

/** Cuts a triangle at a height. Returns the corners of the lower and of the upper piece. */
export function pieces(triangle, z) {
  const [low, high] = [[], []];
  triangle.forEach((a, i) => {
    const b = triangle[(i + 1) % 3];
    (a[2] < z ? low : high).push(a);
    if (a[2] < z !== b[2] < z) {
      const t = (z - a[2]) / (b[2] - a[2]);
      const p = a.map((v, k) => v + t * (b[k] - v));
      low.push(p);
      high.push(p);
    }
  });
  return [low, high];
}

/** The direction in which a triangle of the part looks. */
export function facing([a, b, d]) {
  const [u, v] = [b.map((x, k) => x - a[k]), d.map((x, k) => x - a[k])];
  const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
  const long = Math.hypot(...n) || 1;
  return n.map((x) => x / long);
}

/**
 * A part that is cut at a height: the lower piece is solid and the rest looks like glass. `place`
 * is `upright` or `hanging`, `marked` picks triangles to point out, and `between` draws on the cut.
 */
export function drawCutPart(view, triangles, z, place, { marked = () => false, strength = 0.9, color = colors.shape, between, ghost = true } = {}) {
  const rest = [];
  triangles.forEach((corners, i) => {
    const [low, high] = pieces(corners, z);
    const special = marked(i);
    const fill = view.shade(special ? mix(colors.shape, colors.s2, strength) : color, place(facing(corners)));
    if (low.length > 2) view.polygon(low.map(place), { fill, stroke: mix(fill, colors["ink-2"], 0.35), width: 0.7, cull: true });
    if (high.length > 2) rest.push([high.map(place), special]);
  });
  view.flush();
  between?.();
  view.flush();
  if (!ghost) return;
  for (const [high, special] of rest) {
    view.polygon(high, { fill: fade(special ? colors.s2 : color, special ? 0.55 : 0.16), stroke: fade(colors["ink-2"], special ? 0.8 : 0.22), width: 0.7, cull: true });
  }
  view.flush();
}

/** The screen of a resin printer as numbers with names. */
export function unpackScreen([x, y, pixel, width, height]) {
  return { x, y, pixel, width, height };
}

/** Colors for the pixels of a layer. The first row of a picture is at the bottom of the image. */
export class Mask {
  constructor(screen) {
    this.screen = screen;
    this.pixels = new Pixels(screen.width, screen.height);
  }

  /** Asks for red, green, blue and opacity of each pixel of the layer. */
  paint(colorOf) {
    const { width, height } = this.screen;
    const bytes = new Uint8ClampedArray(4 * width * height);
    for (let row = 0; row < height; row++) {
      for (let x = 0; x < width; x++) bytes.set(colorOf(row * width + x), 4 * ((height - 1 - row) * width + x));
    }
    return this.pixels.rgba(bytes);
  }
}
