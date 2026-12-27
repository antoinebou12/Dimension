// A creature of springs learns to walk. One copy follows slopes, the other one tries its luck.

import { lineChart } from "../chart.js";
import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

/** Lessons until the learning stops, and the runs by luck for each lesson. */
const [LESSONS, TRIES] = [150, 8];
/** Milliseconds for learning in each frame. */
const BUDGET = 5;
/** After the last lesson, the walk goes on for this many times the time of learning. */
const LONGER = 2;
/** The two creatures walk on their own lanes, at these places from left to right. */
const LANES = { best: 0.75, luck: -0.75 };
/** Corners of the faces of the body. */
const FACES = {
  legs: [[0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5], [4, 5, 7, 6], [0, 2, 3, 1]],
  worm: [[0, 1, 3, 2], [12, 14, 15, 13], ...[0, 4, 8].flatMap((r) => [[0, 2, 6, 4], [1, 5, 7, 3], [2, 3, 7, 6], [0, 4, 5, 1]].map((f) => f.map((i) => i + r)))],
};
const meters = (v) => `${v.toFixed(2)} m`.replace("-", "−");

/** Draws a creature. `places` has x, y and z of each point, and `at` moves it to its lane. */
export function drawCreature(view, { places, springs, lengths, faces, color, at = 0 }) {
  const point = (i) => [places[3 * i], places[3 * i + 1], places[3 * i + 2] + at];
  for (const face of faces) view.polygon(face.map(point), { fill: fade(color, 0.3), stroke: fade(color, 0.55), lift: -0.05 });
  springs.forEach(([a, b, muscle], i) => {
    if (muscle < 0) return;
    const [p, q] = [point(a), point(b)];
    // From red for a short muscle to gray for a long one, compared to its length at rest.
    const change = Math.hypot(...p.map((v, k) => q[k] - v)) / lengths[i] - 1;
    view.line(p, q, mix(colors.low, colors.muted, Math.max(0, Math.min(1, 0.5 + 6 * change))), 4.5);
  });
  const joints = new Set(springs.filter(([, , muscle]) => muscle >= 0).flatMap(([a, b]) => [a, b]));
  for (const i of joints) view.ball(point(i), 0.045, color);
}

/** The floor around the creatures, with a line for each meter. */
export function drawGround(view, middle, { width = 1.5, reach = 5, label = 2 } = {}) {
  for (let x = Math.ceil(middle - reach); x <= middle + reach; x++) {
    view.line([x, 0, -width], [x, 0, width], x ? colors.line : colors.muted, x ? 1 : 2.5, { lift: -1e4 });
    if (x % label === 0) view.text([x, 0, width], x ? `${x} m`.replace("-", "−") : "Start", { dx: 0, dy: 16, align: "center", color: colors["ink-2"], lift: -1e3 });
  }
  for (const z of [-width, 0, width]) view.line([middle - reach, 0, z], [middle + reach, 0, z], colors.line, 1, { lift: -1e4 });
}

/** A number with three digits that count, also if it is very large. */
export const long = (v) => (Math.abs(v) < 1000 ? digits(v) : Number(v.toPrecision(3)).toLocaleString("en")).replace("-", "−");

export const triples = (flat) => Array.from({ length: flat.length / 3 }, (_, i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]]);

