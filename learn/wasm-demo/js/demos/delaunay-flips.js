// Thin triangles become Delaunay triangles, one flip after the other.

import { Board, plural, threes } from "../points.js";
import { mover } from "../mover.js";
import { lineChart } from "../chart.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { colors, fade } from "../view.js";

/** Triangles with a smaller angle than this, in degrees, get a color. */
const THIN = 20;

export function mount(root, { DelaunayFlips, delaunayCircles, delaunayPoints, delaunaySmallestAngles }) {
  const board = new Board(root, "Triangles between points. In each step, one side turns", "", (i) => {
    change();
    panel.update(i);
  });
  const { view } = board;
  legend(root, [["s2", "Thin triangles, and the next side to turn"], ["s3", "The side that has just turned"]]);
  const say = caption(root);
  const steps = player(root, { label: "Flip", interval: 0.7, onChange: () => mark() });
  const row = controls(root);
  const count = row.slider("Number of points", { min: 4, max: 40, value: 14 }, () => load());
  const out = readouts(root, { start: "Smallest angle at the start", now: "Now", end: "In the end", broken: "Sides that break the rule" });
  const chart = lineChart(root, { title: "Smallest angle after each flip", x: "Flips", y: "Degrees", height: 200, format: (v) => `${Number(v.toFixed(1))}°` });
  const panel = mover(root, {
    title: "Move a point with sliders", name: "Point", axes: ["Left to right", "Down to up"], low: -0.96, high: 0.96,
    count: () => board.places.length,
    get: (i) => board.places[i],
    move: (i, place) => {
      board.place(i, place);
      change();
    },
  });

  let flips = null;
  let flat = null;
  let angles = [];

  function load() {
    board.fill(delaunayPoints("spread", count.value, 48));
    change();
    steps.go(0);
    panel.update(0);
  }

  function change() {
    flips?.free();
    flat = board.flat();
    flips = new DelaunayFlips(flat);
    angles = [...flips.angles()];
    chart.update({ series: [{ name: "Angle", color: "s3", points: angles.map((angle, i) => [i, angle]) }] });
    steps.setMax(flips.count);
    view.dirty = true;
  }

  function mark() {
    chart.update({ marker: steps.step });
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const now = steps.step;
    const last = now === flips.count;
    const triangles = flips.triangles(now);
    const smallest = delaunaySmallestAngles(flat, triangles);
    threes(triangles).forEach((t, i) => {
      const thin = Math.max(0, 1 - smallest[i] / THIN);
      board.shapes(flat, t, 3, { fill: thin > 0 ? fade(colors.s2, 0.08 + 0.5 * thin) : fade(colors.s1, 0.08) });
    });
    board.shapes(flat, triangles, 3, { stroke: fade(colors.ink, 0.6), width: 1.3, lift: 1 });
    const broken = flips.broken(now);
    if (now > 0) {
      const [a, , c] = flips.flip(now - 1);
      board.shapes(flat, [a, c], 2, { stroke: colors.s3, width: 4, lift: 3 });
    }
    if (!last) {
      // The new side goes from a to c, the old one from b to d.
      const [a, b, c, d] = flips.flip(now);
      board.circles(delaunayCircles(flat, new Uint32Array([a, b, d])), { stroke: fade(colors.s2, 0.8), width: 1.5, lift: 2 });
      board.shapes(flat, [b, d], 2, { stroke: colors.s2, width: 4, lift: 4 });
      view.dot(board.at(c), 8, colors.s2, { lift: 55 });
    }
    board.dots();
    view.flush();
    say(angles[0] === 0 ? "All points are on one line, so there are no triangles." : last
      ? `${now ? `Done after ${plural(now, "flip")}.` : "Nothing to do."} No circle contains another point, and these are the Delaunay triangles.`
      : `The circle of one triangle at the orange side contains the orange point. So this side turns next. ${broken.length === 2 ? "One side breaks" : `${broken.length / 2} sides break`} the rule.`);
    const degrees = (v) => `${v.toFixed(1)}°`;
    out.set({ start: degrees(angles[0]), now: degrees(angles[now]), end: degrees(angles.at(-1)), broken: broken.length / 2 });
  }

  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (!flips) {
        board.fit();
        load();
        steps.play();
      } else if (board.fit()) change();
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
