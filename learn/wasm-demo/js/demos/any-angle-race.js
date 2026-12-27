// Time, checks and lengths of the four searches on large maps.

import { View } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, digits, h, stage } from "../ui.js";
import { Queue } from "../flat.js";
import { METHODS, drawWay, findWay, fitMap } from "../angle-map.js";

const SIZE = 200;
const QUESTIONS = 12;
const REPEATS = 3;

export function mount(root, { AngleMap }) {
  const kind = choice(root, "Map", [["rooms", "Rooms with doors"], ["rocks", "Some rocks"], ["open", "Almost open"], ["dense", "Dense rocks"]], "rooms", () => load());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "pair" }, left, right));
  const canvas = stage(left, "A large map, with one of the ways", "square");
  const bars = [
    barChart(right, { title: "Time for one way, in milliseconds", format: (v) => digits(v, 2) }),
    barChart(right, { title: "Checks of a square", format: (v) => String(Math.round(v)) }),
    barChart(right, { title: "Longer than the shortest way", format: (v) => `${v.toFixed(1)}%` }),
  ];
  const say = caption(root);
  const bar = controls(root);
  const shown = bar.select("Show the search of", METHODS, "nested", () => (dirty = true));
  bar.button("Another map", () => {
    seed += 1;
    load();
  });
  const view = new View(canvas, { flat: true });
  const queue = new Queue(12);
  let seed = 1;
  let map = null;
  let questions = [];
  let results = [];
  let picture = null;
  let dirty = true;

  function load() {
    root.dataset.done = "false";
    map?.free();
    map = AngleMap.large(kind.value, SIZE, seed);
    // The same questions for all searches: from the left to the right side.
    questions = [];
    let state = seed;
    const chance = () => ((state = (state * 48271) % 2147483647) / 2147483647);
    for (let i = 0; i < 40 * QUESTIONS && questions.length < QUESTIONS; i++) {
      const [start, goal] = [0, 0.8].map((from) => [Math.round((from + 0.2 * chance()) * SIZE), Math.round(chance() * SIZE)]);
      map.search(Int32Array.from(start), Int32Array.from(goal), "nested");
      if (Number.isFinite(map.length)) questions.push([start, goal]);
    }
    results = METHODS.map(() => questions.map(() => ({ time: Infinity, reads: 0, length: 0 })));
    // One search after the other for each question, so that a slow moment is fair to all of them.
    queue.start(REPEATS * questions.length * METHODS.length, (i) => {
      const [method, question] = [i % METHODS.length, Math.floor(i / METHODS.length) % questions.length];
      const [start, goal] = questions[question].map((spot) => Int32Array.from(spot));
      const begin = performance.now();
      map.search(start, goal, METHODS[method][0]);
      const time = performance.now() - begin;
      const old = results[method][question];
      results[method][question] = { time: Math.min(old.time, time), reads: map.reads, length: map.length };
    });
    dirty = true;
  }

  function measured() {
    const sum = (rows, key) => rows.reduce((total, row) => total + row[key], 0) / rows.length;
    const best = sum(results[3], "length");
    const rows = (value) => METHODS.map(([, name], i) => ({ name, value: value(results[i]), color: i === 3 ? "s3" : "s1" }));
    bars[0].update(rows((r) => sum(r, "time")));
    bars[1].update(rows((r) => sum(r, "reads")));
    bars[2].update(rows((r) => 100 * Math.max(0, sum(r, "length") / best - 1)));
    const times = results.map((r) => sum(r, "time"));
    const [grid, , zeta, nested] = times;
    root.dataset.done = "true";
    say(`Average of ${questions.length} ways, measured on your device just now. Nested ellipses take ${digits(nested / zeta, 2)} times as long as one large ellipse, and ${digits(nested / grid, 2)} times as long as A* on the grid.`);
  }

  function draw() {
    if (!questions.length) return;
    picture = findWay(map, ...questions[0], shown.value);
    view.clear();
    drawWay(view.context, fitMap(view, picture.size, 1), picture);
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!queue.done) {
        queue.run();
        say(`Measuring ${questions.length} ways with each search …`);
        if (queue.done) measured();
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
