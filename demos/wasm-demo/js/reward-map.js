// Maps of square cells with the four numbers of Q-learning in each, and how to draw them.

import { colors, fade, mix } from "./view.js";
import { box, head, letters, stroke } from "./flat.js";
import { h } from "./ui.js";

/** The world of the first demos: a goal, a pit, one wall, and nine cells to stand in. */
export const SMALL = { picture: "...G\n.#.x\nS...", columns: 4, rows: 3, start: 8 };

/** Up, right, down and left, with y down as on the screen. */
export const WAYS = [[0, -1], [1, 0], [0, 1], [-1, 0]];
export const WAY_NAMES = ["up", "right", "down", "left"];
export const WAY_SIGNS = ["↑", "→", "↓", "←"];

/** A number with a real minus sign. */
export const signed = (v, places = 2) => (Math.abs(v) < 0.5 * 10 ** -places ? (0).toFixed(places) : v.toFixed(places).replace("-", "−"));

/** A number with two digits after the point, or with three if it needs them. */
export const precise = (v) => signed(v, Math.abs(v - Number(v.toFixed(2))) < 5e-4 ? 2 : 3);

/** Cells of a picture as letters, row by row. */
export const lettersOf = (picture) => [...picture.replaceAll("\n", "")];

/** The cells as letters, where the start is free ground like all others. */
export const groundOf = (picture) => lettersOf(picture).map((letter) => (letter === "S" ? "." : letter));

/** Numbers for the cells where an agent can stand, from 1 on, and null for all others. */
export function namesOf(cells) {
  let count = 0;
  return cells.map((letter) => (letter === "." ? ++count : null));
}

/** The four numbers of a cell. */
export const rowOf = (values, cell) => Array.from(values.slice(4 * cell, 4 * cell + 4));

/** The cell in a direction, for a step that nothing stops. */
export const beside = (cell, way, columns) => cell + WAYS[way][0] + WAYS[way][1] * columns;

const PRIZES = { G: ["good", "+1"], g: ["s2", "+0.3"], x: ["bad", "−1"] };

/** Where the cells are, for a map of `columns` × `rows` cells in the middle of a view. */
export function layout(view, columns, rows, margin = 4) {
  const side = Math.floor(Math.min((view.width - 2 * margin) / columns, (view.height - 2 * margin) / rows));
  const [x, y] = [(view.width - side * columns) / 2, (view.height - side * rows) / 2];
  return {
    side, columns, rows, x, y,
    corner: (cell) => [x + side * (cell % columns), y + side * Math.floor(cell / columns)],
    middle: (cell) => [x + side * ((cell % columns) + 0.5), y + side * (Math.floor(cell / columns) + 0.5)],
    cellAt(px, py) {
      const [column, row] = [Math.floor((px - x) / side), Math.floor((py - y) / side)];
      return column >= 0 && column < columns && row >= 0 && row < rows ? row * columns + column : null;
    },
  };
}

/** The color of a value: green for a gain, red for a loss, and the background for nothing. */
export const worth = (value, most = 1) => {
  const part = Math.min(1, Math.abs(value) / most);
  return mix(colors.stage, value > 0 ? colors.good : colors.bad, 0.1 + 0.6 * part);
};

/** The three corners of the part of a cell that belongs to one direction. */
function wedge([x, y], side, way) {
  const at = [[0, 0], [1, 0], [1, 1], [0, 1]].map(([a, b]) => [x + a * side, y + b * side]);
  return [at[way], at[(way + 1) % 4], [x + side / 2, y + side / 2]];
}

function fillPath(c, points, color) {
  c.beginPath();
  points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.closePath();
  c.fillStyle = color;
  c.fill();
}

/** An arrow in the middle of a cell. */
export function arrow(c, [x, y], way, size, color, width = 2) {
  const [dx, dy] = WAYS[way];
  const [tail, tip] = [-1, 1].map((end) => [x + end * dx * size, y + end * dy * size]);
  const long = Math.min(1.25 * size, 2.5 * width + 4);
  stroke(c, [tail, [tip[0] - 0.7 * long * dx, tip[1] - 0.7 * long * dy]], color, width);
  head(c, tail, tip, color, long);
}

/**
 * The best directions of a cell, or none if all four numbers are equal. Numbers that look the same
 * count as equal: one step more costs at least 1% in all of these worlds.
 */
export function bestWays(row) {
  const most = Math.max(...row);
  const best = [0, 1, 2, 3].filter((way) => row[way] >= most - 0.004 * Math.abs(most));
  return best.length === 4 ? [] : best;
}

/**
 * Draws the cells. `cells` are letters, and `values` has four numbers for each cell. `most` is the
 * value with the strongest color, `names` has a number for each cell, `here` is a cell without an
 * arrow because the robot stands on it, and `under` can draw something below the arrows.
 */
