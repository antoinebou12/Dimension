// One small step of a rope that touches itself, taken apart. The lines of the algorithm light up.

import { View, colors, draggable, fade } from "../view.js";
import { algorithm, caption, controls, h, player, readouts, stage } from "../ui.js";
import { add, clamp, mulAdd, scale, sub, vectors } from "../math.js";

const [PIECE, RADIUS, POINTS] = [0.14, 0.085, 25];
const STEP = 0.01;
const START = [-1, -0.42, 0];
/** The length of the bend between both arms. */
const BEND = 1.05;
/**
 * How the rope got here: its lower arm became longer, and its upper arm came down. More than half a
 * radius would be over the speed limit of the rope.
 */
const CHANGE = [0.013, 0.026];

const LINES = [
  [0, "*for each* small step", ""],
  [1, "move all pieces", "as if nothing were in the way", 0],
  [1, "*for each* two pieces in boxes side by side", "a grid finds them", 1],
  [2, "*if* they are neighbors: *skip* them", "nearer than π · radius along the rope", 2],
  [2, "gap = distance − 2 · radius", "between the nearest places", 3],
  [2, "*if* gap < 0:", "", 3],
  [3, "push both apart by −gap", "half each", 4],
  [3, "slow down the sliding", "at most by friction · −gap", 5],
  [1, "speed = way / time", "", 6],
];

/** A rope with two arms. The lower one is level, and the upper one leans down to it. */
function bent([arm, lean]) {
  const points = [START];
  for (let i = 0; i < POINTS - 1; i++) {
    const share = clamp(((i + 0.5) * PIECE - arm) / BEND, 0, 1);
    const angle = share * (Math.PI + lean);
    points.push(mulAdd(points[i], [Math.cos(angle), Math.sin(angle), 0], PIECE));
  }
  return points;
}

const middle = (points, i) => scale(add(points[i], points[i + 1]), 0.5);
const centimeters = (x) => `${(100 * x).toFixed(1)} cm`;

