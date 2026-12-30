// A pile of bodies that is computed in Rust: its steps with their run times, its picture, and thrown balls.

import { View, colors, fade, mix } from "./view.js";
import { add, mulAdd, dot, length, normalize, rotate, sub } from "./math.js";
import { solid } from "./solids.js";
import { Plot } from "./plot.js";
import { Stopwatch } from "./ui.js";

/** Seconds of one step. */
export const STEP = 1 / 120;
/** Gravity in m/s², and the radius of a thrown ball in meters. */
const [FALL, RADIUS] = [9.81, 0.09];
/** Seconds that the chart of the run times shows. */
const PAST = 12;

/** Colors of islands and patches, for the light and the dark theme. */
export const PALETTE = ["s1", "s2", "s3", "seq-1", "low", "good"];
export const paletteColor = (i) => colors[PALETTE[i % PALETTE.length]];

export class Pile {
  /** The arguments are the ones of `PileLab` in Rust. */
  constructor(PileLab, scene, size, flat = false) {
    this.lab = new PileLab(scene, size, flat);
    this.shapes = [];
    this.watches = { find: new Stopwatch(), group: new Stopwatch(), solve: new Stopwatch() };
    [this.time, this.wait] = [0, 0];
    this.look();
  }

  free() {
    this.lab.free();
  }

  /** Moves everything on by the time of a picture. Returns whether there was a step. */
  run(dt) {
    this.wait += Math.min(dt, 0.05);
    let steps = 0;
    while (this.wait >= STEP) {
      this.watches.find.run(() => this.lab.find());
      this.watches.group.run(() => this.lab.group(STEP));
      this.watches.solve.run(() => this.lab.solve(STEP));
      this.wait -= STEP;
      this.time += STEP;
      steps++;
    }
    if (steps) this.look();
    return steps > 0;
  }

  /** Milliseconds of one step, without the picture. */
  get cost() {
    const { find, group, solve } = this.watches;
    return find.value + group.value + solve.value;
  }

  /** Reads all bodies and contacts. */
  look() {
    const places = this.lab.places();
    const [islands, asleep] = [this.lab.islands(), this.lab.asleep()];
    this.bodies = Array.from(islands, (island, i) => {
      const [x, y, z, ...turn] = places.subarray(7 * i, 7 * i + 7);
      const { shape, points } = this.shape(i);
      return { ...shape, points, place: [x, y, z], turn, island, asleep: asleep[i] === 1, fixed: island < 0 };
    });
    const flat = this.lab.contacts();
    this.contacts = Array.from({ length: flat.length / 12 }, (_, i) => {
      const [x, y, z, u, v, w, depth, push, patch, order, body, other] = flat.subarray(12 * i, 12 * i + 12);
      return { place: [x, y, z], normal: [u, v, w], depth, push, patch, order, body, other };
    });
  }

  shape(i) {
    this.shapes[i] ??= read(this.lab.shape(i));
    return this.shapes[i];
  }

  /** The place of a point that is given in the frame of a body. */
  at(body, point) {
    return add(body.place, rotate(body.turn, point));
  }

  /** What `Solids` has to draw. */
  items(colorOf, shift = [0, 0, 0]) {
    return this.bodies.map((body, i) => {
      const color = colorOf(body, i);
      this.shapes[i].mesh ??= mesh(body);
      return { mesh: this.shapes[i].mesh, place: add(body.place, shift), turn: body.turn, color, core: mix(color, "#000000", 0.3) };
    });
  }

  /** Draws all bodies in the plane. */
  drawFlat(view, colorOf) {
    this.bodies.forEach((body, i) => {
      const color = colorOf(body, i);
      const edge = mix(color, "#000000", 0.3);
      if (body.radius) {
        view.ball(body.place, body.radius, color, { q: body.turn });
        return;
      }
      const corners = body.outline.map(([x, y]) => this.at(body, [x, y, 0]));
      view.polygon(corners, { fill: color, stroke: edge, width: 1.2 });
    });
  }

  /**
   * Throws a ball so that it hits `goal` after a flight from `from` with about `speed` in m/s. Gravity
   * pulls it down on the way, so it starts a bit upwards.
   */
  throw(from, goal, speed = 7) {
    const way = sub(goal, from);
    const time = length(way) / speed;
    const velocity = way.map((v, k) => v / time + (k === 1 ? 0.5 * FALL * time : 0));
    this.lab.throw(new Float64Array(from), new Float64Array(velocity), RADIUS);
    this.look();
  }

  /** The place that a ray from the eye hits first: a body that can move, or the floor. */
  under({ origin, direction }) {
    const way = normalize(direction);
    let near = way[1] < 0 ? -origin[1] / way[1] : 8;
    for (const body of this.bodies) {
      if (body.fixed) continue;
      const far = dot(sub(body.place, origin), way);
      if (far > 0 && far < near && length(sub(mulAdd(origin, way, far), body.place)) < 0.7 * body.reach) near = far;
    }
    return { goal: mulAdd(origin, way, near), way };
  }
}

/** Calls `hit` once after some seconds, unless the visitor does something first or wants no motion. */
export function firstHit(view, seconds, hit) {
  let wait = matchMedia("(prefers-reduced-motion: reduce)").matches ? Infinity : seconds;
  view.canvas.addEventListener("pointerdown", () => (wait = Infinity));
  return {
    stop: () => (wait = Infinity),
    tick(dt) {
      if (wait === Infinity || (wait -= dt) > 0) return;
      wait = Infinity;
      hit();
    },
  };
}

