// Two soft blocks fly towards each other. Only one method notices without being told.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { vectors2 } from "../methods-scene.js";

const FRAME = 1 / 60;
/** The picture is slower than real life. */
const SLOW = 1 / 3;
const SPEED = 1;
const ENOUGH = { energy: 4, constraints: 20 };
const TEXT = {
  points: "Each point knows the neighbors that it had at the start. A point of the other block is none of them, so there is no force, and the blocks pass through each other.",
  hybrid: "Both blocks write their speed into the same grid. A place in the grid has only one speed, so the blocks stop there, get flat, and jump back. Nobody has written a line about contact.",
  energy: "The energy only counts how the triangles are deformed. Nothing makes it larger when two blocks are at the same place, so they pass through each other.",
  constraints: "There are rules for edges and areas, but none that says: stay out of the other block. So they pass through each other.",
};

export function mount(root, { MethodLab }) {
  const pick = choice(root, "Method", [["points", "Point-based"], ["hybrid", "Hybrid"], ["energy", "Energy-based"], ["constraints", "Constraint-based"]], "hybrid", () => restart());
  const canvas = stage(root, "Two soft blocks that fly towards each other", "low");
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [0.75, 0.33] });
  const bar = controls(root);
  const inside = bar.toggle("Show the grid", true, draw);
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { before: "Speed of the left block at first", now: "Speed now", feel: "Do they feel each other?" });
  const say = caption(root);
  let lab, triangles, steps, time;

  function restart() {
    lab?.free();
    lab = MethodLab.blocks(pick.value, 8, SPEED, 1e5);
    triangles = lab.triangles();
    steps = ENOUGH[pick.value] ?? lab.needed(FRAME * SLOW);
    time = 0;
    inside.parentElement.hidden = pick.value !== "hybrid";
    numbers.set({ before: `${SPEED.toFixed(2)} m/s`, feel: pick.value === "hybrid" ? "yes" : "no" });
    say(TEXT[pick.value]);
  }

  function draw() {
    view.clear();
    const points = vectors2(lab.points());
    const half = points.length / 2;
    if (pick.value === "hybrid" && inside.checked) {
      const grid = lab.grid();
      let most = 0;
      for (let i = 2; i < grid.length; i += 3) most = Math.max(most, grid[i]);
      for (let i = 0; i < grid.length; i += 3) {
        const size = 0.006 * Math.sqrt(grid[i + 2] / most) + 0.0015;
        const [x, y] = [grid[i], grid[i + 1]];
        view.polygon([[x - size, y - size, 0], [x + size, y - size, 0], [x + size, y + size, 0], [x - size, y + size, 0]], { fill: fade(colors.ink, 0.5), lift: 3 });
      }
    }
    for (let i = 0; i < triangles.length; i += 3) {
      const color = triangles[i] < half ? colors.s1 : colors.s2;
      view.polygon([0, 1, 2].map((k) => points[triangles[i + k]]), { fill: fade(color, 0.45), stroke: mix(color, colors.stage, 0.3), width: 0.8 });
    }
    points.forEach((p, i) => view.dot(p, 2.2, i < half ? colors.s1 : colors.s2, { ring: false, lift: 2 }));
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      time += FRAME;
      if (time > 6) restart();
      if (time > 0.4 && time < 4.5) lab.step(FRAME * SLOW, steps);
      draw();
      numbers.set({ now: `${lab.speed().toFixed(2)} m/s` });
    },
  };
}
