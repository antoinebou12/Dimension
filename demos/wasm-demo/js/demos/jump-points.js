// Runs over a map of squares, from one jump point to the next.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { groups } from "../flat.js";
import { HEIGHT, MAPS, WIDTH, drawMap, middle } from "../grid-map.js";
import { fitMap } from "../angle-map.js";
import { editable } from "../map-editor.js";

const PLACES = ["trap", "rocks", "walls", "open"].map((id) => [id, MAPS[id][0]]);
const cellOf = ([x, y]) => y * WIDTH + x;

export function mount(root, { jumpSearch }) {
  const kind = choice(root, "Search", [["jumps", "Jump points"], ["steps", "A* with single steps"]], "jumps", () => {
    steps.restart();
    search();
  });
  const canvas = stage(root, "A map with a start and a goal. Drag both, or paint walls. With the keyboard, move the goal with the arrow keys.", "tall");
  const steps = player(root, { label: "Place", interval: 0.35, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { places: "Places from the list", other: "The other search needs", cost: "Cost of the way" });
  const bar = controls(root);
  const place = bar.select("Map", PLACES, "trap", () => load());
  const brush = bar.select("Paint", [["wall", "Walls"], ["free", "Free ground"]], "wall");
  legend(root, [["good", "Start"], ["bad", "Goal"], ["s1", "Place from the list"], ["s3", "Runs, with a dot at a jump point"], ["s2", "The way"]]);
  const view = new View(canvas, { flat: true });
  let walls = [];
  let [stops, runs, path] = [[], [], []];
  let dirty = true;

  const board = {
    width: WIDTH,
    height: HEIGHT,
    ends: [[3, 8], [26, 8]],
    layout: () => fitMap(view, [WIDTH, HEIGHT], 4),
    free: (cell) => !walls[cellOf(cell)],
    paint(x, y) {
      if (board.ends.every((end) => cellOf(end) !== cellOf([x, y]))) walls[cellOf([x, y])] = brush.value === "wall";
    },
    changed() {
      search();
      steps.go(stops.length);
    },
  };
  editable(canvas, board);

  function load() {
    walls = [...MAPS[place.value][1].replaceAll("\n", "")].map((letter) => letter === "#");
    board.ends = [[3, 8], [26, 8]];
    steps.restart();
    search();
  }

  function search() {
    const picture = Array.from({ length: HEIGHT }, (_, y) => walls.slice(y * WIDTH, (y + 1) * WIDTH).map((wall) => (wall ? "#" : ".")).join("")).join("\n");
    const [now, other] = [kind.value === "jumps", kind.value !== "jumps"].map((jumps) => {
      const found = jumpSearch(picture, ...board.ends.map(cellOf), jumps);
      const all = { stops: groups(found.stops(), 2), runs: groups(found.runs(), 3), path: Array.from(found.path()), cost: found.cost };
      found.free();
      return all;
    });
    ({ stops, runs, path } = now);
    steps.setMax(stops.length);
    numbers.set({ places: stops.length, other: other.stops.length, cost: path.length ? digits(now.cost, 4) : "no way" });
    dirty = true;
  }

  function describe() {
    if (!steps.step) return "Press Play.";
    if (steps.step < stops.length) {
      if (kind.value === "steps") return "A* puts all free neighbors into the list, one square at a time.";
      const from = steps.step > 1 ? stops[steps.step - 2][1] : 0;
      const now = runs.slice(from, stops[steps.step - 1][1]);
      const found = now.filter(([, , jump]) => jump).length;
      return `From here, the search runs in ${now.length} direction${now.length === 1 ? "" : "s"} without using the list. ${found ? `${found} of them end${found === 1 ? "s" : ""} at a jump point, next to a corner of a wall.` : "All of them end at a wall, so nothing new gets into the list."}`;
    }
    if (!path.length) return "The list is empty. There is no way to the goal.";
    return kind.value === "jumps" ? "Both searches find a way of the same length. But this one jumped over all places at which nothing had to be decided." : "A* put almost every place around it into the list, even on open ground.";
  }

  function draw() {
    const { step } = steps;
    const c = view.context;
    const board_ = board.layout();
    const at = (cell) => middle(cell).map((k, i) => [board_.x, board_.y][i] + k * board_.side);
    const done = step >= stops.length;
    view.clear();
    drawMap(c, board_, {
      costs: walls.map((wall) => (wall ? Infinity : 1)),
      visits: kind.value === "steps" ? stops.map(([cell]) => cell) : [],
      shown: kind.value === "steps" ? step : 0,
      path: done ? path : null,
      start: cellOf(board.ends[0]),
      goal: cellOf(board.ends[1]),
    });
    if (kind.value === "jumps") {
      const [until, before] = [step ? stops[step - 1][1] : 0, step > 1 ? stops[step - 2][1] : 0];
      runs.slice(0, until).forEach(([from, to, jump], i) => {
        const fresh = i >= before && !done;
        c.beginPath();
        c.moveTo(...at(from));
        c.lineTo(...at(to));
        c.strokeStyle = fresh ? colors.s3 : fade(colors.s3, done ? 0.35 : 0.5);
        c.lineWidth = fresh ? 3 : 1.5;
        c.stroke();
        if (!jump) return;
        c.beginPath();
        c.arc(...at(to), 0.2 * board_.side, 0, 7);
        c.fillStyle = colors.s3;
        c.fill();
      });
      stops.slice(0, step).forEach(([cell], i) => {
        const [x, y] = at(cell);
        const half = 0.34 * board_.side;
        c.fillStyle = i === step - 1 && !done ? colors.s1 : mix(colors.stage, colors.s1, 0.7);
        c.fillRect(x - half, y - half, 2 * half, 2 * half);
      });
      // The way and both ends have to stay on top.
      if (done) drawPath(c, board_, at);
    }
    say(describe());
  }

  function drawPath(c, { side }, at) {
    for (const [color, width] of [[colors.stage, 0.42], [colors.s2, 0.24]]) {
      c.beginPath();
      path.forEach((cell, i) => (i ? c.lineTo(...at(cell)) : c.moveTo(...at(cell))));
      c.lineJoin = c.lineCap = "round";
      c.strokeStyle = color;
      c.lineWidth = Math.max(3, width * side);
      c.stroke();
    }
    for (const [end, color] of [[board.ends[0], colors.good], [board.ends[1], colors.bad]]) {
      c.beginPath();
      c.arc(...at(cellOf(end)), 0.42 * side, 0, 7);
      c.fillStyle = color;
      c.fill();
    }
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(kind.value === "steps" ? 14 * dt : dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
