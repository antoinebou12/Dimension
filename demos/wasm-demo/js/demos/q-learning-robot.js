// The reader is the robot: a dark world, four steps to choose from, and a reward after each one.

import { View, colors, mix } from "../view.js";
import { letters } from "../flat.js";
import { Glide, SMALL, WAYS, WAY_NAMES, WAY_SIGNS, arrow, beside, drawAgent, drawCells, drawReward, groundOf, layout, namesOf, signed } from "../reward-map.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const { picture, columns, rows, start } = SMALL;
/** Lines of the diary, and how long the robot stands at a prize. */
const [LINES, PAUSE] = [6, 0.9];
const EMPTY = new Array(4 * columns * rows).fill(0);

export function mount(root, { gridStep }) {
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const canvas = stage(left, "A dark world of twelve cells. Only the cells where the robot has been are lit. Move with the arrow keys", "q-map");
  canvas.tabIndex = 0;
  const view = new View(canvas, { flat: true });
  side.append(h("h3", {}, "All that the robot gets"));
  const body = h("tbody");
  side.append(h("table", { class: "rows q-diary" },
    h("thead", {}, h("tr", {}, ...["State", "Action", "Reward", "Next state"].map((name) => h("th", { scope: "col" }, name)))), body));
  const out = readouts(side, { goals: "Goals found", steps: "Steps to the last goal" });
  const say = caption(root);
  const bar = controls(root);
  WAY_NAMES.forEach((name, way) => bar.button(`${WAY_SIGNS[way]} ${name[0].toUpperCase()}${name.slice(1)}`, () => go(way)));
  const lit = bar.toggle("Turn on the light", false, () => (dirty = true));

  const cells = groundOf(picture);
  const names = namesOf(cells);
  const robot = new Glide(start);
  const seen = new Set([start]);
  let diary = [];
  let place = start;
  let steps = 0;
  let goals = 0;
  let ended = null;
  let wait = 0;
  let dirty = true;

  function restart() {
    place = start;
    steps = 0;
    ended = null;
    robot.jump(start);
    dirty = true;
  }

  function go(way) {
    if (ended !== null) restart();
    const [reward, next] = gridStep(picture, place, way);
    const target = beside(place, way, columns);
    steps++;
    // A wall lights up when the robot runs into it. The border has no cell.
    const inside = cells[target] && (WAYS[way][0] === 0 || Math.floor(target / columns) === Math.floor(place / columns));
    if (inside) seen.add(target);
    diary = [[place, way, reward, next], ...diary].slice(0, LINES);
    if (next < 0) {
      ended = reward;
      wait = PAUSE;
      robot.go(target, way);
      if (reward > 0) {
        goals++;
        out.set({ goals, steps });
      }
      say(reward < 0 ? "Reward −1. That was a pit, and you start again. But which of your steps was the mistake? Nobody tells you."
        : goals === 1 ? "Reward +1, the goal! You start again. Can you find it a second time?"
          : `Reward +1 after ${steps} steps. You remember which step is good in which cell. The robot needs such a memory, too.`);
    } else {
      robot.go(next, way);
      say(next === place ? `Reward 0, and you are still in cell ${names[place]}. Something is in the way.`
        : goals ? `Cell ${names[next]}, reward 0. Is this the right way?` : `Cell ${names[next]}, reward 0. Was that a good step? Nobody tells you.`);
      place = next;
    }
    write();
    dirty = true;
  }

  function write() {
    const lines = diary.map(([from, way, reward, next]) => h("tr", {},
      ...[`Cell ${names[from]}`, `${WAY_SIGNS[way]} ${WAY_NAMES[way]}`, reward > 0 ? "+1" : signed(reward, 0), next < 0 ? "The end" : `Cell ${names[next]}`].map((text) => h("td", {}, text))));
    while (lines.length < LINES) lines.push(h("tr", {}, ...Array.from({ length: 4 }, (_, i) => h("td", { class: "zero" }, i || lines.length ? "" : "Not a step yet"))));
    body.replaceChildren(...lines);
  }

  canvas.addEventListener("keydown", (e) => {
    const way = ["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft"].indexOf(e.key);
    if (way < 0) return;
    e.preventDefault();
    go(way);
  });

  function draw() {
    const at = layout(view, columns, rows);
    const c = view.context;
    view.clear();
    const visible = cells.map((_, cell) => lit.checked || seen.has(cell));
    drawCells(c, at, cells.map((letter, cell) => (visible[cell] ? letter : ".")), EMPTY, {
      names: names.map((name, cell) => (visible[cell] ? name : null)), numbers: false, arrows: false,
    });
    visible.forEach((known, cell) => {
      if (known) return;
      const [x, y] = at.corner(cell);
      c.fillStyle = mix(colors.stage, colors.ink, 0.16);
      c.fillRect(x + 1, y + 1, at.side - 2, at.side - 2);
      letters(c, "?", x + at.side / 2, y + at.side / 2, { size: 0.3 * at.side, color: colors.muted });
    });
    const middle = robot.middle(at);
    if (ended === null && robot.t >= 1)
      WAYS.forEach(([dx, dy], way) => arrow(c, [middle[0] + 0.36 * at.side * dx, middle[1] + 0.36 * at.side * dy], way, 0.07 * at.side, colors.s1, 3));
    drawAgent(c, middle, 0.8 * at.side, { way: robot.way });
    if (ended !== null) drawReward(c, [middle[0], middle[1] - 0.34 * at.side], ended, Math.min(18, 0.18 * at.side));
  }

  write();
  out.set({ goals, steps: "none yet" });
  say("You are the robot, and you stand in cell 6. You know the number of your cell, and nothing else. Take a step.");
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (robot.tick(dt)) dirty = true;
      else if (ended !== null && (wait -= dt) < 0) restart();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
