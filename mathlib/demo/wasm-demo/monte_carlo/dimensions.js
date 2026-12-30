// A grid against random points: their shadows, and the error in 1 to 10 dimensions.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, choice, h, legend, stage } from "../../demos/js/ui.js";
import { Space } from "../linear/space.js";
import { number, record } from "./run.js";

const POINTS = 64;
const BUDGETS = [100, 1000, 10000, 100000];
const MOST = 10;
/** Names for powers of ten on the axis of the errors. */
const POWERS = ["100%", "10%", "1%", "0.1%", "0.01%", "10⁻⁵", "10⁻⁶", "10⁻⁷", "10⁻⁸", "10⁻⁹", "10⁻¹⁰", "10⁻¹¹"];

export function mount(root, lib) {
  const dims = choice(root, "Dimensions", [[2, "2D"], [3, "3D"]], 2, () => points());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const clouds = ["Grid", "Random"].map((name) => {
    const [box, title] = [h("div"), h("h3")];
    box.append(title);
    pair.append(box);
    return { name, title, places: [], space: new Space(box, `${POINTS} points, and their shadows on the x axis`) };
  });
  const see = caption(root);
  root.append(h("h3", {}, "The error in 1 to 10 dimensions"));
  const budget = choice(root, "Number of points", BUDGETS.map((n) => [n, `${number(n)} points`]), 10000, () => count());
  const chart = new View(stage(root, "The error of a grid and of random points over the number of dimensions"), { flat: true });
  legend(root, [["s2", "Grid"], ["s1", "Random, standard error"]]);
  const say = caption(root);

  /** Dimensions, points on each side of the grid, and both errors. Kept for each number of points. */
  const known = new Map();

  function points() {
    const d = dims.value;
    const side = Math.round(POINTS ** (1 / d));
    const middle = (k) => -1 + (2 * k + 1) / side;
    clouds[0].places = Array.from({ length: POINTS }, (_, k) => Array.from({ length: d }, (__, i) => middle(Math.floor(k / side ** i) % side)));
    clouds[1].places = record(lib, "ball", d, 7, { most: POINTS, keep: POINTS }).points.map((point) => point.slice(0, d));
    const reach = d === 2 ? 0.95 : 1;
    for (const { space, places, title, name } of clouds) {
      title.textContent = `${name}: ${new Set(places.map(([x]) => x.toFixed(6))).size} different values of x`;
      space.flat = d === 2;
      space.aim([-1, 1].map((s) => Array(d).fill(s * reach)), { least: reach });
    }
    see(`Both have ${POINTS} points. Look at their shadows below. ${d === 2 ? "In 2D, always eight points of the grid" : "In 3D, always sixteen points of the grid"} share one shadow, so along x the grid looks at only ${side} places. Each random point has a place of its own. ${d === 2 ? "In 3D it gets worse." : `In 6 dimensions, ${POINTS} points would leave only 2 places.`}`);
    clouds.forEach(cloud);
  }

  function count() {
    const n = budget.value;
    if (!known.has(n)) known.set(n, Array.from({ length: MOST }, (_, i) => [i + 1, ...lib.gridAndChance(i + 1, n, 5)]));
    const rows = known.get(n);
    const [first] = rows.find(([, , grid, chance]) => grid > chance);
    say(`${number(n)} points in a row are a very fine grid. In ${MOST} dimensions, the grid has only ${rows[MOST - 1][1]} on each side. From ${first} dimensions on, chance is better here, and its error grows only slowly.`);
    compare();
  }

  function cloud({ space, places, name }) {
    const color = name === "Grid" ? colors.s2 : colors.s1;
    const { flat } = space;
    // The axis with the shadows is a bit in front of the box, or below it.
    const shadow = (x) => (flat ? [x, -1.17] : [x, -1.3, -1]);
    space.start();
    if (flat) space.polygon([[-1, -1], [1, -1], [1, 1], [-1, 1]], { fill: fade(color, 0.05), stroke: colors.muted, width: 1.5, lift: -20 });
    else space.cube([0, 0, 0], 1);
    space.line(shadow(-1), shadow(1), colors.ink, 1.5, { lift: 5 });
    for (const place of places) {
      space.line(place, shadow(place[0]), fade(color, 0.2), 1, { lift: -5 });
      const [x, y] = space.pixel(shadow(place[0]));
      space.view.push(1e4, (c) => {
        c.fillStyle = color;
        c.fillRect(x - 1, y - 6, 2, 12);
      });
      const depth = flat ? 1 : space.view.project([place[0], place[2], -place[1]])[2];
      space.dot(place, mix(color, colors.stage, Math.max(0, Math.min(0.55, 0.25 - 0.3 * depth))), { radius: 4.5 });
    }
    space.finish();
  }

  function compare() {
    const rows = known.get(budget.value);
    chart.clear();
    const low = Math.floor(Math.min(...rows.flatMap(([, , grid, chance]) => [grid, chance]).map(Math.log10)));
    const plot = new Plot(chart, { x: [0.6, MOST + 0.4], y: [low, 0.3], box: [58, 40, -14, -36] });
    const every = low < -6 ? 2 : 1;
    plot.axes({ x: "Dimensions", xs: rows.map(([d]) => d), ys: Array.from({ length: Math.floor(-low / every) + 1 }, (_, i) => -i * every), formatY: (v) => POWERS[-v] });
    const lines = [[colors.s2, 2], [colors.s1, 3]];
    for (const [color, k] of lines) plot.line(rows.map((row) => [row[0], Math.log10(row[k])]), color, 2.6);
    for (const [color, k] of lines) for (const row of rows) plot.dot([row[0], Math.log10(row[k])], 5, color);
    plot.label(6, 14, "Points on each side of the grid", { color: colors.muted, light: true });
    for (const [d, side] of rows) plot.label(plot.px(d), 32, side >= 10000 ? `${side / 1000}k` : String(side), { align: "center", color: colors.s2, size: 12 });
    chart.dirty = false;
  }

  points();
  count();
  return {
    redraw() {
      clouds.forEach(cloud);
      compare();
    },
    frame(dt) {
      for (const one of clouds) if (one.space.tick(dt)) cloud(one);
      if (chart.dirty) compare();
    },
  };
}