export function drawCells(c, place, cells, values, { most = 1, start, names, here, numbers = true, arrows = true, fill = true, under } = {}) {
  const { side } = place;
  const wide = numbers && side > 52;
  cells.forEach((letter, cell) => {
    const corner = place.corner(cell);
    if (letter === "#") {
      c.fillStyle = mix(colors.stage, colors.ink, 0.55);
      c.fillRect(...corner, side, side);
    } else if (PRIZES[letter]) {
      c.fillStyle = mix(colors.stage, colors[PRIZES[letter][0]], 0.22);
      c.fillRect(...corner, side, side);
    } else if (fill) drawParts(c, corner, side, rowOf(values, cell), most);
  });
  c.strokeStyle = colors.line;
  c.lineWidth = 1;
  c.beginPath();
  for (let i = 0; i <= place.columns; i++) {
    c.moveTo(place.x + i * side, place.y);
    c.lineTo(place.x + i * side, place.y + place.rows * side);
  }
  for (let j = 0; j <= place.rows; j++) {
    c.moveTo(place.x, place.y + j * side);
    c.lineTo(place.x + place.columns * side, place.y + j * side);
  }
  c.stroke();
  under?.();
  cells.forEach((letter, cell) => {
    if (letter === "#") return;
    const corner = place.corner(cell);
    const middle = place.middle(cell);
    if (PRIZES[letter]) {
      const [color, text] = PRIZES[letter];
      box(c, corner[0] + 0.12 * side, corner[1] + 0.12 * side, 0.76 * side, 0.76 * side, { stroke: colors[color], line: Math.max(2, 0.04 * side) });
      letters(c, text, ...middle, { size: Math.min(20, 0.34 * side), color: colors.ink });
      return;
    }
    const row = rowOf(values, cell);
    const best = bestWays(row);
    if (arrows && cell !== here) drawBest(c, [middle[0], middle[1] - (wide ? 0.12 * side : 0)], best, side);
    if (wide && best.length) letters(c, signed(Math.max(...row)), middle[0], middle[1] + 0.27 * side, { size: Math.min(14, 0.2 * side) });
    if (cell === start) letters(c, "Start", corner[0] + 5, corner[1] + 10, { size: 11, align: "left", color: colors.muted });
    if (names?.[cell]) drawName(c, place, cell, names[cell]);
  });
}

/** The four parts of a cell in the colors of their numbers. A cell without numbers stays empty. */
function drawParts(c, corner, side, row, most) {
  if (!row.some(Boolean)) return;
  for (let way = 0; way < 4; way++) if (row[way]) fillPath(c, wedge(corner, side, way), worth(row[way], most));
  c.strokeStyle = fade(colors.ink, 0.1);
  c.lineWidth = 1;
  c.beginPath();
  c.moveTo(...corner);
  c.lineTo(corner[0] + side, corner[1] + side);
  c.moveTo(corner[0] + side, corner[1]);
  c.lineTo(corner[0], corner[1] + side);
  c.stroke();
}

/** One arrow through the middle, or one from the middle to each side that is equally good. */
function drawBest(c, [x, y], best, side) {
  const width = Math.max(1.6, 0.028 * side);
  for (const way of best) {
    const [dx, dy] = WAYS[way];
    if (best.length === 1) arrow(c, [x, y], way, 0.17 * side, colors.ink, width);
    else arrow(c, [x + 0.15 * side * dx, y + 0.15 * side * dy], way, 0.15 * side, colors.ink, Math.min(width, 0.045 * side));
  }
}

/** A way from cell to cell. It stops at the edge of a prize, so that its number stays free. */
export function drawWay(c, place, cells, way, color, width) {
  const points = way.map(place.middle);
  if (points.length < 2) return;
  if (PRIZES[cells[way.at(-1)]]) {
    const [[ax, ay], [bx, by]] = points.slice(-2);
    points[points.length - 1] = [ax + 0.55 * (bx - ax), ay + 0.55 * (by - ay)];
  }
  stroke(c, points, color, width);
}

/** A small robot: a round body with two eyes that look where it goes. */
export function drawAgent(c, [x, y], side, { way = 1, color = colors.s1 } = {}) {
  const r = Math.max(5, 0.26 * side);
  c.beginPath();
  c.arc(x, y, r, 0, 7);
  c.fillStyle = color;
  c.fill();
  c.strokeStyle = colors.stage;
  c.lineWidth = Math.max(1.5, 0.12 * r);
  c.stroke();
  const [dx, dy] = WAYS[way];
  for (const sign of [-1, 1]) {
    const [ex, ey] = [x + 0.35 * r * dx + sign * 0.36 * r * dy, y + 0.35 * r * dy - 0.12 * r + sign * 0.36 * r * dx];
    c.beginPath();
    c.arc(ex, ey, 0.2 * r, 0, 7);
    c.fillStyle = "#ffffff";
    c.fill();
    c.beginPath();
    c.arc(ex + 0.07 * r * dx, ey + 0.07 * r * dy, 0.1 * r, 0, 7);
    c.fillStyle = "#1a1a1a";
    c.fill();
  }
}

