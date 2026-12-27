// Maps of square cells with the four numbers of Q-learning in each, and how to draw them.

import { colors, fade, mix } from "./view.js";
import { box, letters, stroke } from "./flat.js";

/** Up, right, down and left, with y down as on the screen. */
export const WAYS = [[0, -1], [1, 0], [0, 1], [-1, 0]];
export const WAY_NAMES = ["up", "right", "down", "left"];

/** A number with a real minus sign. */
export const signed = (v, places = 2) => (Math.abs(v) < 0.5 * 10 ** -places ? (0).toFixed(places) : v.toFixed(places).replace("-", "−"));

/** Cells of a picture as letters, row by row. */
export const lettersOf = (picture) => [...picture.replaceAll("\n", "")];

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
  return mix(colors.stage, value > 0 ? colors.good : colors.bad, 0.85 * part ** 0.6);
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
  stroke(c, [[x - dx * size, y - dy * size], [x + dx * size, y + dy * size]], color, width, { arrow: true });
}

/** The best directions of a cell, or none if all four numbers are equal. */
export function bestWays(row) {
  const most = Math.max(...row);
  const best = [0, 1, 2, 3].filter((way) => row[way] === most);
  return best.length === 4 ? [] : best;
}

/**
 * Draws the cells. `cells` are letters, and `values` has four numbers for each cell. `most` is the
 * value with the strongest color.
 */
export function drawCells(c, place, cells, values, { most = 1, start, numbers = true, arrows = true } = {}) {
  const { side } = place;
  cells.forEach((letter, cell) => {
    const corner = place.corner(cell);
    const middle = place.middle(cell);
    if (letter === "#") {
      c.fillStyle = mix(colors.stage, colors.ink, 0.55);
      c.fillRect(...corner, side, side);
      return;
    }
    if (PRIZES[letter]) {
      const [color, text] = PRIZES[letter];
      c.fillStyle = mix(colors.stage, colors[color], 0.22);
      c.fillRect(...corner, side, side);
      box(c, corner[0] + 0.12 * side, corner[1] + 0.12 * side, 0.76 * side, 0.76 * side, { stroke: colors[color], line: Math.max(2, 0.05 * side) });
      letters(c, text, ...middle, { size: Math.min(20, 0.34 * side), color: colors.ink });
      return;
    }
    const row = values.slice(4 * cell, 4 * cell + 4);
    for (let way = 0; way < 4; way++) if (row[way]) fillPath(c, wedge(corner, side, way), worth(row[way], most));
    c.strokeStyle = fade(colors.ink, 0.08);
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(...corner);
    c.lineTo(corner[0] + side, corner[1] + side);
    c.moveTo(corner[0] + side, corner[1]);
    c.lineTo(corner[0], corner[1] + side);
    c.stroke();
    const best = bestWays(row);
    const wide = numbers && side > 52;
    if (arrows) for (const way of best) arrow(c, [middle[0], middle[1] - (wide ? 0.12 * side : 0)], way, 0.17 * side, colors.ink, Math.max(1.5, 0.035 * side));
    if (wide && best.length) letters(c, signed(Math.max(...row)), middle[0], middle[1] + 0.27 * side, { size: Math.min(14, 0.2 * side) });
    if (cell === start) letters(c, "Start", corner[0] + 5, corner[1] + 10, { size: 11, align: "left", color: colors.muted });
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
