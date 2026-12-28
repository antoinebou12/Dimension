// Maps of square cells for the pages about finding a way, and how to draw them.

import { colors, fade, mix } from "./view.js";

export const [WIDTH, HEIGHT] = [30, 17];
const paint = (letter) => Array.from({ length: HEIGHT }, (_, y) => Array.from({ length: WIDTH }, (_, x) => letter(x, y)).join("")).join("\n");
export const cellAt = (x, y) => y * WIDTH + x;

/** Name, picture, start and goal. A digit is the cost of a step, and # is a wall. */
export const MAPS = {
  trap: ["A trap", paint((x, y) => ((x === 19 && y > 3 && y < 13) || ((y === 4 || y === 12) && x > 10 && x < 20) ? "#" : ".")), cellAt(3, 8), cellAt(26, 8)],
  mud: ["Mud", paint((x, y) => (Math.hypot((x - 14.5) / 5.5, (y - 8) / 6.4) < 1 ? "5" : ".")), cellAt(3, 8), cellAt(26, 8)],
  rocks: ["Rocks", paint((x, y) => (Math.abs(Math.sin(127.1 * x + 311.7 * y) * 43758.5453) % 1 < 0.28 && !(y === 8 && (x < 5 || x > 24)) ? "#" : ".")), cellAt(3, 8), cellAt(26, 8)],
  walls: ["Walls", paint((x, y) => ((x === 8 && y > 3) || (x === 15 && y < 13) || (x === 22 && y > 3) ? "#" : ".")), cellAt(3, 8), cellAt(26, 8)],
  open: ["Open field", paint(() => "."), cellAt(3, 5), cellAt(26, 11)],
};

export const middle = (cell) => [(cell % WIDTH) + 0.5, Math.floor(cell / WIDTH) + 0.5];

/**
 * Draws a map into a rectangle of a canvas. `visits` are cells in the order in which the search
 * looked at them, and only the first `shown` get their color.
 */
export function drawMap(c, { x, y, side }, { costs, visits, shown = visits.length, path, start, goal }) {
  const at = (cell) => middle(cell).map((k, i) => [x, y][i] + k * side);
  c.fillStyle = mix(colors.stage, colors.shape, 0.18);
  c.fillRect(x, y, side * WIDTH, side * HEIGHT);
  const box = (cell, color, gap) => {
    const [cx, cy] = at(cell);
    c.fillStyle = color;
    c.fillRect(cx - side / 2 + gap, cy - side / 2 + gap, side - 2 * gap, side - 2 * gap);
  };
  const gap = side > 12 ? 0.5 : 0;
  costs.forEach((cost, cell) => {
    if (cost > 1 && Number.isFinite(cost)) box(cell, mix(colors.stage, "#8a6a3b", 0.55), gap);
  });
  for (let i = 0; i < shown; i++) {
    const cell = visits[i];
    const ground = costs[cell] > 1 ? "#8a6a3b" : colors.stage;
    box(cell, mix(ground, colors.s1, costs[cell] > 1 ? 0.4 : 0.22 + (0.5 * i) / visits.length), gap);
  }
  costs.forEach((cost, cell) => {
    if (!Number.isFinite(cost)) box(cell, colors.ink, 0);
  });
  if (path?.length) {
    c.beginPath();
    path.forEach((cell, i) => (i ? c.lineTo(...at(cell)) : c.moveTo(...at(cell))));
    c.lineJoin = c.lineCap = "round";
    c.strokeStyle = colors.stage;
    c.lineWidth = Math.max(4, 0.42 * side);
    c.stroke();
    c.strokeStyle = colors.s2;
    c.lineWidth = Math.max(2.5, 0.24 * side);
    c.stroke();
  }
  for (const [cell, color] of [[start, colors.good], [goal, colors.bad]]) {
    c.beginPath();
    c.arc(...at(cell), Math.max(4, 0.42 * side), 0, 7);
    c.fillStyle = color;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();
  }
  c.strokeStyle = fade(colors.ink, 0.3);
  c.lineWidth = 1;
  c.strokeRect(x, y, side * WIDTH, side * HEIGHT);
}

/**
 * Draws one map for each of `searches` side by side with a line of text below, and returns the
 * largest number of rows that fit.
 */
export function drawMaps(view, searches) {
  const columns = view.width > 560 ? Math.min(2, searches.length) : 1;
  const rows = Math.ceil(searches.length / columns);
  const side = Math.min((view.width / columns - 16) / WIDTH, (view.height / rows - 34) / HEIGHT);
  const c = view.context;
  view.clear();
  searches.forEach((search, i) => {
    const x = ((i % columns) + 0.5) * (view.width / columns) - (side * WIDTH) / 2;
    const y = Math.floor(i / columns) * (view.height / rows) + 8;
    drawMap(c, { x, y, side }, search);
    c.font = "600 13px system-ui, sans-serif";
    c.textAlign = "left";
    c.fillStyle = search.worse ? colors.bad : colors.ink;
    c.fillText(search.text, x, y + side * HEIGHT + 18);
  });
}
