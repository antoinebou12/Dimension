// A way in any direction through a map that the reader draws, with the ellipses of the search.

import { View } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { HEIGHT, MAPS, WIDTH } from "../grid-map.js";
import { METHODS, drawWay, findWay, fitMap } from "../angle-map.js";
import { editable } from "../map-editor.js";

const PLACES = ["trap", "rocks", "walls", "open"].map((id) => [id, MAPS[id][0]]);

export function mount(root, { AngleMap }) {
  const method = choice(root, "Search", METHODS, "nested", () => {
    steps.restart();
    search();
  });
  const canvas = stage(root, "A map with a start and a goal. Drag both, or paint walls. With the keyboard, move the goal with the arrow keys.", "tall");
  const steps = player(root, { label: "Step", interval: 0.16, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { length: "Length of the way", extra: "Longer than the shortest", reads: "Checks of a square", spots: "Spots reached" });
  const bar = controls(root);
  const place = bar.select("Map", PLACES, "trap", () => load());
  const brush = bar.select("Paint", [["wall", "Walls"], ["free", "Free ground"]], "wall");
  legend(root, [["good", "Start"], ["bad", "Goal"], ["s3", "Ellipse in which the search looks"], ["s1", "Spots with a known way"], ["s2", "The way"]]);
  const view = new View(canvas, { flat: true });
  let map = null;
  let found = null;
  /** Checks of both searches with ellipses. */
  let work = { zeta: 0, nested: 0 };
  let dirty = true;

  const board = {
    width: WIDTH,
    height: HEIGHT,
    corners: true,
    ends: [[3, 9], [27, 8]],
    layout: () => fitMap(view, [WIDTH, HEIGHT]),
    free([x, y]) {
      const { walls } = found;
      return [[x - 1, y - 1], [x, y - 1], [x - 1, y], [x, y]].some(([a, b]) => a >= 0 && b >= 0 && a < WIDTH && b < HEIGHT && !walls[b * WIDTH + a]);
    },
    paint: (x, y) => map.set(x, y, brush.value === "wall"),
    changed() {
      search();
      steps.go(found.steps.length);
    },
  };
  editable(canvas, board);

  function load() {
    map?.free();
    map = new AngleMap(MAPS[place.value][1]);
    board.ends = [[3, 9], [27, 8]];
    steps.restart();
    search();
  }

  function search() {
    const [zeta, nested] = ["zeta", "nested"].map((name) => findWay(map, ...board.ends, name));
    work = { zeta: zeta.reads, nested: nested.reads };
    found = findWay(map, ...board.ends, method.value);
    steps.setMax(found.steps.length);
    const way = found.way.length > 0;
    numbers.set({
      length: way ? digits(found.length, 4) : "no way",
      extra: way ? `${(100 * Math.max(0, found.length / zeta.length - 1)).toFixed(1)}%` : "–",
      reads: found.reads,
      spots: found.steps.filter((step) => !step.look).length,
    });
    dirty = true;
  }

  function describe() {
    const { step } = steps;
    if (!step) return "Press Play.";
    if (step < found.steps.length) {
      const now = found.steps[step - 1];
      if (method.value === "grid") return "A* takes the next crossing and steps to its eight neighbors. The way can only turn by 45 degrees.";
      if (method.value === "theta") return "Theta* is like A*, but each spot tries to reach the one before the last in a straight line.";
      if (!now.look) return "The shortest way to this corner is known now.";
      return method.value === "zeta"
        ? `The ellipse has grown to a length of ${digits(now.look, 4)} and reached this corner. Now the search looks for all corners that it can see from here, but only inside of the ellipse.`
        : `The search looks around from here, but only inside of an ellipse from here to the goal. A way over any spot outside of it is longer than ${digits(now.look, 4)}, so it can wait.`;
    }
    if (!found.way.length) return "The search looked at everything that it can reach. There is no way to the goal.";
    return {
      grid: "This is the shortest way with eight directions. A person would walk straight.",
      theta: "This way looks right, but nobody promises that it is the shortest.",
      zeta: "No way is shorter, in any direction. It bends only at corners of walls.",
      nested: `No way is shorter, in any direction. The small ellipses needed ${work.nested} checks, and one large ellipse needs ${work.zeta}.`,
    }[method.value];
  }

  function draw() {
    view.clear();
    drawWay(view.context, board.layout(), found, { shown: steps.step });
    say(describe());
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(["grid", "theta"].includes(method.value) ? 8 * dt : dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
