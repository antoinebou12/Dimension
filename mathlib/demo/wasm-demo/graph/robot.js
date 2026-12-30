// A robot that walks with D* Lite, finds walls that are not on its map, and repairs its plan.

import { colors, mix } from "../../demos/js/view.js";
import { lineChart } from "../../demos/js/chart.js";
import { caption, controls, h, legend, player, readouts } from "../../demos/js/ui.js";
import { Tiles } from "./tiles.js";

const [WIDTH, HEIGHT] = [22, 13];
const [FREE, KNOWN, HIDDEN] = [0, 1, 2];
const cell = (x, y) => y * WIDTH + x;
const paint = (what) => Uint8Array.from({ length: WIDTH * HEIGHT }, (_, i) => what(i % WIDTH, Math.floor(i / WIDTH)));
/** Name, walls, start and goal. */
const MAPS = {
  rooms: ["Rooms", paint((x, y) => ((x === 5 && y !== 2) || (x === 10 && y !== 10) || (x === 15 && y !== 3) ? HIDDEN : FREE)), cell(2, 6), cell(19, 6)],
  trap: ["A trap", paint((x, y) => ((x === 15 && y > 1 && y < 11) || ((y === 2 || y === 10) && x > 8 && x < 16) ? HIDDEN : FREE)), cell(2, 6), cell(19, 6)],
  rocks: ["Rocks", paint((x, y) => (Math.abs(Math.sin(127.1 * (x + 31) + 311.7 * y) * 43758.5453) % 1 < 0.27 && !(y === 6 && (x < 4 || x > 17)) ? HIDDEN : FREE)), cell(2, 6), cell(19, 6)],
  door: ["A closed door", paint((x, y) => (x !== 13 ? FREE : y === 5 || y === 6 ? HIDDEN : y === 11 ? FREE : KNOWN)), cell(2, 5), cell(19, 5)],
  empty: ["Empty", paint(() => FREE), cell(2, 6), cell(19, 6)],
};

