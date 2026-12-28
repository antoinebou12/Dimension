// A cut through a block that rubs on a plate: both get lower, and a part of each sticks to the other.

import { lineChart } from "../chart.js";
import { letters, sheet, stroke } from "../flat.js";
import { caption, choice, controls, digits, legend, readouts } from "../ui.js";
import { colors, fade, mix } from "../view.js";

const CELL = 0.1;
const BLOCK = 61;
const PLATE = 201;
const HURRY = 200;
/** Pressure times way after which 63 % of a film is gone, in N/mm. */
const HOLD = 4e4;
/** Heights are drawn this much larger than widths. */
const STRETCH = 4;
/** Way of the block in the picture in cells per second. */
const SPEED = 110;
/** The block is used up when it has sunk this far, in millimeters. */
const LAST = -1.1;

export function mount(root, { Wear }) {
  let wear = null;
  let running = true;
  let place = 0;
  let way = 1;
  let history = [];
  let dirty = true;

  const shape = choice(root, "Shape", [["round", "Round pin"], ["flat", "Flat block"], ["ridges", "Three ridges"]], "round", start);
  const view = sheet(root, "A cut through a block on a plate. The films and the pressure are drawn in the contact.");
  legend(root, [["s2", "Block, and its film on the plate"], ["s1", "Plate, and its film on the block"], ["s3", "Pressure"]]);
  const say = caption(root);

  const row = controls(root);
  const load = row.slider("Load", { min: 2, max: 30, step: 1, value: 10, format: (v) => `${v} N` }, change);
  const block = row.slider("Hardness of the block", { min: 100, max: 900, step: 50, value: 300, format: (v) => `${v} N/mm²` }, change);
  const plate = row.slider("Hardness of the plate", { min: 100, max: 900, step: 50, value: 400, format: (v) => `${v} N/mm²` }, change);
  const sticks = row.slider("Share that sticks", { min: 0, max: 90, step: 10, value: 60, format: (v) => `${v} %` }, change);
  row.button("New surfaces", start);
  const pause = row.button("Pause", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Resume";
  });

  const out = readouts(root, {
    way: "Way",
    block: "Lost by the block",
    plate: "Lost by the plate",
    stuck: "Sticks somewhere",
    dust: "Became dust",
  });
  const chart = lineChart(root, { title: "Where the material goes", x: "Way in meters", y: "Volume in mm³", height: 220 });

  function start() {
    wear?.free();
    wear = new Wear(shape.value, [BLOCK, 1], [PLATE, 1], CELL, HURRY, HOLD);
    [place] = wear.place();
    way = 1;
    change();
  }

  // The law on the page is for a constant load, so a change begins with new surfaces.
  function change() {
    if (wear.way > 0) return start();
    wear.set(load.value, block.value, plate.value, sticks.value / 100);
    history = [[0, 0, 0, 0]];
    dirty = true;
  }

  function step(seconds) {
    if (wear.height < LAST) return;
    const [last] = wear.farthest();
    let left = SPEED * seconds;
    while (left > 0) {
      const target = way > 0 ? last : 0;
      const go = Math.min(left, Math.abs(target - place));
      place += way * go;
      left -= go;
      wear.slideTo(Math.round(place), 0);
      if (place === target) way = -way;
    }
    const [a, b, onBlock, onPlate] = wear.volumes();
    if (wear.way - history.at(-1)[0] > 1) history.push([wear.way, a, b, onBlock + onPlate]);
    // Every second point is enough when there are many.
    if (history.length > 240) history = history.filter((_, i) => i % 2 === 0);
    dirty = true;
  }

  function draw() {
    const c = view.context;
    view.clear();
    const scale = view.width / (PLATE * CELL + 1);
    const tall = STRETCH * scale;
    const zero = 0.62 * view.height;
    const x = (cell) => view.width / 2 + (cell - (PLATE - 1) / 2) * CELL * scale;
    const y = (height) => zero - tall * height;

    const area = (first, tops, bottoms, color) => {
      c.beginPath();
      tops.forEach((v, i) => c[i ? "lineTo" : "moveTo"](x(first + i), y(v)));
      for (let i = bottoms.length - 1; i >= 0; i--) c.lineTo(x(first + i), y(bottoms[i]));
      c.closePath();
      c.fillStyle = color;
      c.fill();
    };
    const [worn, film] = [Array.from(wear.plateWorn()), Array.from(wear.plateFilm())];
    const ground = worn.map((v) => -v);
    const deep = worn.map(() => -10);
    area(0, ground, deep, mix(colors.s1, colors.stage, 0.55));
    area(0, ground.map((v, i) => v + film[i]), ground, colors.s2);

    const [under, blockFilm] = [Array.from(wear.underside()), Array.from(wear.blockFilm())];
    const low = under.map((v) => wear.height + v);
    const own = low.map((v, i) => v + blockFilm[i]);
    const [first] = wear.place();
    area(first, own.map(() => 10), own, mix(colors.s2, colors.stage, 0.55));
    area(first, own, low, colors.s1);

    // Pressure as an area that hangs from the contact.
    const pressure = Array.from(wear.pressure());
    const most = Math.max(...pressure);
    const touching = pressure.map((p, i) => [p, i]).filter(([p]) => p > 0);
    for (const [p, i] of touching) {
      stroke(c, [[x(first + i), y(low[i]) + 3], [x(first + i), y(low[i]) + 3 + (46 * p) / most]], fade(colors.s3, 0.8), Math.max(1.5, 0.5 * scale * CELL));
    }
    const middle = first + (touching[0][1] + touching.at(-1)[1]) / 2;
    letters(c, `up to ${digits(most, 2)} N/mm²`, x(middle), y(low[touching[0][1]]) + 64, { size: 12 });
    letters(c, "Block", x(first + (BLOCK - 1) / 2), 18);
    letters(c, "Plate", 30, view.height - 16);
    letters(c, `Heights are ${STRETCH} times enlarged`, view.width - 12, view.height - 16, { size: 12, align: "right", color: colors.muted, weight: 500 });

    const [lostBlock, lostPlate, onBlock, onPlate, dust] = wear.volumes();
    const cubic = (v) => `${digits(v, 3)} mm³`;
    out.set({
      way: `${digits(wear.way, 3)} m`,
      block: cubic(lostBlock),
      plate: cubic(lostPlate),
      stuck: cubic(onBlock + onPlate),
      dust: cubic(dust),
    });
    const [law] = wear.archard();
    const done = wear.height < LAST ? " The block is used up." : "";
    say(`Archard's law for the block: ${wear.coefficient} × ${load.value} N × ${digits(1000 * wear.way, 3)} mm / ${block.value} N/mm² = ${digits(law, 3)} mm³.${done}`);
    const line = (name, color, k) => ({ name, color, points: history.map((h) => [h[0], h[k]]) });
    chart.update({ series: [line("Block", "s2", 1), line("Plate", "s1", 2), line("Sticks", "s3", 3)] });
    dirty = false;
  }

  start();
  // The first picture shows a pin that already has a flat spot.
  for (let i = 0; i < 360; i++) step(1 / 60);
  draw();

  return {
    redraw: draw,
    frame(dt) {
      if (running) step(dt);
      if (dirty || view.dirty) {
        view.dirty = false;
        draw();
      }
    },
  };
}
