// A maze is the cheapest net of a grid whose links have random costs.

import { colors, fade, mix } from "../view.js";
import { caption, choice, controls, legend, player } from "../ui.js";
import { groups, sheet } from "../flat.js";

/** Links that open in one step. */
const CHUNK = 4;

export function mount(root, { Maze }) {
  const method = choice(root, "Method", [["kruskal", "Kruskal"], ["prim", "Prim"]], "prim", () => {
    steps.restart();
    build();
  });
  const view = sheet(root, "A maze that grows until all cells are connected", "tall");
  const steps = player(root, { label: "Step", interval: 0.03, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const size = bar.slider("Rows", { min: 6, max: 30, value: 16 }, () => build());
  const way = bar.toggle("Show the way", false, () => (dirty = true));
  bar.button("Another maze", () => {
    seed += 1;
    steps.restart();
    build();
  });
  legend(root, [["good", "Way in"], ["bad", "Way out"], ["s2", "The only way"]]);
  let seed = 1;
  let [width, height] = [0, 0];
  let [links, path] = [[], []];
  let dirty = true;

  function build() {
    height = size.value;
    width = Math.max(6, Math.round((height * (view.width - 12)) / (view.height - 12)));
    const maze = new Maze(width, height, seed, method.value);
    links = groups(maze.links(), 2);
    path = Array.from(maze.solve());
    maze.free();
    steps.setMax(Math.ceil(links.length / CHUNK));
    dirty = true;
  }

  function draw() {
    const c = view.context;
    const side = Math.min((view.width - 8) / width, (view.height - 8) / height);
    const [left, top] = [(view.width - side * width) / 2, (view.height - side * height) / 2];
    const at = (cell) => [left + ((cell % width) + 0.5) * side, top + (Math.floor(cell / width) + 0.5) * side];
    const done = steps.step * CHUNK >= links.length;
    view.clear();
    c.fillStyle = colors.ink;
    c.fillRect(left, top, side * width, side * height);
    const half = 0.4 * side;
    links.slice(0, steps.step * CHUNK).forEach(([a, b], i) => {
      const fresh = !done && i >= (steps.step - 6) * CHUNK;
      c.fillStyle = fresh ? mix(colors.stage, colors.s1, 0.55) : colors.stage;
      const [[x0, y0], [x1, y1]] = [at(a), at(b)];
      c.fillRect(Math.min(x0, x1) - half, Math.min(y0, y1) - half, Math.abs(x1 - x0) + 2 * half, Math.abs(y1 - y0) + 2 * half);
    });
    if (done && way.checked) {
      c.beginPath();
      path.forEach((cell, i) => (i ? c.lineTo(...at(cell)) : c.moveTo(...at(cell))));
      c.lineJoin = c.lineCap = "round";
      c.strokeStyle = colors.s2;
      c.lineWidth = 0.32 * side;
      c.stroke();
    }
    for (const [cell, color] of [[0, colors.good], [width * height - 1, colors.bad]]) {
      c.beginPath();
      c.arc(...at(cell), 0.3 * side, 0, 7);
      c.fillStyle = color;
      c.fill();
    }
    c.strokeStyle = fade(colors.ink, 0.4);
    c.strokeRect(left, top, side * width, side * height);
    say(done
      ? `${width * height} cells and ${links.length} open walls, always one less. So there is exactly one way between any two cells.`
      : method.value === "prim" ? "With Prim, the maze grows from the middle. The cheapest wall at its edge is always the next one." : "With Kruskal, the cheapest wall anywhere is the next one, unless both sides are already connected. Small pieces grow together.");
  }

  build();
  let old = view.width;
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      // The number of columns depends on the width of the page.
      if (view.width !== old) {
        old = view.width;
        build();
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
