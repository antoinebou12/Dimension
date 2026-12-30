// One repair of D* Lite on a small map, square by square, with the numbers that it remembers.

import { colors, mix } from "../../demos/js/view.js";
import { caption, choice, legend, player } from "../../demos/js/ui.js";
import { Tiles } from "./tiles.js";

const [WIDTH, HEIGHT] = [9, 5];
const cell = (x, y) => y * WIDTH + x;
const [ROBOT, GOAL] = [cell(1, 2), cell(7, 2)];
const [SHORTER, LONGER] = [0, 1];
/** The last wall is new. */
const NEW = cell(4, 3);
const WALLS = [cell(4, 1), cell(4, 2), NEW];

export function mount(root, lib) {
  const what = choice(root, "What to show", [["repair", "Repair after a new wall"], ["first", "First search"]], "repair", () => {
    play.restart();
    search();
  });
  const tiles = new Tiles(root, "A few squares, each with its distance to the goal. Click on a square to build a wall or to take one away.", {
    width: WIDTH, height: HEIGHT, className: "repair-stage", solid: false, tall: 1, yaw: 0.22, pitch: 1.12,
  });
  legend(root, [["s2", "In the queue: both numbers differ"], ["s3", "Taken out in this step"], ["s1", "Both numbers agree"]]);
  const say = caption(root);
  const play = player(root, { label: "Square", interval: 1.5, onChange: () => explain() });
  const walls = new Set(WALLS);
  let change = NEW;
  let steps = [];
  let path = [];

  function search() {
    const first = what.value === "first";
    const plan = new lib.WasmRobotPlan(WIDTH, HEIGHT, ROBOT, GOAL);
    // Before the change, the map is as it was without the last click.
    const before = new Set(walls);
    if (!first) before.has(change) ? before.delete(change) : before.add(change);
    for (const square of first ? walls : before) plan.wall(square, true);
    const at = (run, i) => ({ g: Array.from(run.distances(i)), rhs: Array.from(run.promises(i)), waiting: Array.from(run.waiting(i)) });
    let last;
    if (first) {
      const nothing = Array.from({ length: WIDTH * HEIGHT }, () => Infinity);
      last = { g: nothing, rhs: nothing.map((v, i) => (i === GOAL ? 0 : v)), waiting: [GOAL], walls: new Set(walls) };
    } else {
      const done = plan.repair();
      last = { ...at(done, done.nodes().length - 1), walls: before };
      done.free();
      plan.wall(change, walls.has(change));
    }
    const run = plan.repair();
    const [nodes, kinds] = [run.nodes(), run.kinds()];
    steps = [{ ...last, node: null }, ...Array.from(nodes, (node, i) => ({ ...at(run, i), node, kind: kinds[i], walls: new Set(walls) }))];
    run.free();
    path = Array.from(plan.path());
    plan.free();
    play.setMax(steps.length - 1);
    explain();
  }

  const show = (v) => (Number.isFinite(v) ? String(v) : "∞");

  function explain() {
    if (!steps.length) return;
    const { node, kind, g, rhs, waiting, walls: solid } = steps[play.step];
    // Without a number, a square is as high as the highest one.
    const top = Math.max(1, ...steps.flatMap((step) => step.g.filter(Number.isFinite))) + 1;
    const heights = g.map((v) => (0.6 * Math.min(v, top)) / top);
    tiles.grow(heights, (i) => solid.has(i));
    const last = play.step === steps.length - 1;
    const end = last ? ` The robot's square is right now, so the search stops: ${path.length ? `${path.length - 1} steps.` : "there is no way."}` : "";
    if (node === null) {
      if (what.value === "first") return say("Only the flag knows its number: 0 steps. The search starts there and goes toward the robot.");
      const text = walls.has(change) ? "The robot sees a new wall." : "A wall is gone.";
      return say(steps.length > 1 ? `The old plan is still in every square. ${text} Press Next.` : `${text} No square on the way of the robot depends on it, so there is nothing to repair.`);
    }
    if (kind === SHORTER) return say(`The neighbors promise ${show(g[node])}, so this square takes it, and tells its own neighbors.${end}`);
    if (kind === LONGER) {
      const old = steps[play.step - 1].g[node];
      return say(`This square said ${show(old)}, but its neighbors do not promise that any more. It forgets the number, and all who relied on it look for another way.${end}`);
    }
    say(`This square goes back into the queue.${waiting.length ? "" : end}`);
  }

  function draw() {
    const { view } = tiles;
    view.clear();
    const { node, g, rhs, waiting, walls: solid } = steps[play.step];
    const queue = new Set(waiting);
    const top = Math.max(1, ...g.filter(Number.isFinite));
    const wall = mix(colors.ink, colors.stage, view.flat ? 0.12 : 0.3);
    tiles.draw((i) => {
      if (solid.has(i)) return wall;
      if (i === node) return mix(colors.stage, colors.s3, 0.5);
      if (queue.has(i)) return mix(colors.stage, colors.s2, 0.5);
      return Number.isFinite(g[i]) ? mix(colors.stage, colors.s1, 0.42 - 0.32 * (g[i] / top)) : mix(colors.stage, colors.ink, 0.05);
    });
    if (play.step === steps.length - 1) tiles.way(path, colors.s3, 0.07 * tiles.side, { lift: 1 });
    for (let i = 0; i < g.length; i++) {
      if (solid.has(i) || i === ROBOT || i === GOAL) continue;
      const open = g[i] !== rhs[i];
      if (!open && !Number.isFinite(g[i])) continue;
      tiles.number(i, show(g[i]), colors.ink, { size: open ? 0.3 : 0.4, dy: open ? 0.2 : 0 });
      if (open) tiles.number(i, `→ ${show(rhs[i])}`, colors.ink, { size: 0.3, dy: -0.2 });
    }
    tiles.flag(GOAL, colors.s3);
    tiles.ball(ROBOT, colors.ink, { size: 0.3 });
    const far = rhs[ROBOT];
    const [x, y] = tiles.top(ROBOT);
    const r = 0.3 * tiles.side;
    view.push(30, (c) => {
      c.font = `700 ${Math.round(0.9 * r)}px system-ui, sans-serif`;
      c.textAlign = "center";
      c.fillStyle = colors.stage;
      c.fillText(show(far), x, (view.flat ? y : y - 0.75 * r) + 0.32 * r);
    });
    view.flush();
  }

  tiles.edit({
    ends: () => [ROBOT, GOAL],
    filled: (square) => walls.has(square),
    paint(square, on) {
      if (on) walls.add(square);
      else walls.delete(square);
      change = square;
    },
    changed() {
      what.value = "repair";
      play.restart();
      search();
    },
  });

  search();
  return {
    redraw: draw,
    frame(dt) {
      play.tick(dt);
      tiles.tick(dt);
      if (tiles.view.dirty) draw();
      tiles.view.dirty = false;
    },
  };
}