/** The number of a cell, in its corner. */
export function drawName(c, place, cell, name) {
  const [x, y] = place.corner(cell);
  const size = Math.max(10, Math.min(14, 0.13 * place.side));
  letters(c, String(name), x + 0.45 * size, y + 0.8 * size, { size, align: "left", color: fade(colors.ink, 0.65) });
}

/**
 * All four numbers of a cell at its sides, without those that are null. `marks` has a color for the
 * directions with a frame, and `write` turns a number into text.
 */
export function drawFour(c, place, cell, row, marks = {}, write = (value) => signed(value)) {
  const [x, y] = place.middle(cell);
  const size = Math.max(9.5, Math.min(14, 0.125 * place.side));
  // Four numbers in a small cell have no room for the zero before the point.
  const tight = place.side < 100 && !row.includes(null);
  row.forEach((value, way) => {
    if (value === null) return;
    const text = tight ? write(value).replace(/^(−?)0\./, "$1.") : write(value);
    const [wide, high] = [(0.56 * text.length + 0.5) * size, 1.45 * size];
    const [tx, ty] = [x + WAYS[way][0] * (0.5 * place.side - 0.5 * wide - 3), y + WAYS[way][1] * (0.5 * place.side - 0.5 * high - 3)];
    box(c, tx - wide / 2, ty - high / 2, wide, high, { fill: fade(colors.stage, 0.86), stroke: marks[way], line: 2.5 });
    letters(c, text, tx, ty, { size, color: value || marks[way] ? colors.ink : colors.muted });
  });
}

/** A sign with a reward, for example above the robot. */
export function drawReward(c, [x, y], reward, size = 15) {
  const text = reward > 0 ? `+${reward}` : signed(reward, 0);
  const wide = (0.62 * text.length + 1.1) * size;
  box(c, x - wide / 2, y - 0.85 * size, wide, 1.7 * size, { fill: colors.stage, stroke: colors.s3, line: 2.5, radius: size });
  letters(c, text, x, y, { size });
}

/** A robot that glides from cell to cell, and bumps into what stops it. */
export class Glide {
  constructor(cell, seconds = 0.25) {
    this.seconds = matchMedia("(prefers-reduced-motion: reduce)").matches ? 1e-6 : seconds;
    this.way = 1;
    this.jump(cell);
  }
  jump(cell) {
    this.from = this.to = cell;
    this.t = 1;
  }
  go(cell, way) {
    [this.from, this.to, this.way, this.t] = [this.to, cell, way, 0];
  }
  /** Returns whether it still moves. */
  tick(dt) {
    if (this.t >= 1) return false;
    this.t = Math.min(1, this.t + dt / this.seconds);
    return true;
  }
  middle(place) {
    const [a, b] = [place.middle(this.from), place.middle(this.to)];
    const part = this.t * this.t * (3 - 2 * this.t);
    const bump = this.from === this.to ? 0.13 * place.side * Math.sin(Math.PI * this.t) : 0;
    return [0, 1].map((k) => a[k] + part * (b[k] - a[k]) + bump * WAYS[this.way][k]);
  }
}

/**
 * The table of Q-learning: a row for each cell, and a column for each direction. `set` writes the
 * numbers and marks the row `here`. With `onPick`, the names of the rows are buttons.
 */
export function valueTable(root, names, { onPick } = {}) {
  const rows = new Map();
  const body = h("tbody");
  names.forEach((name, cell) => {
    if (!name) return;
    const cells = WAYS.map(() => h("td"));
    const label = `Cell ${name}`;
    const row = h("tr", {}, h("th", { scope: "row" }, onPick ? h("button", { type: "button", onclick: () => onPick(cell) }, label) : label), ...cells);
    rows.set(cell, { row, cells });
    body.append(row);
  });
  const heads = WAY_NAMES.map((name, way) => h("th", { scope: "col" }, h("span", { "aria-hidden": "true" }, `${WAY_SIGNS[way]} `), name));
  root.append(h("table", { class: "q-table" }, h("thead", {}, h("tr", {}, h("th", { scope: "col" }, "State"), ...heads)), body));
  return {
    set(values, here) {
      for (const [cell, { row, cells }] of rows) {
        const four = rowOf(values, cell);
        const best = bestWays(four);
        if (cell === here) row.setAttribute("aria-current", "true");
        else row.removeAttribute("aria-current");
        cells.forEach((td, way) => {
          td.textContent = signed(four[way]);
          td.style.background = four[way] ? worth(four[way]) : "";
          td.classList.toggle("best", best.includes(way));
          td.classList.toggle("zero", !four[way]);
        });
      }
    },
  };
}
