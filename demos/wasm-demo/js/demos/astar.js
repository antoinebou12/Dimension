// A search on a map that the reader draws, place by place.

import { View } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { HEIGHT, MAPS, WIDTH, drawMap, middle } from "../grid-map.js";

/** Weights of the way so far and of the guess. */
export const RULES = { star: ["A*", 1, 1], dijkstra: ["Dijkstra", 1, 0], greedy: ["Only the guess", 0, 1], double: ["Guess counts double", 1, 2] };
const BRUSHES = { wall: Infinity, mud: 5, free: 1 };

export function mount(root, { AstarMap }) {
  const rule = choice(root, "Rule", Object.entries(RULES).map(([id, [name]]) => [id, name]), "star", () => {
    steps.restart();
    search();
  });
  const canvas = stage(root, "A map with a start and a goal. Drag both, or paint walls. With the keyboard, move the goal with the arrow keys.", "tall");
  canvas.tabIndex = 0;
  canvas.style.touchAction = "none";
  canvas.style.cursor = "crosshair";
  const steps = player(root, { label: "Place", interval: 0.02, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { looked: "Places looked at", cost: "Cost of the way", length: "Steps" });
  const bar = controls(root);
  const place = bar.select("Map", Object.entries(MAPS).map(([id, [name]]) => [id, name]), "trap", () => load());
  const brush = bar.select("Paint", [["wall", "Walls"], ["mud", "Mud, cost 5"], ["free", "Free ground"]], "wall");
  const diagonals = bar.toggle("Diagonal steps", false, () => search());
  legend(root, [["good", "Start"], ["bad", "Goal"], ["s1", "Looked at, the last ones are darker"], ["s2", "The way"]]);
  const view = new View(canvas, { flat: true });
  let map = null;
  let [start, goal] = [0, 0];
  let visits = [];
  let path = [];
  let cost = 0;
  let hover = null;
  let held = null;
  let dirty = true;

  function load() {
    map?.free();
    const [, picture, from, to] = MAPS[place.value];
    map = new AstarMap(picture);
    [start, goal] = [from, to];
    steps.restart();
    search();
  }

  function search() {
    const [, walked, guessed] = RULES[rule.value];
    map.search(start, goal, walked, guessed, diagonals.checked ? "diagonals" : "streets", diagonals.checked);
    const flat = map.visits();
    visits = Array.from({ length: flat.length / 3 }, (_, i) => Array.from(flat.subarray(3 * i, 3 * i + 3)));
    path = Array.from(map.path());
    cost = map.cost;
    steps.setMax(visits.length);
    numbers.set({ looked: `${visits.length} of ${WIDTH * HEIGHT}`, cost: path.length ? digits(cost) : "no way", length: path.length ? path.length - 1 : "–" });
    dirty = true;
  }

  const layout = () => {
    const side = Math.min((view.width - 8) / WIDTH, (view.height - 8) / HEIGHT);
    return { side, x: (view.width - side * WIDTH) / 2, y: (view.height - side * HEIGHT) / 2 };
  };
  function cellUnder(e) {
    const box = canvas.getBoundingClientRect();
    const { side, x, y } = layout();
    const [column, row] = [Math.floor((e.clientX - box.left - x) / side), Math.floor((e.clientY - box.top - y) / side)];
    return column >= 0 && column < WIDTH && row >= 0 && row < HEIGHT ? row * WIDTH + column : null;
  }

  function touch(cell) {
    const free = Number.isFinite(map.costs()[cell]);
    if (held === "start" && free && cell !== goal) start = cell;
    else if (held === "goal" && free && cell !== start) goal = cell;
    else if (held === "paint" && cell !== start && cell !== goal) map.set(cell, BRUSHES[brush.value]);
    else return;
    search();
    steps.go(visits.length);
  }
  canvas.addEventListener("pointerdown", (e) => {
    const cell = cellUnder(e);
    if (cell === null) return;
    canvas.setPointerCapture(e.pointerId);
    held = cell === start ? "start" : cell === goal ? "goal" : "paint";
    touch(cell);
  });
  canvas.addEventListener("pointermove", (e) => {
    const cell = cellUnder(e);
    if (cell === hover) return;
    hover = cell;
    dirty = true;
    if (held && cell !== null) touch(cell);
  });
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => (held = null));
  canvas.addEventListener("pointerleave", () => {
    hover = null;
    dirty = true;
  });
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!by) return;
    e.preventDefault();
    const [x, y] = middle(goal).map((k, i) => Math.floor(k) + by[i]);
    if (x < 0 || x >= WIDTH || y < 0 || y >= HEIGHT) return;
    held = "goal";
    touch(y * WIDTH + x);
    held = null;
  });

  function describe() {
    const seen = visits.slice(0, steps.step);
    const one = hover === null ? null : seen.find(([cell]) => cell === hover);
    if (one) return `Way so far ${digits(one[1])}, guess for the rest ${digits(one[2])}, together ${digits(one[1] + one[2])}.`;
    if (steps.step < visits.length) return seen.length ? `Now the search looks at a place with a way of ${digits(seen.at(-1)[1])} behind it and a guess of ${digits(seen.at(-1)[2])}.` : "Press Play.";
    if (!path.length) return "The search looked at every place that it can reach. There is no way to the goal.";
    return `Found after ${visits.length} places. ${{
      star: "No other way is shorter.",
      dijkstra: "No other way is shorter, but the search went in all directions.",
      greedy: "That was quick, but nobody promises that this way is the shortest.",
      double: "This way costs at most twice as much as the shortest one.",
    }[rule.value]}`;
  }

  function draw() {
    const done = steps.step >= visits.length;
    view.clear();
    drawMap(view.context, layout(), { costs: map.costs(), visits: visits.map(([cell]) => cell), shown: steps.step, path: done ? path : null, start, goal });
    say(describe());
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
