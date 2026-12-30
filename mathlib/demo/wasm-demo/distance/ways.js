/** Three ways from A to B, and all points that are as far away as B: a diamond, a circle or a square. */
import { colors, fade } from "../../demos/js/view.js";
import { cross, normalize, sub } from "../../demos/js/math.js";
import { caption, choice, controls, h, readouts } from "../../demos/js/ui.js";
import { Space, plus, times } from "../linear/space.js";
import { METRICS, TITLES, fixed, measures, num } from "./measure.js";

const START = { 2: [[-1, -1], [3, 1]], 3: [[-1, -1, 0], [2, 1, 1]] };
const SHAPES = { streets: ["diamond", "diamond with eight sides"], straight: ["circle", "ball"], king: ["square", "cube"] };

/** The slider goes from 0 to 1, and p from 1 to infinity, with the straight line in the middle. */
const power = (s) => (s > 0.985 ? Infinity : 1 / (1 - s));
const place = (p) => 1 - 1 / p;
const show = (p) => (p === Infinity ? "∞" : fixed(p, p < 10 ? 2 : 0).replace(/\.0+$/, ""));

const TURNS = 96;
const RING = Array.from({ length: TURNS + 1 }, (_, i) => [Math.cos((2 * Math.PI * i) / TURNS), Math.sin((2 * Math.PI * i) / TURNS)]);

/** A net on the faces of a cube. Its lines go along all edges of the diamond and of the cube. */
const NET = (() => {
  const n = 8;
  const quads = [];
  for (let axis = 0; axis < 3; axis++)
    for (const side of [1, -1])
      for (let i = 0; i < n; i++)
        for (let k = 0; k < n; k++) {
          const at = (u, v) => [0, 1, 2].map((j) => (j === axis ? side : (2 * (j === (axis + 1) % 3 ? u : v)) / n - 1));
          const corners = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
          quads.push(side > 0 ? corners : corners.reverse());
        }
  return quads;
})();