export function mount(root, lib) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const tiles = new Tiles(left, "Squares with a robot, its plan, and walls that it does not know. Paint walls, and drag the robot and the flag.", { width: WIDTH, height: HEIGHT });
  legend(left, [["s3", "The plan"], ["s2", "Looked at in this step"], ["s1", "Distance is known, stronger is nearer"], ["ink", "Wall"]]);
  const say = caption(left);
  const play = player(left, { label: "Step", interval: 0.34, onChange: () => explain() });
  const chart = lineChart(side, { title: "Squares looked at, all steps together", x: "Steps", y: "Squares", height: 230 });
  const out = readouts(side, { repair: "Repaired", again: "New search each time" });
  const row = controls(root);
  const which = row.select("Map", Object.entries(MAPS).map(([id, [name]]) => [id, name]), "rooms", () => load());
  const brush = row.select("Paint", [[String(HIDDEN), "Walls that are not on the map"], [String(KNOWN), "Walls on the map"]], String(HIDDEN));
  const sight = row.slider("The robot sees", { min: 1, max: 5, value: 1, format: (n) => `${n} ${n === 1 ? "square" : "squares"} far` }, () => simulate());

  let walls = null;
  let [start, goal] = [0, 0];
  let frames = [];
  let moves = 1;
  let shown = 0;

  function load() {
    const [, picture, from, to] = MAPS[which.value];
    walls = picture.slice();
    [start, goal] = [from, to];
    play.restart();
    simulate();
  }

  /** The whole walk. The plan comes from Rust, and here the robot only looks around and takes the next step. */
  function simulate() {
    const plan = new lib.WasmRobotPlan(WIDTH, HEIGHT, start, goal);
    const known = Uint8Array.from(walls, (wall) => Number(wall === KNOWN));
    known.forEach((wall, square) => wall && plan.wall(square, true));
    frames = [];
    let robot = start;
    let [repaired, again] = [0, 0];
    for (let i = 0; i < 400; i++) {
      const found = [];
      walls.forEach((wall, square) => {
        const [dx, dy] = [(square % WIDTH) - (robot % WIDTH), Math.floor(square / WIDTH) - Math.floor(robot / WIDTH)];
        if (wall !== HIDDEN || known[square] || Math.max(Math.abs(dx), Math.abs(dy)) > sight.value) return;
        plan.wall(square, true);
        known[square] = 1;
        found.push(square);
      });
      const repair = plan.repair();
      const looked = Array.from(repair.nodes());
      repair.free();
      const fresh = found.length || !i ? plan.newSearch() : 0;
      repaired += looked.length;
      again += fresh;
      const path = Array.from(plan.path());
      frames.push({ robot, found, looked, fresh, repaired, again, path, known: known.slice(), far: Array.from(plan.distances()) });
      if (path.length < 2) break;
      robot = path[1];
      plan.walk(robot);
    }
    plan.free();
    play.setMax(frames.length - 1);
    explain();
  }

  /** Steps to the goal without any walls. It is the height of the squares that nobody looked at. */
  const straight = (square) => Math.abs((square % WIDTH) - (goal % WIDTH)) + Math.abs(Math.floor(square / WIDTH) - Math.floor(goal / WIDTH));
  const highest = () => Math.max(WIDTH, ...frames.flatMap((f) => f.far.filter(Number.isFinite)));

  function explain() {
    if (!frames.length) return;
    const now = play.step;
    const frame = frames[now];
    moves = now === shown + 1 ? 0 : 1;
    shown = now;
    const top = highest();
    tiles.grow(frame.far.map((far, i) => (0.9 * (Number.isFinite(far) ? far : straight(i))) / top), (i) => frame.known[i] > 0);
    chart.update({ marker: now, series: [
      { name: "Repaired", color: "s2", points: frames.map((f, i) => [i, f.repaired]) },
      { name: "New search", quiet: true, points: frames.map((f, i) => [i, f.again]) },
    ] });
    out.set({ repair: frame.repaired, again: frame.again });
    const { robot, found, looked, fresh, path } = frame;
    const steps = path.length - 1;
    if (robot === goal) return say(`The robot has arrived. All repairs together looked at ${frame.repaired} squares, and a new search after each new wall would have looked at ${frame.again}.`);
    if (!path.length) return say("There is no way to the goal any more. The repair had to look at all squares that the robot can reach.");
    if (!now) return say(`The first plan is a search from the flag to the robot. It looks at ${looked.length} squares and finds ${steps} steps. The striped walls are not on the map, so the plan goes straight through them.`);
    if (!found.length) return say(`Nothing new. The robot follows its plan, ${steps} steps to go.`);
    const walls = found.length === 1 ? "a new wall" : `${found.length} new walls`;
    if (!looked.length) return say(`The robot sees ${walls}. The best way does not change, so there is nothing to repair.`);
    say(`The robot sees ${walls}. The repair looks at ${looked.length} squares, and a new search would look at ${fresh}. Now it is ${steps} steps to the goal.`);
  }

  function draw() {
    const { view } = tiles;
    view.clear();
    const frame = frames[play.step];
    const top = highest();
    const looked = new Set(frame.looked);
    const ground = mix(colors.stage, colors.ink, 0.07);
    const wall = mix(colors.ink, colors.stage, view.flat ? 0.12 : 0.3);
    tiles.draw((i) => {
      if (frame.known[i]) return wall;
      const far = frame.far[i];
      if (looked.has(i)) return mix(colors.stage, colors.s2, 0.72);
      if (!Number.isFinite(far)) return ground;
      return mix(colors.stage, colors.s1, 0.66 - 0.52 * (far / top));
    });
    walls.forEach((kind, i) => kind === HIDDEN && !frame.known[i] && tiles.ghost(i, colors["ink-2"]));
    const small = Math.max(3, 0.17 * tiles.side);
    tiles.way(frames.slice(0, play.step + 1).map((f) => f.robot), colors["ink-2"], 0.7 * small, { lift: 1, dash: [1, 1.6 * small], edge: false });
    tiles.way(frame.path, colors.s3, small, { lift: 2 });
    tiles.flag(goal, colors.s3);
    const before = frames[Math.max(0, play.step - 1)].robot;
    const [a, b] = [tiles.top(before), tiles.top(frame.robot)];
    tiles.ball(frame.robot, colors.ink, { at: a.map((v, k) => v + (b[k] - v) * moves) });
    view.flush();
  }

  tiles.edit({
    ends: () => [start, goal],
    moved: (end, square) => {
      if (end) goal = square;
      else start = square;
      play.go(0);
      simulate();
    },
    filled: (square) => walls[square] > 0,
    paint: (square, on) => (walls[square] = on ? Number(brush.value) : FREE),
    changed: () => {
      play.go(0);
      simulate();
    },
  });

  load();
  return {
    redraw: draw,
    frame(dt) {
      play.tick(dt);
      tiles.tick(dt);
      if (moves < 1) {
        moves = Math.min(1, moves + dt / 0.25);
        tiles.view.dirty = true;
      }
      if (tiles.view.dirty) draw();
      tiles.view.dirty = false;
    },
  };
}