export function mount(root, { WalkerSchool, walkerTick }) {
  const kind = choice(root, "Creature", [["legs", "Four legs"], ["worm", "Worm"]], "legs", () => restart());
  const canvas = stage(root, "Two creatures walk side by side. Drag to look from another side.", "tall");
  legend(root, [["s1", "Learns from slopes"], ["s2", "Tries its luck"], ["low", "Short muscle"], ["muted", "Long muscle"]]);
  const say = caption(root);
  const bar = controls(root);
  const play = bar.button("Pause", () => learn(!learning));
  bar.button("Start again", () => ((seed += 1), restart()));
  const time = bar.slider("Time to learn for", { min: 1, max: 4, step: 0.5, value: 2, format: (v) => `${v} s` }, () => restart());
  const row = h("div", { class: "main-side" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const chart = lineChart(left, { title: "How far each creature comes in the time to learn for", x: "Lessons", y: "Meters", height: 230 });
  const numbers = readouts(right, { lessons: "Lessons", best: "Best by slopes", luck: "Best by luck", runs: "Runs that luck had", unknowns: "Numbers to learn" });

  const view = new View(canvas, { target: [0, 0.45, 0], fit: [2.6, 1.55], yaw: -0.45, pitch: 0.32 });
  const tick = walkerTick();
  let school = null;
  let [springs, lengths] = [[], []];
  let seed = 0;
  let learning = false;
  /** Runs that the orange student may still make before the next lesson. */
  let owed = 0;
  let points = [];
  let films = {};
  /** Steps in the film. */
  let length = 0;
  let clock = 0;
  let from = 0;

  const count = () => Math.round(time.value / tick);

  function learn(on) {
    learning = on;
    play.textContent = on ? "Pause" : "Learn";
    if (on && !owed && school.learned >= LESSONS) restart();
  }

  function restart() {
    school?.free();
    school = new WalkerSchool(kind.value, count(), seed);
    springs = triples(school.springs());
    lengths = school.restLengths();
    points = [];
    owed = 0;
    note();
    learn(true);
    film();
  }

  /** Records what both creatures can do now. */
  function film() {
    length = (learning ? 1 : LONGER) * count();
    films = Object.fromEntries(Object.keys(LANES).map((who) => [who, school.run(who, length)]));
    from = school.learned;
    clock = 0;
  }

  function note() {
    const [now, best, luck] = school.distances();
    points.push([school.learned, now, best, luck]);
    numbers.set({ lessons: `${school.learned} of ${LESSONS}`, best: meters(best), luck: meters(luck), runs: TRIES * school.learned, unknowns: school.unknowns });
    chart.update({ series: [
      { name: "Slopes", color: "s1", points: points.map(([i, , b]) => [i, b]) },
      { name: "Luck", color: "s2", points: points.map(([i, , , l]) => [i, l]) },
      { name: "Slopes, each lesson", quiet: true, points: points.map(([i, n]) => [i, n]) },
    ] });
  }

  function draw() {
    const values = 3 * (Math.max(...springs.flatMap(([a, b]) => [a, b])) + 1);
    const step = Math.min(length, Math.floor(clock / tick));
    const frame = (who) => films[who].subarray(step * values, (step + 1) * values);
    const middle = (places) => triples(places).reduce((sum, [x]) => sum + x, 0) / (places.length / 3);
    const at = Object.keys(LANES).map((who) => middle(frame(who)));
    // The picture follows the first of both.
    const front = Math.max(...at);
    view.target = [front - 0.9, 0.45, 0];
    view.clear();
    drawGround(view, view.target[0]);
    for (const [who, lane] of Object.entries(LANES)) {
      const color = who === "best" ? colors.s1 : colors.s2;
      drawCreature(view, { places: frame(who), springs, lengths, faces: FACES[kind.value], color, at: lane });
    }
    view.flush();
    const late = step > count();
    say(late ? `Now the time to learn for is over. Both go on with the same rhythm, but nobody has told them what is good for this part.`
      : `This is what both can do after ${from} lessons, at ${(step * tick).toFixed(1)} s. The one that learns from slopes is ${meters(at[0])} from the start, the other one ${meters(at[1])}.`);
  }

  restart();
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) learn(false);
  return {
    redraw: draw,
    frame(dt) {
      const start = performance.now();
      while (learning && performance.now() - start < BUDGET) {
        // First a lesson in small pieces, then the runs of the other student, one by one.
        if (!owed) owed = school.learnPiece() ? TRIES : 0;
        else {
          school.tryLuck(1);
          owed -= 1;
          if (!owed) note();
          if (!owed && school.learned >= LESSONS) learn(false);
        }
      }
      clock += dt;
      if (clock > length * tick + 0.6) film();
      draw();
      view.dirty = false;
    },
  };
}
