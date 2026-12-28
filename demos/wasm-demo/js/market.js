// The made-up currencies of the arbitrage page and a picture of their prices.

import { colors } from "./view.js";
import { head } from "./flat.js";
import { label } from "./plot.js";

export const NAMES = ["Acorn", "Button", "Cork", "Drop"];
/** What one unit is worth when all prices agree. */
const WORTH = [1, 0.5, 0.25, 0.2];
/** Pairs of currencies, and how far the first price is from the one that fits, in percent. */
export const PAIRS = [[0, 1, 3], [0, 2, 2.5], [0, 3, 0], [1, 2, 3], [1, 3, 0], [2, 3, 2.5]];
/** Value of each currency in a pool. */
const DEPTH = 100_000;

/** Positions as parts of the width and height. The last currency is in the middle. */
const PLACES = [[0.5, 0.15], [0.13, 0.84], [0.87, 0.84], [0.5, 0.6]];

export const loopText = (path) => [...path, path[0]].map((i) => NAMES[i]).join(" → ");

export function newMarket({ ArbitrageMarket }, changes = PAIRS.map(([, , change]) => change)) {
  const market = new ArbitrageMarket(Float64Array.from(WORTH), DEPTH);
  PAIRS.forEach(([a, b], i) => market.setRate(a, b, (WORTH[a] / WORTH[b]) * (1 + changes[i] / 100)));
  return market;
}

/** Changes in percent for new prices that do not agree. */
export const randomChanges = () => PAIRS.map(() => Math.round(16 * Math.random() - 8) / 2);

/**
 * Draws the currencies with an arrow for each direction of a trade.
 *
 * @param arrows styles by `from * 4 + to`, as `{ color, width, text }`. The others are thin.
 * @param notes a line of text below each name, as `[text, color]`
 */
export function drawMarket(view, arrows, notes) {
  view.clear();
  const { context: c, width, height } = view;
  const at = PLACES.map(([x, y]) => [x * width, y * height]);
  const radius = Math.min(46, 0.085 * width + 12);
  const lines = [];
  for (let i = 0; i < NAMES.length; i++)
    for (let j = 0; j < NAMES.length; j++)
      if (i !== j) lines.push([i, j, arrows.get(i * NAMES.length + j)]);
  // Marked arrows come last, so that they are on top.
  lines.sort((a, b) => Boolean(a[2]) - Boolean(b[2]));
  const texts = [];
  for (const [i, j, style] of lines) {
    const [a, b] = [at[i], at[j]];
    const size = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const way = [(b[0] - a[0]) / size, (b[1] - a[1]) / size];
    // Each direction keeps to its right side.
    const side = [-way[1] * 5, way[0] * 5];
    const from = [a[0] + way[0] * radius + side[0], a[1] + way[1] * radius * 0.7 + side[1]];
    const to = [b[0] - way[0] * (radius + 3) + side[0], b[1] - way[1] * (radius * 0.7 + 3) + side[1]];
    const color = style?.color ?? colors.line;
    const thick = style?.width ?? 1.5;
    c.beginPath();
    c.moveTo(...from);
    c.lineTo(to[0] - way[0] * thick, to[1] - way[1] * thick);
    c.strokeStyle = color;
    c.lineWidth = thick;
    c.lineCap = "round";
    c.stroke();
    head(c, from, to, color, 6 + 1.5 * thick);
    if (!style?.text) continue;
    // The price stands next to its arrow, farther away if the arrow is steep.
    const away = 14 + 20 * Math.abs(way[1]);
    texts.push([(from[0] + to[0]) / 2 - way[1] * away, (from[1] + to[1]) / 2 + way[0] * away + 4, style.text, color]);
  }
  for (const [x, y, text, color] of texts) label(c, x, y, text, { color, align: "center" });
  at.forEach(([x, y], i) => {
    c.beginPath();
    c.roundRect(x - radius, y - radius * 0.62, 2 * radius, 1.24 * radius, 0.62 * radius);
    c.fillStyle = colors.stage;
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.5;
    c.fill();
    c.stroke();
    const [text, color] = notes[i] ?? [];
    label(c, x, y + (text ? -4 : 5), NAMES[i], { align: "center" });
    if (text) label(c, x, y + 13, text, { align: "center", color, size: 13 });
  });
}
