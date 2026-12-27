// Three threads want to move. One limit for all stops everybody, and own circles only stop some.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";

const POINTS = 10;

export function mount(root, { OgcScene }) {
  const rule = choice(root, "Rule", [["all", "One limit for all"], ["own", "A circle for each point"]], "own", () => (dirty = true));
  const canvas = stage(root, "Three threads with an arrow at each point for the way it wants to go, and the part that it may go");
  const say = caption(root);
  const numbers = readouts(root, { least: "The slowest point goes", mean: "Mean of all points", free: "Points that go all the way" });
  const bar = controls(root);
  const far = bar.slider("Wanted way", { min: 0.02, max: 0.3, step: 0.01, value: 0.1, format: (v) => `${Math.round(100 * v)} cm` }, () => (dirty = true));
  const scene = new OgcScene("rows");
  scene.measure();
  const flat = scene.points();
  const view = new View(canvas, { flat: true, target: [0, 0.42, 0], fit: [1.25, 0.75] });
  let dirty = true;

  function draw() {
    // The upper thread moves up, away from all others. The middle one moves down.
    const way = (i) => [0, 0, -1, 1][Math.floor(i / POINTS) + 1] * far.value;
    const moves = Float64Array.from({ length: flat.length }, (_, k) => (k % 2 ? way((k - 1) / 2) : 0));
    const shares = scene.shares(moves, rule.value === "all");
    const circles = scene.circles();
    const at = (i, share = 0) => [flat[2 * i], flat[2 * i + 1] + share * moves[2 * i + 1], 0];
    view.clear();
    const movers = [];
    for (let thread = 0; thread < 3; thread++) {
      const row = Array.from({ length: POINTS }, (_, k) => thread * POINTS + k);
      const still = thread === 0;
      if (!still) movers.push(...row);
      view.path(row.map((i) => at(i)), still ? colors.ink : fade(colors.s1, 0.35), 3);
      if (!still) view.path(row.map((i) => at(i, shares[i])), colors.s1, 3, { lift: 2 });
      for (const i of row) {
        if (rule.value === "own" && !still) {
          const [x, y, , k] = view.project(at(i));
          view.push(-3, (c) => {
            c.beginPath();
            c.arc(x, y, Math.min(circles[i], 0.3) * k, 0, 7);
            c.strokeStyle = fade(colors.s2, 0.6);
            c.lineWidth = 1;
            c.stroke();
          });
        }
        if (still) continue;
        view.line(at(i), at(i, 1), fade(colors.muted, 0.6), 1.5, { dash: [3, 4], lift: 0 });
        view.dot(at(i, 1), 2.5, colors.muted, { ring: false, lift: 1 });
        view.dot(at(i, shares[i]), 4, colors.s1, { lift: 3 });
      }
    }
    view.flush();
    const some = movers.map((i) => shares[i]);
    const percent = (x) => `${Math.round(100 * x)} %`;
    const free = some.filter((share) => share > 0.999).length;
    numbers.set({ least: percent(Math.min(...some)), mean: percent(some.reduce((a, b) => a + b, 0) / some.length), free: `${free} of ${some.length}` });
    say(free === some.length ? "Nobody comes close to another thread, so all points go as far as they want."
      : rule.value === "all" ? "The middle of one thread would hit the black thread first. So everybody has to stop, even the upper thread, which only wants to leave."
        : free ? "Only the points close to another thread have small circles. All others go as far as they want, and nobody can cross."
          : "This way is longer than any circle. Everybody goes to the edge of its own circle, and then the program measures again.");
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
