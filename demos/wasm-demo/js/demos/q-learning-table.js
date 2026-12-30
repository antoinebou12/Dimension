// The world and the table next to each other. The robot reads one row and follows the largest number.

import { View, colors, fade } from "../view.js";
import { pointer } from "../flat.js";
import { Glide, SMALL, WAYS, WAY_NAMES, beside, bestWays, drawAgent, drawCells, drawFour, drawReward, drawWay, groundOf, layout, namesOf, rowOf, signed, valueTable } from "../reward-map.js";
import { caption, choice, controls, h, stage } from "../ui.js";

const { picture, columns, rows, start } = SMALL;
/** Learning rate, discount and share of random steps of the robot that fills the table. */
const SETTINGS = [0.5, 0.9, 0.3];
const PAUSE = 0.45;

export function mount(root, { RewardWalk }) {
  const shown = choice(root, "Practice of the robot", [["0", "Before the first step"], ["10", "After 10 episodes"], ["1000", "After 1,000 episodes"]], "1000", () => learn());
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const canvas = stage(left, "The world with a goal, a pit and a wall. The cell of the robot shows its four numbers. Choose a cell with a click or with the arrow keys", "q-map");
  canvas.tabIndex = 0;
  const view = new View(canvas, { flat: true });
  const cells = groundOf(picture);
  const names = namesOf(cells);
  const table = valueTable(side, names, { onPick: (cell) => put(cell) });
  const say = caption(root);
  const bar = controls(root);
  bar.button("Follow the largest numbers", () => {
    if (place < 0) put(start);
    walking = true;
    wait = 0;
  });
  bar.button("Back to the start", () => put(start));

  const robot = new Glide(start, 0.3);
  let world = null;
  let values = [];
  let place = start;
  let reward = 0;
  let walking = false;
  let wait = 0;
  let dirty = true;

  function learn() {
    world?.free();
    world = new RewardWalk(picture, 3);
    world.practice(Number(shown.value), ...SETTINGS, 0);
    values = Array.from(world.values());
    put(start);
  }

  function put(cell) {
    if (cell === null || !names[cell]) return;
    place = cell;
    walking = false;
    robot.jump(cell);
    dirty = true;
  }

  /** The way that the table shows from here, and whether it ends at a prize. */
  function wayFrom(cell) {
    world.setStart(cell);
    const way = Array.from(world.bestWay(Float64Array.from(values)));
    return [way.slice(0, -1), way.at(-1) === 1];
  }

  function follow() {
    const [way, arrives] = wayFrom(place);
    const best = bestWays(rowOf(values, place));
    if (!best.length || (way.length === 1 && !arrives)) {
      walking = false;
      return;
    }
    const next = way[1] ?? beside(place, best[0], columns);
    robot.go(next, WAYS.findIndex((_, way) => beside(place, way, columns) === next));
    place = way.length > 1 ? next : -1;
    if (place < 0) {
      reward = cells[next] === "G" ? 1 : -1;
      walking = false;
    }
    wait = PAUSE;
  }

  canvas.addEventListener("pointerdown", (e) => put(layout(view, columns, rows).cellAt(...pointer(view, e))));
  canvas.addEventListener("keydown", (e) => {
    const way = ["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft"].indexOf(e.key);
    if (way < 0) return;
    e.preventDefault();
    const [x, y] = [(Math.max(place, 0) % columns) + WAYS[way][0], Math.floor(Math.max(place, 0) / columns) + WAYS[way][1]];
    if (x >= 0 && x < columns && y >= 0 && y < rows) put(y * columns + x);
  });

  function sentence() {
    if (place < 0) return reward > 0 ? "The goal. In each cell, one look into the table was enough." : "The pit. The table still says something wrong about this way.";
    const row = rowOf(values, place);
    const best = bestWays(row);
    const name = `Cell ${names[place]}`;
    if (!best.length) return `${name}: all four numbers are ${signed(row[0])}. The robot has no idea where to go, so every direction is as good as another.`;
    const ways = best.map((way) => WAY_NAMES[way]).join(" and ");
    const bad = row.findIndex((value) => value < -0.05);
    const warning = bad < 0 ? "" : ` For ${WAY_NAMES[bad]}, it expects ${signed(row[bad])}: there is the pit.`;
    return best.length > 1 ? `${name}: ${ways} have the same number, ${signed(row[best[0]])}. Both are equally good.${warning}`
      : `${name}: the largest number is ${signed(row[best[0]])}, for ${ways}. So the robot goes ${ways}.${warning}`;
  }

  function draw() {
    const at = layout(view, columns, rows);
    const c = view.context;
    view.clear();
    const still = place >= 0 && robot.t >= 1;
    drawCells(c, at, cells, values, {
      names, numbers: false, here: still ? place : undefined,
      under() {
        if (!still) return;
        const [way, arrives] = wayFrom(place);
        const last = way.at(-1);
        if (arrives) way.push(beside(last, bestWays(rowOf(values, last))[0], columns));
        drawWay(c, at, cells, way, fade(colors.s1, 0.55), Math.max(5, 0.09 * at.side));
      },
    });
    const middle = robot.middle(at);
    drawAgent(c, middle, 0.56 * at.side, { way: robot.way });
    if (still) {
      const row = rowOf(values, place);
      drawFour(c, at, place, row, Object.fromEntries(bestWays(row).map((way) => [way, colors.s1])));
    }
    if (place < 0 && robot.t >= 1) drawReward(c, [middle[0], middle[1] - 0.32 * at.side], reward, Math.min(18, 0.18 * at.side));
    table.set(values, place);
    say(sentence());
  }

  learn();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (robot.tick(dt)) dirty = true;
      else if (walking && (wait -= dt) < 0) {
        follow();
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