export function mount(root, lib) {
  const { minkowski } = measures(lib);
  let [a, b] = START[2];
  let [s, goal, p] = [0, null, 1];

  const bar = h("div", { class: "distance-bar" });
  root.append(bar);
  const way = choice(bar, "How to measure", Object.keys(METRICS).map((key) => [key, TITLES[key]]), "streets", (key) => (goal = place(METRICS[key])));
  const dims = choice(bar, "Dimensions", [[2, "2D"], [3, "3D"]], 2, (n) => {
    space.flat = n === 2;
    [a, b] = START[n];
    change();
  });
  const space = new Space(root, "The points A and B, the way between them, and all points that are as far from A as B. Drag A and B.", {
    handles: () => [{ at: b, move: (q) => ((b = q), change()) }, { at: a, move: (q) => ((a = q), change()) }],
  });
  const slider = controls(root).slider("Exponent p =", { min: 0, max: 1, step: 0.01, value: 0, format: (x) => show(power(x)) }, (x) => {
    goal = null;
    slide(x);
    way.value = named();
  });
  const out = readouts(root, { streets: TITLES.streets, straight: TITLES.straight, king: TITLES.king, now: "With this p" });
  const say = caption(root);

  /** The name of p, if it is one of the three. */
  const named = () => Object.keys(METRICS).find((key) => Math.abs(place(METRICS[key]) - s) < 0.006);

  function slide(to) {
    s = to;
    p = power(s);
    slider.value = s;
    if (named()) way.value = named();
    change();
  }

  function change() {
    const far = Object.fromEntries(Object.entries(METRICS).map(([key, q]) => [key, minkowski(a, b, q)]));
    const now = minkowski(a, b, p);
    out.set({ streets: num(far.streets), straight: num(far.straight), king: num(far.king), now: num(now) });
    const sides = a.map((x, i) => num(Math.abs(b[i] - x)));
    const key = named();
    const all = key ? ` All points that are as far from A as B form a ${SHAPES[key][dims.value - 2]}.` : "";
    say({
      streets: `In a city with straight streets, one can only walk along the axes: ${sides.join(" + ")} = ${num(far.streets)}. Every way without a detour is this long.${all}`,
      straight: `As a bird flies. The sides meet at right angles, so Pythagoras helps: √(${sides.map((x) => `${x}²`).join(" + ")}) = ${num(far.straight)}.${all}`,
      king: `A king in chess may also move diagonally, and that costs no more than a straight move. So only the longest of the sides ${sides.join(", ")} counts: ${num(far.king)}.${all}`,
    }[key] ?? `Raise each side to the power p = ${show(p)}, add them, and take the root: ${num(now)}. The larger p is, the more the longest side counts.`);
    space.aim(around(a, far.streets));
    draw();
  }

  const around = (middle, r) => middle.flatMap((_, i) => [r, -r].map((x) => middle.map((m, k) => m + (k === i ? x : 0))));

  /** The point in this direction that is r away from A. */
  const reach = (direction, r, q) => plus(a, times(direction, r / minkowski(direction, direction.map(() => 0), q)));

  function route() {
    const key = named();
    if (key === "streets") return [a, ...a.map((_, i) => a.map((x, k) => (k <= i ? b[k] : x)))];
    if (key !== "king") return [a, b];
    // First along all axes at once, and then without those that have arrived.
    const sides = a.map((x, i) => Math.abs(b[i] - x));
    return [0, ...sides.toSorted((x, y) => x - y)].map((far) => a.map((x, i) => x + Math.sign(b[i] - x) * Math.min(far, sides[i])));
  }

  function ring(q, color, width, faint) {
    const r = minkowski(a, b, q);
    const points = RING.map((d) => reach(d, r, q));
    if (!faint) space.polygon(points, { fill: fade(color, 0.12), lift: -50 });
    points.slice(1).forEach((point, i) => (!faint || i % 2) && space.line(points[i], point, color, width, { lift: faint ? -30 : -20 }));
  }

  function ball() {
    const r = minkowski(a, b, p);
    if (r < 1e-9) return;
    for (const quad of NET) {
      const points = quad.map((d) => reach(d, r, p));
      const [x, y, z] = normalize(cross(sub(points[2], points[0]), sub(points[3], points[1])));
      const color = space.view.shade(colors.s3, [x, z, -y]);
      space.polygon(points, { fill: fade(color, 0.3), stroke: fade(color, 0.16), width: 0.8 });
    }
  }

  function draw() {
    space.start();
    space.ground({ reach: Math.max(2, ...a.map(Math.abs), ...b.map(Math.abs)) });
    if (space.flat) {
      for (const [key, q] of Object.entries(METRICS)) if (key !== named()) ring(q, fade(colors.muted, 0.8), 1.4, true);
      ring(p, colors.s3, 3);
    } else ball();
    // The way stays in front of the shape around it.
    const points = route();
    if (points.length > 2) space.line(a, b, fade(colors.ink, 0.5), 1.5, { dash: [4, 5], lift: 80 });
    points.slice(1).forEach((point, i) => space.line(points[i], point, colors.s2, 5, { lift: 83 }));
    for (const point of points.slice(1, -1)) space.dot(point, colors.s2, { radius: 5, lift: 84 });
    for (const [point, name, side] of [[a, "A", -1], [b, "B", 1]]) {
      space.handle(point, colors.s1);
      space.dot(point, colors.s1, { lift: 86 });
      space.label(space.pixel(point, 20 * side, -14 * side), name, colors.s1);
    }
    space.finish();
  }

  change();
  return {
    frame(dt) {
      if (goal !== null) {
        const next = s + (goal - s) * (1 - Math.exp(-7 * dt));
        const there = Math.abs(next - goal) < 0.004;
        slide(there ? goal : next);
        if (there) goal = null;
      }
      if (space.tick(dt)) draw();
    },
    redraw: draw,
  };
}
