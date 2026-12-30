// A ribbon and three blocks in the wind from the side, with an arrow for each push.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { rotate } from "../math.js";
import { Streaks, windName } from "../breeze.js";
import { iconButton } from "../icons.js";
import { sides } from "../sides.js";

const NAMES = ["Foam", "Empty box", "Wood"];
const FRICTION = 0.5;
const FASTEST = 40;
/** Meters of an arrow for one newton: on a block, and on a piece of the ribbon. */
const [BLOCK, PIECE] = [0.13, 1.6];

export function mount(root, { WindLab }) {
  const [left, right] = sides(root);
  const canvas = stage(left, "A ribbon on a pole and three blocks on the ground in the wind, from the side");
  legend(left, [["s2", "Push of the air"], ["s1", "Way of the air"], ["ink", "What friction can hold"]]);
  const say = caption(left);
  const bar = controls(right);
  const speed = bar.slider("Wind", { min: 0, max: FASTEST, step: 0.5, value: 6, format: (v) => `${v} m/s, ${windName(v)}` }, () => change());
  const gusts = bar.slider("Gusts", { min: 0, max: 0.6, step: 0.05, value: 0.1, format: (v) => `${Math.round(100 * v)} %` }, () => change());
  iconButton(bar, "again", "Put the blocks back", () => lab.putBack());
  const numbers = readouts(right, { angle: "The ribbon hangs at", foam: "Push on the foam", box: "Push on the empty box", wood: "Push on the wood" });
  const chart = stage(right, "The push of the wind on each block, divided by its weight, against the speed of the wind", "low");

  const view = new View(canvas, { flat: true, target: [0.1, 1.17, 0], fit: [2.4, 1.32] });
  const plot = new View(chart, { flat: true });
  const lab = new WindLab(true);
  const limits = groups(lab.blockLimits(), 7);
  const paints = () => [colors.s3, mix(colors.s2, colors.shape, 0.45), mix("#8a5a33", colors.shape, 0.2)];
  const streaks = new Streaks(70, [-2.4, 0.08, 0], [2.6, 2.5, 0], 0.06);
  let axes = null;

  function change() {
    lab.set(speed.value, 0, gusts.value, 0.12);
  }

  /** The middle line of the ribbon, from the pole to its end. It has three particles in each row. */
  const ribbon = () => groups(Float64Array.from(lab.cloth()), 9).map((row) => [row[3], row[4], 0]);

  function drawRibbon() {
    const points = ribbon();
    view.path(points, mix(colors.s1, colors.ink, 0.15), 6);
    // Four triangles lie between two rows. Their pushes go into one arrow.
    groups(lab.pushes(), 24).forEach((four, i) => {
      if (i % 2) return;
      let [fx, fy] = [0, 0];
      for (let t = 0; t < 24; t += 6) {
        fx += four[t + 3];
        fy += four[t + 4];
      }
      const size = Math.hypot(fx, fy);
      const long = Math.min(0.5, PIECE * size);
      const middle = [0, 1].map((k) => (points[i][k] + points[i + 1][k]) / 2);
      if (long > 0.02) view.arrow([...middle, 0], [(long * fx) / size, (long * fy) / size, 0], colors.s2, 1.8, 3);
    });
  }

  function drawBlock([x, y, , w, a, b, c, hx, hy, , fx, fy], i) {
    const corner = (u, v) => {
      const [dx, dy] = rotate([w, a, b, c], [u * hx, v * hy, 0]);
      return [x + dx, y + dy, 0];
    };
    const color = paints()[i];
    view.polygon([corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)], { fill: color, stroke: mix(color, colors.ink, 0.4), width: 1.5 });
    const size = Math.hypot(fx, fy);
    const long = Math.min(1.1, BLOCK * size);
    if (long > 0.02) view.arrow([x, y, 0], [(long * fx) / size, (long * fy) / size, 0], colors.s2, 3.5, 4);
  }

  /** Writes the names above the blocks. A name that would touch another one goes up by a line. */
  function drawNames(blocks) {
    const placed = [];
    blocks.map(([x, y, , , , , , hx, hy], i) => ({ at: [x, y + Math.hypot(hx, hy), 0], name: NAMES[i] }))
      .sort((a, b) => a.at[0] - b.at[0])
      .forEach(({ at, name }) => {
        const [x, top] = view.project(at);
        const half = 4 * name.length + 4;
        let y = top - 10;
        while (placed.some((other) => Math.abs(other.x - x) < other.half + half && Math.abs(other.y - y) < 16)) y -= 4;
        placed.push({ x, y, half });
        view.text(at, name, { dx: 0, dy: y - top, align: "center" });
      });
  }

  function draw(blocks) {
    view.clear();
    view.polygon([[-3, 0, 0], [3, 0, 0], [3, -0.3, 0], [-3, -0.3, 0]], { fill: mix(colors.stage, colors.muted, 0.18), lift: -25 });
    view.line([-3, 0, 0], [3, 0, 0], colors.muted, 2, { lift: -20 });
    streaks.draw(view, { lift: -30, strength: 0.7 });
    view.line([-1.9, 0, 0], [-1.9, 2.33, 0], mix(colors.shape, colors.muted, 0.55), 7, { lift: -5 });
    drawRibbon();
    // The small foam last, so that no other block hides it.
    blocks.map((block, i) => [block, i]).reverse().forEach(([block, i]) => drawBlock(block, i));
    drawNames(blocks);
    view.flush();
  }

  /** The push grows with the square of the speed. Each block moves above its own limit. */
  function drawChart() {
    plot.clear();
    axes = new Plot(plot, { x: [0, FASTEST], y: [0, 1], box: [50, 26, -16, -38] });
    axes.axes({ x: "Speed of the wind in m/s", y: "Push divided by the weight of the block", xs: [0, 10, 20, 30, 40], ys: [0, 0.25, 0.5, 0.75, 1], formatY: (v) => `${100 * v} %` });
    const color = paints().map((paint) => mix(paint, colors.ink, 0.12));
    axes.clip(() => {
      axes.line([[0, FRICTION], [FASTEST, FRICTION]], colors.ink, 1.5, [5, 4]);
      axes.line([[speed.value, 0], [speed.value, 1]], fade(colors.s1, 0.8), 2);
      limits.forEach(([mass, front], i) => {
        const curve = Array.from({ length: 81 }, (_, k) => [k / 2, lab.blockPush(front, k / 2) / (9.81 * mass)]);
        axes.line(curve, color[i], 3);
      });
    });
    const places = [[22, -52, "left"], [10, 34, "left"], [-10, -12, "right"]];
    limits.forEach(([, , long, high, , slides, tips], i) => {
      const falls = tips < slides;
      const limit = Math.min(slides, tips);
      axes.dot([limit, falls ? long / high : FRICTION], 5, color[i]);
      const [dx, dy, align] = places[i];
      axes.label(axes.px(limit) + dx, axes.py(FRICTION) + dy, `${NAMES[i]} ${falls ? "tips over" : "slides"} at ${digits(limit, 2)} m/s`, { align });
    });
  }

  // Dragging in the plot sets the speed.
  draggable(plot, () => (axes ? [{
    at: [0, 0, 0],
    reach: Infinity,
    move: (_, event) => {
      const box = chart.getBoundingClientRect();
      const [x] = axes.at(event.clientX - box.left, event.clientY - box.top);
      speed.value = Math.round(2 * Math.min(FASTEST, Math.max(0, x))) / 2;
      change();
    },
  }] : []));

  function show() {
    const blocks = groups(lab.blocks(), 13);
    const points = ribbon();
    const end = points.at(-1);
    const angle = (Math.atan2(end[0] - points[0][0], points[0][1] - end[1]) * 180) / Math.PI;
    const push = (i) => `${digits(Math.hypot(...blocks[i].slice(10)), 2)} N of ${digits(9.81 * limits[i][0], 2)} N`;
    numbers.set({ angle: `${angle.toFixed(0)}°`, foam: push(0), box: push(1), wood: push(2) });
    const v = speed.value;
    const [foam, box, wood] = limits.map(([, , , , , slides, tips]) => Math.min(slides, tips));
    say(v < 0.5 ? "Without wind, the ribbon hangs straight down."
      : v < box ? "The arrows on the ribbon stand straight on it. Friction still holds all three blocks."
        : v < foam ? "The empty box is tall and light, so it tips over before it can slide. The foam still stands."
          : v < wood ? "The foam slides, and the empty box tumbles away. Behind the border, both start again."
            : "This wind also moves the wood, which has almost fifty times the mass of the foam.");
    draw(blocks);
    drawChart();
  }

  change();
  for (let i = 0; i < 90; i++) lab.step(1 / 60);
  lab.putBack();
  return {
    redraw: show,
    frame(dt) {
      const time = Math.min(dt, 1 / 30);
      lab.step(time);
      streaks.move(time, (places) => lab.air(places));
      show();
    },
  };
}
