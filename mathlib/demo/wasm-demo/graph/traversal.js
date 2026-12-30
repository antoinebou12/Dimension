// BFS and DFS side by side on the same maze. In 3D, a square is as high as its way from the start is long.

import { colors, mix } from "../../demos/js/view.js";
import { caption, controls, h, legend, player, readouts } from "../../demos/js/ui.js";
import { Tiles } from "./tiles.js";

const [WIDTH, HEIGHT] = [17, 11];
const cell = (x, y) => y * WIDTH + x;
const paint = (what) => Uint8Array.from({ length: WIDTH * HEIGHT }, (_, i) => Number(what(i % WIDTH, Math.floor(i / WIDTH))));
const chance = (x, y) => Math.abs(Math.sin(127.1 * x + 311.7 * y) * 43758.5453) % 1;
/** Each pillar has one more wall, to the right or down, so nothing is closed off. */
const arm = (x, y) => (x % 2 ? x < WIDTH && y > 0 && y < HEIGHT - 1 && chance(x, y - 1) >= 0.5 : x > 0 && x < WIDTH - 1 && chance(x - 1, y) < 0.5);
const MAPS = {
  maze: ["Maze", paint((x, y) => (x % 2 && y % 2) || (x % 2 !== y % 2 && arm(x, y)))],
  rooms: ["Rooms", paint((x, y) => (x === 5 && y !== 2 && y !== 8) || (x === 11 && y !== 1 && y !== 7) || (y === 5 && x !== 2 && x !== 8 && x !== 14))],
  open: ["Open field", paint(() => false)],
};
/** Pixels for each entry of a list, and for what else is in the row. */
const [ENTRY, OTHER] = [35, 145];

