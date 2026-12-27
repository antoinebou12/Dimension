// Points come one after the other: the circles that contain a new one, the hole and new triangles.

import { Board, plural, threes } from "../points.js";
import { clickable } from "../surface.js";
import { mover } from "../mover.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { colors, fade } from "../view.js";

/** Three points make the first triangle. After that, each point takes four steps. */
const FIRST = 3;
const PHASES = 4;
const START = 9;
const MOST = 40;

export function mount(root, { DelaunaySteps, delaunayCircles, delaunayPoints }) {
  const board = new Board(root, "Points and triangles between them. A new point comes, and the triangles around it change", "tall", (i) => {
    change();
    panel.update(i);
  });
  const { view } = board;
  legend(root, [["s2", "New point, and the triangles that have to go"], ["s3", "New triangles"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => (view.dirty = true) });
  const row = controls(root);
  row.button("Add a point", () => add(spare[taken++ % spare.length]));
  row.button("Remove the last point", () => {
    if (board.places.length <= FIRST) return;
    board.places.pop();
    change();
    panel.update();
  });
  row.button("Start again", () => start());
  const all = row.toggle("Show all circles", false, () => (view.dirty = true));
  const out = readouts(root, { points: "Points", triangles: "Triangles", hull: "Points on the border", way: "Triangles on the way" });
  const panel = mover(root, {
    title: "Move a point with sliders", name: "Point", axes: ["Left to right", "Down to up"], low: -0.96, high: 0.96,
    count: () => board.places.length,
    get: (i) => board.places[i],
    move: (i, place) => {
      board.place(i, place);
      change();
    },
  });

  // Places for the button that adds points. The first ones are the start.
  board.fill(delaunayPoints("spread", MOST, 12));
  const spare = board.places.slice(START);
  let taken = 0;
  let history = null;
  let flat = null;

  function start() {
    board.fill(delaunayPoints("spread", START, 12));
    change();
    panel.update(0);
    steps.go(0);
    steps.play();
  }

  /** Computes everything again, and stays at the same step. */
  function change() {
    history?.free();
    flat = board.flat();
    history = new DelaunaySteps(flat);
    steps.setMax(PHASES * Math.max(0, board.places.length - FIRST));
    view.dirty = true;
  }

  function add(place) {
    if (board.places.length >= MOST) return;
    board.places.push(place);
    change();
    panel.update();
    steps.go(PHASES * (board.places.length - 1 - FIRST));
    steps.play();
  }

  /** What the picture shows at a step: `point` comes, and `phase` is 0 to 3. */
  function now() {
    if (steps.step === 0) return { point: FIRST - 1, phase: PHASES - 1, first: true };
    return { point: FIRST + Math.floor((steps.step - 1) / PHASES), phase: (steps.step - 1) % PHASES };
  }

  function sentence({ point, phase, first }, { way, around, seen, fresh, after, same }) {
    if (first) return after.length ? "The first three points make a triangle." : "The first three points are on one line, so there is no triangle yet.";
    if (same !== point) return `Point ${point + 1} is exactly at the place of point ${same + 1}, so nothing changes.`;
    if (!after.length) return "All points are on one line so far, so there is no triangle.";
    const outside = seen.length > 0;
    if (phase === 0) {
      return outside
        ? `Point ${point + 1} comes. It is outside of all triangles and sees ${plural(seen.length / 2, "side")} of the border.`
        : `Point ${point + 1} comes. The search starts at the last point, and ${way.length === 3 ? "that triangle already contains the new one" : `goes through ${plural(way.length / 3, "triangle")} to the one that contains it`}.`;
    }
    const count = around.length / 3;
    if (phase === 1) {
      if (!count) return "No circle contains the point, so all triangles stay.";
      return count === 1 ? "One circle contains the point. Its triangle has to go." : `The circles of ${count} triangles contain the point. These triangles have to go.`;
    }
    const sides = plural(fresh.length, "side");
    if (phase === 2) return outside ? `Now the point sees ${sides}.` : `There is a hole now. It has ${sides}, and the point sees all of them.`;
    return `The point connects to the ends of these ${sides}. All circles are empty again.`;
  }

  function draw() {
    view.clear();
    const { point, phase, first } = now();
    const step = { way: history.way(point), around: history.around(point), seen: history.seen(point), same: history.first(point) };
    const before = history.triangles(point);
    step.after = history.triangles(point + 1);
    // The new triangles are the ones with the new point. Their third side is on the border of the hole.
    step.fresh = first ? [] : threes(step.after).filter((t) => t.includes(point));
    const border = step.fresh.flatMap((t) => {
      const k = t.indexOf(point);
      return [t[(k + 1) % 3], t[(k + 2) % 3]];
    });
    const goes = new Set(threes(step.around).map(String));
    const kept = threes(before).filter((t) => !goes.has(String(t))).flat();
    const plain = { fill: fade(colors.s1, 0.1), stroke: fade(colors.ink, 0.55) };
    const moved = { fill: fade(colors.s2, 0.28), stroke: colors.s2, lift: 2 };
    const shown = phase === 3 ? step.after : before;

    if (all.checked) board.circles(delaunayCircles(flat, shown), { stroke: fade(colors.s1, 0.35), width: 1, lift: 1 });
    if (first) board.shapes(flat, step.after, 3, plain);
    if (!first && phase === 0) {
      board.shapes(flat, before, 3, plain);
      if (step.seen.length) board.shapes(flat, step.seen, 2, { stroke: colors.s2, width: 3, lift: 3 });
      else {
        board.shapes(flat, step.way, 3, { fill: fade(colors.s2, 0.13), lift: 1 });
        board.shapes(flat, step.way.slice(-3), 3, { fill: fade(colors.s2, 0.25), stroke: colors.s2, width: 2, lift: 2 });
      }
    }
    if (phase === 1) {
      board.shapes(flat, kept, 3, plain);
      board.shapes(flat, step.around, 3, moved);
      board.circles(delaunayCircles(flat, step.around), { stroke: colors.s2, lift: 3 });
    }
    if (phase === 2) {
      board.shapes(flat, kept, 3, plain);
      board.shapes(flat, step.around, 3, { stroke: fade(colors.s2, 0.45), width: 1.2, dash: [3, 5], lift: 1 });
      board.shapes(flat, border, 2, { stroke: colors.s2, width: 3, lift: 3 });
    }
    if (!first && phase === 3) {
      board.shapes(flat, step.after, 3, plain);
      board.shapes(flat, step.fresh.flat(), 3, { fill: fade(colors.s3, 0.2), stroke: colors.s3, width: 2, lift: 2 });
    }
    board.dots({ count: first ? FIRST : point });
    if (!first) view.dot(board.at(point), 7, colors.s2, { lift: 60 });
    // Points that come later.
    for (let i = point + 1; i < board.places.length; i++) view.dot(board.at(i), 4, fade(colors.ink, 0.25), { lift: 40, ring: false });
    view.flush();

    say(sentence({ point, phase, first }, step));
    const count = phase === 3 ? point + 1 : point;
    const triangles = shown.length / 3;
    out.set({
      points: count,
      triangles,
      hull: triangles ? history.border(count) : "–",
      way: first || step.seen.length ? "–" : step.way.length / 3,
    });
  }

  clickable(view, (event) => add(board.inside(view.unproject(event))));
  board.fill(delaunayPoints("spread", START, 12));

  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (board.fit()) {
        change();
        panel.update();
      }
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