/** Calls `hit(event)` for a click, but not after a drag. */
export function onClick(view, hit) {
  let start = null;
  view.canvas.addEventListener("pointerdown", (e) => (start = [e.clientX, e.clientY]));
  view.canvas.addEventListener("pointerup", (e) => {
    if (start && Math.hypot(e.clientX - start[0], e.clientY - start[1]) < 5) hit(e);
    start = null;
  });
}

/** Throws at the place that was clicked in space, from the side of the eye. */
export function throwFromEye(pile, view, event) {
  const { goal, way } = pile.under(view.ray(event));
  const from = mulAdd(goal, way, -1.6);
  pile.throw([from[0], Math.max(0.3, from[1]), from[2]], goal);
}

/** The color of a body: gray if it never moves, the one of its island, and pale if it sleeps. */
export function islandColor(body) {
  if (body.fixed) return colors.shape;
  const color = paletteColor(body.island);
  return body.asleep ? mix(color, colors.stage, 0.62) : color;
}

/** The time of each step over the last seconds, and the share of bodies that are awake. */
export class IslandClock {
  constructor(canvas) {
    this.view = new View(canvas, { flat: true });
    this.clear();
  }

  clear() {
    this.past = [];
  }

  add(pile) {
    const moving = pile.bodies.filter((b) => !b.fixed);
    this.past.push([pile.time, pile.cost, moving.filter((b) => !b.asleep).length / moving.length]);
    while (pile.time - this.past[0][0] > PAST) this.past.shift();
  }

  numbers(pile) {
    const moving = pile.bodies.filter((b) => !b.fixed);
    const awake = moving.filter((b) => !b.asleep);
    const busy = pile.contacts.filter((c) => c.order >= 0 && !pile.bodies[c.body].asleep);
    return {
      islands: new Set(moving.map((b) => b.island)).size,
      awake: `${awake.length} of ${moving.length}`,
      contacts: busy.length,
      time: `${pile.cost.toFixed(2)} ms`,
    };
  }

  draw() {
    const { view, past } = this;
    view.clear();
    const end = Math.max(PAST, past.at(-1)?.[0] ?? 0);
    const most = Math.max(0.1, ...past.map((p) => p[1]));
    const plot = new Plot(view, { x: [end - PAST, end], y: [0, 1.15 * most], box: [52, 24, -12, -36] });
    plot.axes({ x: "Seconds", formatY: (v) => `${Number(v.toFixed(2))} ms` });
    plot.label(52, 14, "Awake", { color: colors.s2 });
    plot.label(104, 14, "Time of one step", { color: colors.s1 });
    plot.band(past.map(([t, , share]) => [t, 0, share * most]), fade(colors.s2, 0.25));
    plot.line(past.map(([t, cost]) => [t, cost]), colors.s1, 2);
    view.flush();
  }
}

/** An arrow along the normal of a contact, and a dot. */
export function drawContact(view, contact, color, { shift = [0, 0, 0], long = 0.12, radius = 4 } = {}) {
  const place = add(contact.place, shift);
  view.arrow(place, contact.normal.map((v) => v * long), fade(color, 0.8), 1.6, 1e3);
  view.dot(place, radius, color, { lift: 1e3 });
}

/** The numbers of `PileLab.shape`. */
function read([size, ...rest]) {
  if (!rest.length) return { shape: { radius: size, reach: size } };
  const outline = Array.from({ length: rest.length / 2 }, (_, i) => [rest[2 * i], rest[2 * i + 1]]);
  const reach = Math.hypot(size, Math.max(...outline.map(([x, y]) => Math.hypot(x, y))));
  return { shape: { outline, half: size, reach } };
}

/** The surface of a ball or of a prism. */
function mesh({ radius, outline, half }) {
  if (radius) {
    const [rows, columns] = [10, 18];
    const points = [];
    const triangles = [];
    for (let i = 0; i <= rows; i++) {
      for (let k = 0; k < columns; k++) {
        const [a, b] = [(Math.PI * i) / rows, (2 * Math.PI * k) / columns];
        points.push([radius * Math.sin(a) * Math.cos(b), radius * Math.cos(a), radius * Math.sin(a) * Math.sin(b)]);
        if (i === rows) continue;
        const [p, q] = [i * columns + k, i * columns + ((k + 1) % columns)];
        if (i > 0) triangles.push(p, q, q + columns);
        if (i < rows - 1) triangles.push(p, q + columns, p + columns);
      }
    }
    // A stripe, so that you can see it roll.
    return solid(points, triangles, (t) => t.every((p) => Math.abs(p[0]) < 0.36 * radius));
  }
  const n = outline.length;
  const points = [...outline.map(([x, y]) => [x, y, half]), ...outline.map(([x, y]) => [x, y, -half])];
  const triangles = [];
  for (let i = 0; i < n; i++) {
    const k = (i + 1) % n;
    if (i > 0 && k > 0) triangles.push(0, i, k, n, n + k, n + i);
    triangles.push(i, n + i, n + k, i, n + k, k);
  }
  return solid(points, triangles);
}
