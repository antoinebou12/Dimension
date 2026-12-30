// A linear program with walls for the page: its table for mathlib, the steps, and the corners of its region.
//
// A program has `names` for its unknowns, `money` for each of them, and `walls` as
// `{ name, free, a, b, least }`: a · x ≤ b, or a · x ≥ b with `least`. No unknown can be below 0.

import { groups } from "../../demos/js/fields.js";
import { digits, h } from "../../demos/js/ui.js";

export const [PIVOT, BEST, NONE, ENDLESS] = [0, 1, 2, 3];
const TINY = 1e-9;
const dot = (a, b) => a.reduce((sum, v, i) => sum + v * b[i], 0);

/** Every table of the simplex method in mathlib, with the place on the picture that belongs to it. */
export function solve(lib, { names, money, walls }) {
  const [n, m] = [names.length + walls.length, walls.length];
  const cost = [...money.map((v) => -v), ...walls.map(() => 0)];
  const rows = walls.flatMap(({ a, least }, i) => [...a, ...walls.map((_, j) => (i === j ? (least ? -1 : 1) : 0))]);
  const flat = lib.simplexSteps(Float64Array.from(cost), Float64Array.from(rows), Float64Array.from(walls, ({ b }) => b));
  const width = n + m + 1;
  return groups(flat, 4 + m + (m + 1) * width).map(([searching, kind, row, column, ...rest]) => {
    const basis = rest.slice(0, m);
    const table = Array.from({ length: m + 1 }, (_, i) => rest.slice(m + i * width, m + (i + 1) * width));
    const value = (variable) => (basis.includes(variable) ? table[basis.indexOf(variable)][width - 1] : 0);
    const place = names.map((_, i) => value(i));
    // How everything moves when the variable of the column grows by 1.
    const way = names.map((_, i) => (i === column ? 1 : basis.includes(i) ? -table[basis.indexOf(i)][column] : 0));
    return { searching: searching === 1, kind, row, column, basis, table, place, way, n, corner: table[m][width - 1] };
  });
}

/** The name of a variable: an unknown, what is free at a wall, or what is missing there. */
export function nameOf({ names, walls }, variable) {
  if (variable < names.length) return names[variable];
  const wall = walls[variable - names.length];
  return wall ? wall.free : `missing ${walls[variable - names.length - walls.length].name}`;
}

/** All half spaces a · x ≤ b, with the ones that keep the unknowns above 0. */
export const halves = ({ names, walls }) => [
  ...walls.map(({ a, b, least }) => (least ? { a: a.map((v) => -v), b: -b } : { a, b })),
  ...names.map((_, i) => ({ a: names.map((__, j) => (i === j ? -1 : 0)), b: 0 })),
];

export const allowed = (program, place) => halves(program).every(({ a, b }) => dot(a, place) <= b + TINY * (1 + Math.abs(b)));

/** Walls, by number in `halves`, that a place touches. */
export const touched = (program, place) =>
  halves(program).flatMap(({ a, b }, i) => (Math.abs(dot(a, place) - b) < 1e-7 * (1 + Math.abs(b)) ? [i] : []));

const same = (p, q) => p.every((v, i) => Math.abs(v - q[i]) < 1e-7 * (1 + Math.abs(v)));

/** Every corner of the region: places where enough walls meet. Only for the picture. */
export function corners(program) {
  const all = halves(program);
  const size = program.names.length;
  const out = [];
  const pick = (from, chosen) => {
    if (chosen.length < size) {
      for (let i = from; i < all.length; i++) pick(i + 1, [...chosen, all[i]]);
      return;
    }
    const place = meet(chosen);
    if (place && allowed(program, place) && !out.some((p) => same(p, place))) out.push(place);
  };
  pick(0, []);
  return out;
}

const det = (rows) =>
  rows.length === 2 ? rows[0][0] * rows[1][1] - rows[0][1] * rows[1][0]
    : rows[0][0] * det([rows[1].slice(1), rows[2].slice(1)]) - rows[0][1] * det([[rows[1][0], rows[1][2]], [rows[2][0], rows[2][2]]]) + rows[0][2] * det([rows[1].slice(0, 2), rows[2].slice(0, 2)]);

function meet(planes) {
  const whole = det(planes.map(({ a }) => a));
  if (Math.abs(whole) < 1e-12) return null;
  return planes[0].a.map((_, k) => det(planes.map(({ a, b }) => a.map((v, i) => (i === k ? b : v)))) / whole + 0);
}

/** Letters for the corners, in the order of `places`. */
export const letter = (places, place) => {
  const at = places.findIndex((p) => same(p, place));
  return at < 0 ? "" : String.fromCharCode(65 + at);
};

/** The table of a step, with the column that grows and the row that stops it. */
export class Tableau {
  constructor(root) {
    this.table = h("table", { class: "tableau" });
    root.append(h("div", { class: "tableau-box" }, this.table));
  }

  show(program, { basis, table, kind, row, column, searching, n, corner }) {
    const last = table[0].length - 1;
    const columns = [...Array.from({ length: n }, (_, i) => i), last];
    const text = (v) => (Math.abs(v) < 1e-9 ? "0" : digits(v, 3).replace("-", "−"));
    const goes = kind === PIVOT || kind === ENDLESS;
    const mark = (i, j) => [
      j === last ? "right" : "",
      goes && j === column ? "enter" : "",
      kind === PIVOT && i === row ? "leave" : "",
    ].filter(Boolean).join(" ");
    const cell = (i, j) => {
      const v = i === basis.length && j === last && searching ? -corner : table[i][j];
      return h("td", { class: `${mark(i, j)}${Math.abs(v) < 1e-9 ? " zero" : ""}` }, text(v));
    };
    this.table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}), ...columns.map((j) => h("th", { scope: "col", class: mark(-1, j) }, j === last ? "amount" : nameOf(program, j))))),
      h("tbody", {},
        ...basis.map((variable, i) => h("tr", {}, h("th", { scope: "row", class: kind === PIVOT && i === row ? "leave" : "" }, nameOf(program, variable)), ...columns.map((j) => cell(i, j)))),
        h("tr", { class: "goal" }, h("th", { scope: "row" }, searching ? "still missing" : "money"), ...columns.map((j) => cell(basis.length, j)))),
    );
  }
}