export function mount(root, lib) {
  let [walls, start, goal] = [MAPS.maze[1].slice(), cell(0, 5), cell(16, 5)];
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const sides = [["BFS", "A queue: the oldest goes first", false], ["DFS", "A stack: the newest goes first", true]].map(([name, about, deep], i) => {
    const box = h("div");
    pair.append(box);
    box.append(h("h3", {}, name, h("small", {}, about)));
    return { name, deep, box, steps: [], end: 0, i };
  });
  for (const side of sides) {
    side.tiles = new Tiles(side.box, `${side.name}: squares with their way from the start. Paint walls, and drag the start and the flag.`, {
      width: WIDTH, height: HEIGHT, className: "pair-stage", leader: sides[0].tiles, tall: 1.5, pitch: 0.7, yaw: 0.35,
    });
    side.list = h("ol", { class: `waiting-list ${side.deep ? "stack" : "queue"}`, "aria-label": side.deep ? "Stack" : "Queue" });
    side.box.append(side.list);
    side.out = readouts(side.box, { seen: "Visited", way: "Way to the flag", longest: "Longest list" });
    side.tiles.edit({
      ends: () => [start, goal],
      moved(end, square) {
        if (end) goal = square;
        else start = square;
        search();
      },
      filled: (square) => walls[square] > 0,
      paint: (square, on) => (walls[square] = Number(on)),
      changed: () => search(),
    });
  }
  legend(root, [["s1", "Visited, stronger is farther"], ["s2", "Waiting in the list"], ["s3", "The way"], ["ink", "Wall"]]);
  const say = caption(root);
  const play = player(root, { label: "Square", interval: 0.12, onChange: () => explain() });
  const which = controls(root).select("Map", Object.entries(MAPS).map(([id, [name]]) => [id, name]), "maze", () => {
    walls = MAPS[which.value][1].slice();
    [start, goal] = [cell(0, 5), cell(16, 5)].map((square) => (walls[square] ? square + WIDTH : square));
    play.restart();
    search();
  });

  let last = 0;

  /** All steps of one search, with the length of the way for each entry of the list. */
  function run(deep, pairs) {
    const search = new lib.WasmTraversalSteps(WIDTH * HEIGHT, pairs, start, deep);
    const [nodes, parents] = [search.nodes(), search.parents()];
    const depth = new Array(WIDTH * HEIGHT).fill(-1);
    let list = [[start, 0]];
    const steps = Array.from(nodes, (node, i) => {
      depth[node] = parents[i] < 0 ? 0 : depth[parents[i]] + 1;
      const now = Array.from(search.waiting(i));
      // What is left of the old list keeps its numbers, and the rest is new.
      const old = deep ? list : list.slice(1);
      let same = 0;
      while (same < Math.min(old.length, now.length) && old[same][0] === now[same]) same++;
      // The top of a stack can be the same square again, from another neighbor.
      if (deep) same = Math.min(same, list.length - 1);
      list = now.map((square, k) => (k < same ? old[k] : [square, depth[node] + 1]));
      return { node, parent: parents[i], waiting: list };
    });
    search.free();
    const found = steps.findIndex(({ node }) => node === goal);
    return { steps, depth, found, end: found < 0 ? steps.length : found + 1 };
  }

  function search() {
    const pairs = [];
    for (let i = 0; i < walls.length; i++) {
      if (walls[i]) continue;
      if ((i + 1) % WIDTH && !walls[i + 1]) pairs.push(i, i + 1);
      if (i + WIDTH < walls.length && !walls[i + WIDTH]) pairs.push(i, i + WIDTH);
    }
    for (const side of sides) Object.assign(side, run(side.deep, new Uint32Array(pairs)));
    last = Math.max(...sides.map((side) => side.end));
    play.setMax(last);
    explain();
  }

  const at = (side) => Math.min(play.step, side.end);
  const visited = (side) => side.steps.slice(0, at(side));
  const wayTo = (side, square) => {
    const parents = new Map(side.steps.map(({ node, parent }) => [node, parent]));
    const way = [square];
    while (parents.get(way[0]) >= 0) way.unshift(parents.get(way[0]));
    return way;
  };

  function explain() {
    if (!sides[1].steps.length) return;
    const highest = Math.max(WIDTH, ...sides.flatMap((side) => side.steps.slice(0, side.end).map(({ node }) => side.depth[node])));
    for (const side of sides) {
      const now = visited(side);
      const done = new Set(now.map(({ node }) => node));
      side.done = done;
      side.waiting = new Set((now.at(-1)?.waiting ?? [[start, 0]]).map(([square]) => square).filter((square) => !done.has(square)));
      side.top = highest;
      side.tiles.grow(side.depth.map((far, square) => (done.has(square) ? (0.92 * far) / highest : 0)), (square) => walls[square] > 0);
      const entries = now.at(-1)?.waiting ?? [[start, 0]];
      const most = Math.max(3, Math.min(11, Math.floor((side.tiles.view.width - OTHER) / ENTRY)));
      const shown = side.deep ? entries.slice(-most) : entries.slice(0, most);
      const chips = shown.map(([square, far]) => h("li", { class: done.has(square) ? "old" : "", style: `--far: ${Math.round((100 * far) / highest)}%` }, String(far)));
      const rest = entries.length - shown.length;
      if (rest) chips.splice(side.deep ? 0 : chips.length, 0, h("li", { class: "rest" }, `+${rest}`));
      side.list.replaceChildren(...chips);
      const arrived = done.has(goal);
      side.out.set({
        seen: `${now.length} squares`,
        way: arrived ? `${side.depth[goal]} steps` : "–",
        longest: Math.max(1, ...now.map(({ waiting }) => waiting.length)),
      });
    }
    const [bfs, dfs] = sides;
    if (!play.step) return say("Both start with one square in the list. The numbers are the steps from the start.");
    if (bfs.found < 0) return say(play.step < last ? "Both visit every square that they can reach." : `There is no way to the flag. Both had to visit all ${bfs.end} squares to know that.`);
    const news = sides.map((side) => {
      const done = at(side) === side.end;
      if (done) return `${side.name} reached the flag after ${side.end} squares, with a way of ${side.depth[goal]} steps.`;
      const far = side.depth[side.steps[at(side) - 1].node];
      return side.deep ? `DFS took the newest square, ${far} steps away.` : `BFS took the oldest square, ${far} steps away.`;
    });
    const more = play.step === last && dfs.depth[goal] > bfs.depth[goal] ? ` That is ${dfs.depth[goal] - bfs.depth[goal]} more than needed.` : "";
    say(news.join(" ") + more);
  }

  function draw(side) {
    const { tiles, done, waiting, top } = side;
    const { view } = tiles;
    view.clear();
    const wall = mix(colors.ink, colors.stage, view.flat ? 0.12 : 0.3);
    const ground = mix(colors.stage, colors.ink, 0.06);
    tiles.draw((i) => {
      if (walls[i]) return wall;
      if (done.has(i)) return mix(colors.stage, colors.s1, 0.2 + 0.7 * (side.depth[i] / top));
      return waiting.has(i) ? mix(colors.stage, colors.s2, 0.75) : ground;
    });
    const now = side.steps[at(side) - 1];
    if (now) {
      const arrived = done.has(goal);
      tiles.way(wayTo(side, arrived ? goal : now.node), arrived ? colors.s3 : colors["ink-2"], Math.max(2, (arrived ? 0.2 : 0.1) * tiles.side), { lift: 2, edge: arrived });
    }
    tiles.flag(goal, colors.s3);
    tiles.ball(start, colors.ink, { size: 0.3 });
    if (now && now.node !== start && now.node !== goal) tiles.ball(now.node, colors.s2, { size: 0.26 });
    view.flush();
  }

  search();
  return {
    redraw: () => sides.forEach(draw),
    frame(dt) {
      play.tick(dt);
      for (const side of sides) {
        side.tiles.tick(dt);
        if (side.tiles.view.dirty) draw(side);
        side.tiles.view.dirty = false;
      }
    },
  };
}
