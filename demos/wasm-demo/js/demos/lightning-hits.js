// Hundreds of bolts against one mast: where do they hit the ground?

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { drawBolt, drawNight } from "../lightning.js";

const [COLUMNS, ROWS] = [200, 80];
const CELL = 2;
/** Cells in one bar, and bolts until the end. */
const [BAR, MOST] = [5, 800];
/** Pixels between the floor and the lower edge, for the bars. */
const DEEP = 34;

export function mount(root, { BoltLab }) {
  const canvas = stage(root, "Bolts come down from everywhere along a cloud. Bars below the ground count where they hit. Around the mast, almost none do.", "");
  const say = caption(root);
  const bar = controls(root);
  const tall = bar.slider("Height of the mast", { min: 0, max: 80, step: 4, value: 48, format: (v) => (v ? `${v} m` : "none") }, () => restart());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { bolts: "Bolts", mast: "Hit the mast", safe: "Safe to each side of the mast", ratio: "Compared with its height" });
  const view = new View(canvas, { flat: true, target: [0, (ROWS * CELL) / 2 - DEEP / 2, 0], fit: [(COLUMNS * CELL) / 2, (ROWS * CELL + DEEP) / 2] });
  let mast = 0;
  let [seed, bolts, caught, bars, last] = [1, 0, 0, [], null];

  const meters = (x) => (x + 0.5 - COLUMNS / 2) * CELL;
  const cell = () => Math.round(mast / CELL + COLUMNS / 2 - 0.5);

  function restart() {
    [bolts, caught, last] = [0, 0, null];
    bars = new Array(COLUMNS / BAR).fill(0);
  }

  draggable(view, () => (tall.value ? [{ at: [mast, tall.value, 0], reach: 60, move: ([x, y]) => {
    mast = Math.max(-150, Math.min(150, x));
    tall.value = Math.max(4, Math.min(80, 4 * Math.round(y / 4)));
    restart();
  } }] : []));

  function strike() {
    const lab = new BoltLab(COLUMNS, ROWS, 1, 8, seed++);
    lab.setGround(0.3);
    if (tall.value) lab.addMetal(cell(), 0, tall.value / CELL);
    lab.start(Math.floor(Math.random() * COLUMNS), ROWS - 1, 0);
    const kind = lab.grow(3000);
    if (kind) bolts++;
    if (kind === 2) caught++;
    if (kind === 1) bars[Math.floor(lab.end()[0] / BAR)]++;
    last = { flat: lab.pieces(), way: [...lab.way()] };
    lab.free();
  }

  /** How far to each side fewer than a third of the usual number of bolts hit the ground. */
  function safe() {
    const usual = bolts / bars.length;
    const middle = Math.floor(cell() / BAR);
    let count = 0;
    for (const way of [-1, 1]) {
      for (let k = middle + (way > 0 ? 1 : 0); k >= 0 && k < bars.length && bars[k] < usual / 3; k += way) count++;
    }
    return (count * BAR * CELL) / 2;
  }

  function draw() {
    view.clear();
    drawNight(view);
    if (last) drawBolt(view, last.flat, (x, y) => [meters(x), (y + 0.5) * CELL, 0], { flash: 0.7, way: last.way, faint: 0.6 });
    const half = (COLUMNS * CELL) / 2;
    const most = Math.max(6, ...bars);
    view.polygon([[-half, 0, 0], [half, 0, 0], [half, -DEEP, 0], [-half, -DEEP, 0]], { fill: "#1b2430", lift: 1 });
    bars.forEach((n, k) => {
      const [a, b, low] = [meters(k * BAR - 0.3), meters((k + 1) * BAR - 0.7), -(n / most) * (DEEP - 4)];
      if (n) view.polygon([[a, 0, 0], [b, 0, 0], [b, low, 0], [a, low, 0]], { fill: "#8f9bff", lift: 2 });
    });
    const reach = safe();
    if (tall.value) {
      if (bolts > 200 && reach) {
        view.polygon([[mast - reach, 0, 0], [mast, tall.value, 0], [mast + reach, 0, 0]], { fill: fade("#7ef0c8", 0.16), stroke: fade("#7ef0c8", 0.7), lift: 3 });
      }
      view.line([mast, 0, 0], [mast, tall.value, 0], "#aab4c4", 4, { lift: 4 });
      view.dot([mast, tall.value, 0], 7, "#ff6b57", { lift: 5 });
    }
    view.line([-half, 0, 0], [half, 0, 0], colors.muted, 2, { lift: 4 });
    view.flush();
    const known = tall.value && bolts > 200;
    numbers.set({
      bolts: String(bolts), mast: `${bolts ? Math.round((100 * caught) / bolts) : 0} %`,
      safe: known ? `${reach} m` : "–", ratio: known ? `${(reach / tall.value).toFixed(1)}×` : "–",
    });
    say(!tall.value ? "Without a mast, the bolts come down everywhere, and no place is safe."
      : bolts < 200 ? "Each bolt starts somewhere along the cloud. The bars below the ground count the hits."
        : "Around the mast there is a gap. The mast catches the bolts that would have come down there, so whatever stands in the green tent is safe most of the time. Drag its tip.");
  }

  restart();
  return {
    redraw: draw,
    frame() {
      const start = performance.now();
      while (bolts < MOST && performance.now() - start < 9) strike();
      draw();
    },
  };
}
