/**
 * Shapes for the demos about decompositions, drawn into a `Space` of space.js: bowls, the round
 * shape that a matrix makes of a ball, mirrors, and clouds of points. Matrices are flat, row by row.
 */
import { colors, fade, mix } from "../../demos/js/view.js";
import { normalize } from "../../demos/js/math.js";
import { h } from "../../demos/js/ui.js";

const TURN = 2 * Math.PI;

// view.js knows three colors for series, and matrix-grid.css has a fourth one.
Object.defineProperty(colors, "s4", {
  get: () => (document.documentElement.dataset.theme === "dark" ? "#b97be0" : "#9b51c9"),
});

document.head.append(h("link", { rel: "stylesheet", href: new URL("decompositions.css", import.meta.url).href }));

/** Matrix (rows × cols) times a vector. */
export const apply = (m, x) =>
  Array.from({ length: m.length / x.length }, (_, i) => x.reduce((sum, v, j) => sum + m[i * x.length + j] * v, 0));

/** A line below a picture that says what it shows. */
export function note(root) {
  const el = h("p", { class: "plot-caption" });
  root.append(el);
  return (text) => (el.textContent = text);
}

/** The light comes from the upper left, whatever the picture shows. `z` is up. */
function shade(view, color, [x, y, z]) {
  return view.shade(color, normalize([x, z, -y]));
}

/** The corners of a surface. `at(x, y)` gives its point for each place of the unit circle. */
function rounds(at, rings, spokes) {
  return Array.from({ length: rings + 1 }, (_, i) =>
    Array.from({ length: spokes + 1 }, (_, k) => {
      const [r, angle] = [i / rings, (k / spokes) * TURN];
      return at(r * Math.cos(angle), r * Math.sin(angle));
    }));
}

const facing = (a, b, c) => {
  const [u, v] = [b.map((x, i) => x - a[i]), c.map((x, i) => x - a[i])];
  return [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
};

/** A solid surface, light where it is low and strong where it is high. */
export function bowl(space, at, color, { rings = 9, spokes = 40, alpha = 0.92 } = {}) {
  const points = rounds(at, rings, spokes);
  for (let i = 0; i < rings; i++)
    for (let k = 0; k < spokes; k++) {
      const corners = [points[i][k], points[i + 1][k], points[i + 1][k + 1], points[i][k + 1]];
      const level = Math.min(1, Math.abs(corners[1][2] + corners[2][2]) / 2);
      const fill = shade(space.view, mix(mix(color, colors.stage, 0.55), color, level), facing(corners[0], corners[1], corners[2]));
      space.polygon(corners, { fill: fade(fill, alpha), stroke: fade(fill, alpha), width: 0.6 });
    }
}

/** The same surface as a net of lines. */
export function net(space, surface, color, { rings = 5, spokes = 20, width = 1.2 } = {}) {
  const fine = 72;
  const at = (r, angle) => surface(r * Math.cos(angle), r * Math.sin(angle));
  for (let i = 1; i <= rings; i++)
    for (let k = 0; k < fine; k++)
      space.line(at(i / rings, (k / fine) * TURN), at(i / rings, ((k + 1) / fine) * TURN), color, i === rings ? 2 * width : width, { lift: 0.01 });
  for (let k = 0; k < spokes; k++)
    for (let i = 0; i < 2 * rings; i++) {
      const angle = (k / spokes) * TURN;
      space.line(at(i / rings / 2, angle), at((i + 1) / rings / 2, angle), color, width, { lift: 0.01 });
    }
}

/** What the 3 × 3 matrix `m` makes of a ball with the radius 1. */
export function ellipsoid(space, m, color, { alpha = 0.2, bands = 12, spokes = 24 } = {}) {
  const at = (i, k) => {
    const [down, around] = [(i / bands) * Math.PI, (k / spokes) * TURN];
    return apply(m, [Math.sin(down) * Math.cos(around), Math.sin(down) * Math.sin(around), Math.cos(down)]);
  };
  const points = Array.from({ length: bands + 1 }, (_, i) => Array.from({ length: spokes + 1 }, (_, k) => at(i, k)));
  for (let i = 0; i < bands; i++)
    for (let k = 0; k < spokes; k++) {
      const corners = [points[i][k], points[i + 1][k], points[i + 1][k + 1], points[i][k + 1]];
      let normal = facing(corners[0], corners[2], corners[1]);
      if (Math.hypot(...normal) < 1e-9) normal = facing(corners[0], corners[3], corners[2]);
      if (normal.reduce((sum, x, j) => sum + x * corners[1][j], 0) < 0) normal = normal.map((x) => -x);
      space.polygon(corners, { fill: fade(shade(space.view, color, normal), alpha) });
      const line = fade(color, 0.3);
      if (i % 3 === 0 && i) space.line(corners[0], corners[3], line, 1);
      if (k % 4 === 0) space.line(corners[0], corners[1], line, 1);
    }
}

/** A round mirror through the origin, at a right angle to the unit vector `normal`. */
export function mirror(space, normal, radius, color, show = 1) {
  const least = normal.map(Math.abs).indexOf(Math.min(...normal.map(Math.abs)));
  const helper = [0, 1, 2].map((i) => Number(i === least));
  const u = normalize(facing([0, 0, 0], normal, helper));
  const v = facing([0, 0, 0], normal, u);
  const spokes = 48;
  const at = (r, k) => {
    const angle = (k / spokes) * TURN;
    return u.map((x, i) => r * radius * (Math.cos(angle) * x + Math.sin(angle) * v[i]));
  };
  // Small pieces, so that arrows can be in front of one side and behind the other one.
  const rings = 5;
  for (let i = 0; i < rings; i++)
    for (let k = 0; k < spokes; k++) {
      const corners = [at(i / rings, k), at((i + 1) / rings, k), at((i + 1) / rings, k + 1), at(i / rings, k + 1)];
      space.polygon(i ? corners : corners.slice(0, 3), { fill: fade(color, 0.26 * show) });
    }
  for (let k = 0; k < spokes; k++) space.line(at(1, k), at(1, k + 1), fade(color, 0.9 * show), 2);
}

/** Many small dots behind everything else. */
export function cloud(space, points, color, { radius = 2.1, alpha = 0.42 } = {}) {
  const pixels = points.map((p) => space.pixel(p));
  space.view.push(-900, (c) => {
    c.fillStyle = fade(color, alpha);
    c.beginPath();
    for (const [x, y] of pixels) {
      c.moveTo(x + radius, y);
      c.arc(x, y, radius, 0, TURN);
    }
    c.fill();
  });
}

/** One line through many points, on top of what has a smaller `lift`. */
export function path(space, points, color, width = 2, { dash = [], lift = 0 } = {}) {
  const pixels = points.map((p) => space.pixel(p));
  space.view.push(lift, (c) => {
    c.beginPath();
    pixels.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.setLineDash(dash);
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = c.lineCap = "round";
    c.stroke();
    c.setLineDash([]);
  });
}

/** What a 2 × 2 matrix makes of the circle with the radius `r`. */
export const circle = (m, r = 1, count = 96) =>
  Array.from({ length: count + 1 }, (_, i) => apply(m, [r * Math.cos((i / count) * TURN), r * Math.sin((i / count) * TURN)]));
