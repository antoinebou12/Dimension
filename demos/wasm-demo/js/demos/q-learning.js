// A world of cells that the reader paints, and a robot that learns to walk through it.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { pointer, stroke } from "../flat.js";
import { WAYS, drawAgent, drawCells, groundOf, layout, signed } from "../reward-map.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [10, 6];
const WORLDS = {
  short: ["A dangerous short cut", ["..........", ".##.....#.", ".#.xxx..#G", ".#......#.", "...xxx....", "S........."]],
  prizes: ["Two prizes", ["..........", "..##..##..", "S.#g..#..G", "..##..##..", "..........", ".........."]],
  open: ["An open field", ["..........", "..........", "S........G", "..........", "..........", ".........."]],
};
const BRUSHES = [["#", "Walls"], ["x", "Pits, −1"], ["G", "Goals, +1"], ["g", "Small prizes, +0.3"], [".", "Free ground"]];
/** Steps per second for each position of the slider. */
const SPEEDS = [0, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000];
const SHOWN = 200;

export function mount(root, { RewardWalk }) {
  const show = choice(root, "Show", [["learned", "What it has learned"], ["exact", "What is true"]], "learned", () => (dirty = true));
  const canvas = stage(root, "A map with a goal, pits and walls. The robot walks around and writes four numbers into each cell. Paint with the pointer, or move with the arrow keys and paint with the space bar", "tall paint q-own");
  canvas.tabIndex = 0;
  legend(root, [["good", "Expects a reward in this direction"], ["bad", "Expects a pit"], ["s1", "The robot and its best way"]]);
  const say = caption(root);
  const bar = controls(root);
  const place = bar.select("Map", Object.entries(WORLDS).map(([id, [name]]) => [id, name]), "short", () => load());
  const brush = bar.select("Paint", BRUSHES, "#");
  const speed = bar.slider("Speed", { min: 0, max: SPEEDS.length - 1, value: 6, format: (i) => (SPEEDS[i] ? `${SPEEDS[i].toLocaleString("en-US")} steps/s` : "stopped") });
  const percent = (v) => `${v}%`;
  const rate = bar.slider("Learning rate", { min: 1, max: 100, value: 50, format: percent }, () => (dirty = true));
  const discount = bar.slider("Discount", { min: 50, max: 99, value: 90, format: (v) => (v / 100).toFixed(2) }, () => (stale = dirty = true));
  const random = bar.slider("Random steps", { min: 0, max: 100, value: 10, format: percent }, () => (dirty = true));
  const slip = bar.slider("Slippery ground", { min: 0, max: 60, step: 5, value: 0, format: percent }, () => (stale = dirty = true));
  bar.button("One step", () => {
    speed.value = 0;
    walk(1);
  });
  bar.button("100 episodes", () => {
    world.practice(100, ...settings());
    trail = [];
    collect();
  });
  bar.button("Forget everything", () => load());
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const out = readouts(side, { episodes: "Episodes", worth: "Value of the start, learned", exact: "True value of the start", way: "Best way so far" });
  const chart = new View(stage(left, "Steps of the last episodes. Green ones reached a prize and red ones fell into a pit", "low"), { flat: true });

  const view = new View(canvas, { flat: true });
  let world = null;
  let cells = [];
  let seed = 1;
  let history = [];
  let trail = [];
  let exact = [];
  let cursor = null;
  let painting = null;
  let owed = 0;
  let stale = true;
  let dirty = true;

  function load() {
    world?.free();
    const picture = WORLDS[place.value][1].join("\n");
    world = new RewardWalk(picture, seed);
    cells = groundOf(picture);
    history = [];
    trail = [];
    stale = dirty = true;
  }

  const settings = () => [rate, discount, random, slip].map((slider) => slider.value / 100);

  function walk(count) {
    for (const cell of world.walk(count, ...settings())) {
      if (cell < 0) trail = [];
      else trail.push(cell);
    }
    trail = trail.slice(-12);
    collect();
  }

  /** Takes over the episodes that have ended since the last time. */
  function collect() {
    const fresh = world.episodes(history.length);
    for (let i = 0; i < fresh.length; i += 2) history.push([fresh[i], fresh[i + 1]]);
    dirty = true;
  }

  function put(cell) {
    if (cell === null || cell === world.start || cells[cell] === brush.value) return;
    world.setCell(cell, brush.value);
    cells[cell] = brush.value;
    trail = [];
    stale = dirty = true;
  }

  const area = () => layout(view, COLUMNS, ROWS);
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    const cell = area().cellAt(...pointer(view, e));
    painting = cell === world.start ? "start" : "cells";
    if (painting === "cells") put(cell);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!painting) return;
    const cell = area().cellAt(...pointer(view, e));
    if (painting === "cells") put(cell);
    else if (cell !== null && cell !== world.start && cells[cell] === ".") {
      world.setStart(cell);
      trail = [];
      stale = dirty = true;
    }
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (painting = null));
  canvas.addEventListener("keydown", (e) => {
    const way = ["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft"].indexOf(e.key);
    if (way < 0 && e.key !== " ") return;
    e.preventDefault();
    cursor ??= world.start;
    if (e.key === " ") put(cursor);
    else {
      const [x, y] = [(cursor % COLUMNS) + WAYS[way][0], Math.floor(cursor / COLUMNS) + WAYS[way][1]];
      if (x >= 0 && x < COLUMNS && y >= 0 && y < ROWS) cursor = y * COLUMNS + x;
    }
    dirty = true;
  });
  canvas.addEventListener("blur", () => {
    cursor = null;
    dirty = true;
  });

  const bestOf = (values, cell) => Math.max(...values.slice(4 * cell, 4 * cell + 4));

  function draw() {
    if (stale) exact = Array.from(world.exact(discount.value / 100, slip.value / 100));
    stale = false;
    const learned = Array.from(world.values());
    const values = show.value === "exact" ? exact : learned;
    const way = Array.from(world.bestWay(Float64Array.from(values)));
    const arrives = way.pop() === 1;
    const at = area();
    const c = view.context;
    view.clear();
    const under = () => arrives && stroke(c, way.map(at.middle), fade(colors.s1, 0.4), Math.max(4, 0.16 * at.side));
    drawCells(c, at, cells, values, { start: world.start, under });
    trail.forEach((cell, i) => {
      c.beginPath();
      c.arc(...at.middle(cell), 0.08 * at.side, 0, 7);
      c.fillStyle = fade(colors.s1, (0.7 * (i + 1)) / trail.length);
      c.fill();
    });
    const last = trail.at(-1);
    const look = last === undefined ? 1 : WAYS.findIndex(([dx, dy]) => world.place === last + dx + dy * COLUMNS);
    drawAgent(c, at.middle(world.place), at.side, { way: look < 0 ? 1 : look });
    if (cursor !== null) {
      c.strokeStyle = colors.s2;
      c.lineWidth = 3;
      c.strokeRect(...at.corner(cursor).map((v) => v + 1.5), at.side - 3, at.side - 3);
    }
    drawChart();

    const known = bestOf(learned, world.start);
    const truth = bestOf(exact, world.start);
    out.set({ episodes: history.length.toLocaleString("en-US"), worth: signed(known, 3), exact: signed(truth, 3), way: arrives ? `${way.length} steps` : "none yet" });
    if (show.value === "exact") say(truth > 0 ? "These values come from the rules of the world, without a single step. The robot does not know the rules." : "The rules say that no reward can be reached from the start.");
    else if (!history.length) say("The robot knows nothing. All numbers are zero, so it walks at random until it finds something.");
    else if (!learned.some((v) => v > 0)) say("It has only found pits so far. The red sides keep it away from them.");
    else if (known <= 0) say("Some cells near a prize have good numbers now. Each visit takes the news one cell further back.");
    else if (known < 0.98 * truth) say("The values reach the start. They still grow with every visit.");
    else say(random.value ? "At the start, the robot expects almost exactly what is true. It still takes random steps, in case the world has changed." : "At the start, the robot expects what is true, and it never tries anything else.");
  }

  function drawChart() {
    const last = history.slice(-SHOWN);
    const first = history.length - last.length;
    const most = Math.max(20, ...last.map(([, steps]) => steps));
    const plot = new Plot(chart, { x: [first, first + Math.max(20, last.length)], y: [0, most], box: [52, 24, -14, -40] });
    chart.clear();
    plot.axes({ x: "Episode", y: "Steps until the end" });
    last.forEach(([reward, steps], i) => plot.bar(first + i + 0.1, first + i + 0.9, 0, steps, reward > 0 ? colors.good : colors.bad));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      owed += dt * SPEEDS[speed.value];
      const count = Math.min(1000, Math.floor(owed));
      if (count) {
        walk(count);
        owed = Math.min(owed - count, 1);
      }
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
