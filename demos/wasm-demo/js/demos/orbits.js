// A planet around the sun. The reader throws it, and pieces of equal time show their equal areas.

import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";

/** One astronomical unit per year in kilometers per second. */
const SPEED = 4.7405;
/** One astronomical unit in million kilometers. */
const UNIT = 149.6;
/** Length of the arrow for a speed of 1. */
const ARROW = 0.1;
const PIECES = 12;
const ROUND = 2 * Math.PI;
/** Place and velocity at the start. */
const EXAMPLES = {
  earth: ["Earth", [1, 0], [0, ROUND]],
  stretched: ["Stretched", [0.45, 0], [0, 11.9]],
  escape: ["Too fast", [0.7, -0.4], [2.2, 10.8]],
};

const pairs = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);

export function mount(root, { OrbitLab }) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, [name]]) => [id, name]), "stretched", () => load());
  const canvas = stage(root, "The orbit of a planet around the sun. Drag the start of the planet, or the tip of its arrow.", "tall grab");
  const say = caption(root);
  const numbers = readouts(root, { year: "One round", speed: "Speed now", far: "Distance now", closest: "Closest", farthest: "Farthest", pieces: "Smallest and largest piece" });
  const bar = controls(root);
  const pieces = bar.toggle("Show pieces of equal time", true);
  const pace = bar.slider("Seconds for each year", { min: 2, max: 20, value: 6 });
  const view = new View(canvas, { flat: true, target: [-0.75, 0, 0], fit: [2, 1.35] });
  let [place, velocity] = [[1, 0], [0, ROUND]];
  let lab = null;
  let path = [];
  /** Outlines of the pieces, each one with the sun as a corner. */
  let slices = [];
  /** Years that one piece takes. */
  let slice = 1;
  let time = 0;

  function load() {
    [, place, velocity] = EXAMPLES[example.value].map((x) => (Array.isArray(x) ? [...x] : x));
    solve();
  }

  function solve() {
    lab?.free();
    lab = new OrbitLab(...place, ...velocity);
    const { period } = lab;
    const back = Number.isFinite(period) && period < 200;
    slice = back ? period / PIECES : 1 / PIECES;
    path = pairs(back ? lab.way(0, period, 720) : lab.way(-4, 4, 1600));
    slices = Array.from({ length: PIECES }, (_, i) => [[0, 0, 0], ...pairs(lab.way(i * slice, (i + 1) * slice, 60))]);
    const areas = slices.map((_, i) => lab.area(i * slice, (i + 1) * slice));
    numbers.set({
      year: !Number.isFinite(period) ? "never" : period < 1 ? `${digits(365.25 * period)} days` : `${digits(period)} years`,
      closest: `${digits(UNIT * lab.closest)} million km`,
      farthest: Number.isFinite(lab.farthest) ? `${digits(UNIT * lab.farthest)} million km` : "no limit",
      pieces: `${digits(Math.min(...areas), 4)} and ${digits(Math.max(...areas), 4)} AU²`,
    });
    say(!back ? "This planet is too fast. The sun bends its way, but it never comes back. The pieces still have equal areas."
      : `Each piece takes ${digits(365.25 * slice)} days. Close to the sun, the pieces are short and wide, because the planet is fast there. All of them have the same area.`);
    time = 0;
  }

  draggable(view, () => [
    {
      at: [place[0] + ARROW * velocity[0], place[1] + ARROW * velocity[1], 0],
      reach: 30,
      move: ([x, y]) => {
        velocity = [(x - place[0]) / ARROW, (y - place[1]) / ARROW];
        solve();
      },
    },
    {
      at: [...place, 0],
      reach: 24,
      move: ([x, y]) => {
        // Not into the sun.
        const far = Math.hypot(x, y) || 1;
        const size = Math.max(0.15, far) / far;
        place = [x * size, y * size];
        solve();
      },
    },
  ]);

  function draw() {
    const [x, y, vx, vy] = lab.after(time);
    view.clear();
    if (pieces.checked) {
      const done = time / slice;
      slices.forEach((points, i) => {
        if (i < done) view.polygon(points, { fill: fade(i % 2 ? colors.s1 : colors.s3, 0.28), lift: -5 });
      });
    }
    view.path(path, fade(colors.muted, 0.8), 1.5, { lift: -2 });
    view.dot([0, 0, 0], 11, colors.s2, { lift: 1 });
    view.text([0, 0, 0], "Sun", { dx: 0, dy: -18, align: "center" });
    view.arrow([...place, 0], [ARROW * velocity[0], ARROW * velocity[1], 0], colors.ink, 2, 2);
    view.dot([...place, 0], 4, colors.ink, { lift: 3 });
    view.dot([place[0] + ARROW * velocity[0], place[1] + ARROW * velocity[1], 0], 5, colors.ink, { lift: 3 });
    view.line([0, 0, 0], [x, y, 0], fade(colors.s1, 0.7), 1.5, { lift: 0 });
    view.dot([x, y, 0], 8, colors.s1, { lift: 5 });
    view.flush();
    numbers.set({ speed: `${digits(SPEED * Math.hypot(vx, vy))} km/s`, far: `${digits(UNIT * Math.hypot(x, y))} million km` });
  }

  load();
  return {
    redraw: () => draw(),
    frame(dt) {
      time += dt / pace.value;
      // A planet that left the picture starts again.
      const { period } = lab;
      if (Number.isFinite(period) && period < 200) {
        if (time > 2 * period) time = period + (time % period);
      } else if (time > 2.5) time = 0;
      draw();
      view.dirty = false;
    },
  };
}