export function mount(root, { RopeLab }) {
  const row = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  root.append(row);
  const canvas = stage(left, "A rope that bends back to itself. You can drag its end.");
  const mark = algorithm(right, LINES);
  const steps = player(root, { label: "Part", interval: 2.4, onChange: () => (view.dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const friction = bar.slider("Friction", { min: 0, max: 1, step: 0.1, value: 0.6 }, () => compute());
  const numbers = readouts(root, { all: "All pairs", near: "Near each other", left: "Without neighbors", touching: "Overlap", depth: "Deepest overlap" });
  const view = new View(canvas, { flat: true, fit: [0.98, 0.66], target: [-0.28, -0.05, 0] });

  /** The length of the lower arm, and how far the upper one leans down. */
  let shape = [1.2, 0.42];
  let found = null;
  const before = () => bent(shape.map((x, i) => x - CHANGE[i]));

  /** One small step from the old rope, so that without collisions it ends as `shape`. */
  function result(grip) {
    const old = before();
    const lab = new RopeLab(old.flat(), RADIUS, 0.2);
    lab.setSteps(1, 0, 0);
    lab.setWorld(0);
    lab.setSurface(true, grip);
    lab.setVelocities(bent(shape).flatMap((p, i) => scale(sub(p, old[i]), 1 / STEP)));
    lab.step(STEP);
    const points = vectors(lab.points());
    lab.free();
    return points;
  }

  function compute() {
    const points = bent(shape);
    const lab = new RopeLab(points.flat(), RADIUS, 0.2);
    const near = lab.nearPairs();
    const pairs = [];
    for (let i = 0; i < near.length; i += 2) {
      const [a, b] = [near[i], near[i + 1]];
      const places = vectors(lab.closest(a, b));
      const gap = Math.hypot(...sub(places[1], places[0])) - 2 * RADIUS;
      pairs.push({ a, b, places, gap, skip: lab.areNeighbors(a, b) });
    }
    lab.free();
    const others = pairs.filter((pair) => !pair.skip);
    const deep = others.filter((pair) => pair.gap < 0).sort((p, q) => p.gap - q.gap);
    found = { old: before(), points, pairs, others, deep, smooth: result(0), final: result(friction.value) };
    numbers.set({
      all: ((POINTS - 1) * (POINTS - 2)) / 2,
      near: pairs.length,
      left: others.length,
      touching: deep.length,
      depth: deep.length ? centimeters(-deep[0].gap) : "none",
    });
    view.dirty = true;
  }

  const TEXTS = [
    () => "The grey line is where the rope was. It moves with its speed, and its end lands inside of another part of the rope. You can drag the end.",
    () => `${POINTS - 1} pieces make ${((POINTS - 1) * (POINTS - 2)) / 2} pairs. The grid only looks into the boxes around a piece, and finds the ${found.pairs.length} pairs that are near each other.`,
    () => `Pieces that follow each other always overlap. If they pushed each other apart, the rope would explode. So ${found.pairs.length - found.others.length} pairs are skipped, and ${found.others.length} are left.`,
    () => (found.deep.length ? `For each pair, only the two nearest places count. ${found.deep.length} pairs are closer than two times the radius: they overlap.` : "No pair is closer than two times the radius. Drag the end further down."),
    () => "Both pieces of a pair move apart along the line between the nearest places, each by half of the overlap. The ends of a piece share its push.",
    () => `The end also slides along the rope. Friction takes a part of this way back, but never more than friction × overlap. The arrows show the way of the end, six times as long.`,
    () => "The new speed is the way that the rope really went, divided by the time. So the speed into the other part is gone, without any more rules.",
  ];

  function rope(points, colorOf) {
    for (let i = 0; i < POINTS - 1; i++) view.capsule(points[i], points[i + 1], RADIUS, colorOf(i));
  }

  function draw() {
    const { step } = steps;
    const { old, points, pairs, others, deep, smooth, final } = found;
    const tip = POINTS - 1;
    const now = step < 4 ? points : step === 4 ? smooth : final;
    const red = new Set(step === 3 ? deep.flatMap(({ a, b }) => [a, b]) : []);
    view.clear();
    if (step === 1) {
      // The boxes are as large as the distance at which two pieces can still touch.
      const size = 1.1 * PIECE + 2 * RADIUS;
      for (let x = -5; x <= 5; x++) view.line([x * size, -1, 0], [x * size, 1, 0], colors.line, 1, { lift: -10 });
      for (let y = -3; y <= 3; y++) view.line([-2, y * size, 0], [2, y * size, 0], colors.line, 1, { lift: -10 });
    }
    rope(now, (i) => (red.has(i) ? colors.bad : colors.s1));
    if (step === 0 || step === 6) {
      view.path(old, colors["ink-2"], 2, { lift: 5 });
      view.arrow(old[tip], sub(now[tip], old[tip]), colors.ink, 3, 6);
    }
    if (step === 1 || step === 2) {
      for (const { a, b, skip } of pairs) {
        const faded = step === 2 && skip;
        view.line(middle(points, a), middle(points, b), faded ? fade(colors.ink, 0.15) : colors.s2, faded ? 1 : 2.5, { lift: 5 });
      }
      for (let i = 0; i < tip; i++) view.dot(middle(points, i), 3, colors.ink, { lift: 6 });
    }
    if (step === 3) {
      for (const { places } of others) {
        view.line(...places, colors.ink, 1.5, { lift: 5 });
        for (const place of places) view.dot(place, 3, colors.ink, { lift: 6 });
      }
    }
    if (step === 4) {
      for (let i = 0; i < POINTS; i++) {
        const way = sub(smooth[i], points[i]);
        // Three times as long, or the small ones would be hidden in the rope.
        if (Math.hypot(...way) > 0.004) view.arrow(points[i], scale(way, 3), colors.ink, 2, 5);
      }
    }
    if (step === 5) {
      // How far the end has slid along the lower arm, six times as long as it is.
      for (const [end, height, color, name] of [[smooth, 0.27, colors["ink-2"], "without friction"], [final, 0.17, colors.ink, "with friction"]]) {
        const from = add(old[tip], [0, height, 0]);
        const way = 6 * (end[tip][0] - old[tip][0]);
        view.arrow(from, [way, 0, 0], color, 3, 6);
        view.text(from, name, { dx: -4, dy: -8, color });
      }
    }
    view.dot(now[tip], 7, colors.s2, { lift: 4 });
    view.flush();
    say(TEXTS[step]());
    mark(step);
  }

  /** The shape whose end is nearest to a place, found by trying a few hundred. */
  function reach(place) {
    let best = Infinity;
    for (let arm = 1.0; arm <= 1.4; arm += 0.02) {
      for (let lean = 0.1; lean <= 0.44; lean += 0.02) {
        const end = bent([arm, lean])[POINTS - 1];
        const d = Math.hypot(end[0] - place[0], end[1] - place[1]);
        if (d < best) [best, shape] = [d, [arm, lean]];
      }
    }
    compute();
  }

  compute();
  draggable(view, () => [{ at: found.points[POINTS - 1], move: reach }]);
  steps.setMax(TEXTS.length - 1);
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
