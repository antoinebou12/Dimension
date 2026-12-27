// A tree that grows in a room, live. The reader drags the start, the goal and the obstacles.

import { View, draggable } from "../view.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { ROOM, ROOMS, RULES, drawTree, grow } from "../tree-room.js";

const MOST = 4000;

export function mount(root, { InformedTree }) {
  const rule = choice(root, "Rule", RULES, "ellipse", () => begin());
  const canvas = stage(root, "A room with obstacles, and a tree of lines that grows from the start until it finds the goal. Drag the start, the goal or an obstacle.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { tries: "Tries", points: "Points in the tree", length: "Length of the way", area: "Room that still matters" });
  const bar = controls(root);
  const room = bar.select("Room", Object.entries(ROOMS).map(([id, [name]]) => [id, name]), "furniture", () => load());
  const speed = bar.slider("Tries in a second", { min: 1, max: 4, step: 1, value: 2, format: (v) => String([0, 20, 200, 1000, 4000][v]) });
  const run = bar.button("Stop", () => {
    if (tree.tries >= MOST) begin();
    else running = !running;
    run.textContent = running ? "Stop" : "Go on";
  });
  bar.button("Another tree", () => {
    seed += 1;
    begin();
  });
  legend(root, [["good", "Start"], ["bad", "Goal"], ["s1", "Tree"], ["s2", "Best way so far"], ["s3", "Ellipse for better ways"]]);
  const view = new View(canvas, { flat: true, target: [ROOM[0] / 2, ROOM[1] / 2, 0], fit: [ROOM[0] / 2 + 0.15, ROOM[1] / 2 + 0.15] });
  let [ends, obstacles] = [[], []];
  let tree = null;
  let seed = 3;
  let first = null;
  let owed = 0;
  let running = true;
  let dirty = true;

  function load() {
    const [, spots, things] = ROOMS[room.value];
    [ends, obstacles] = [[...spots], things.map((thing) => [...thing])];
    begin();
  }

  function begin() {
    tree?.free();
    tree = grow(InformedTree, ends, obstacles, rule.value, seed);
    [first, owed, running] = [null, 0, true];
    run.textContent = "Stop";
    dirty = true;
  }

  const keep = ([x, y]) => [Math.max(0.1, Math.min(ROOM[0] - 0.1, x)), Math.max(0.1, Math.min(ROOM[1] - 0.1, y))];
  draggable(view, () => [
    ...[0, 1].map((i) => ({
      at: [ends[2 * i], ends[2 * i + 1], 0],
      reach: 22,
      move(p) {
        [ends[2 * i], ends[2 * i + 1]] = keep(p);
        begin();
      },
    })),
    ...obstacles.map((thing) => {
      const [kind, a, b, d, e] = thing;
      const middle = kind === 0 ? [a, b] : [(a + d) / 2, (b + e) / 2];
      return {
        at: [...middle, 0],
        reach: 40,
        move(p) {
          const [x, y] = keep(p);
          if (kind === 0) [thing[1], thing[2]] = [x, y];
          else [thing[1], thing[2], thing[3], thing[4]] = [x - (d - a) / 2, y - (e - b) / 2, x + (d - a) / 2, y + (e - b) / 2];
          begin();
        },
      };
    }),
  ]);

  function describe() {
    const { length } = tree;
    if (!Number.isFinite(length)) return "Each try picks a random point in the room, and the closest branch grows a bit toward it.";
    const found = `The first way needed ${first.tries} tries and was ${digits(first.length, 4)} long.`;
    return `${found} ${{
      random: "RRT stops here. More branches do not make this way better.",
      better: "RRT* goes on. New points become the parents of old ones if that is shorter, everywhere in the room.",
      ellipse: "Only points in the ellipse can make it shorter, so the other ones are not tried any more. A shorter way makes the ellipse smaller.",
      tight: "Now each new way is pulled tight around the obstacles at once, and half of the new points are close to its bends.",
    }[rule.value]}`;
  }

  function show() {
    const ellipse = tree.ellipse();
    const area = ellipse.length ? Math.min(1, (Math.PI * ellipse[2] * ellipse[3]) / (ROOM[0] * ROOM[1])) : 1;
    numbers.set({
      tries: tree.tries,
      points: tree.points().length / 2,
      length: Number.isFinite(tree.length) ? digits(tree.length, 4) : "–",
      area: rule.value === "ellipse" || rule.value === "tight" ? `${Math.round(100 * area)}%` : "100%",
    });
    drawTree(view, tree, obstacles);
    say(describe());
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) {
        owed += dt * [0, 20, 200, 1000, 4000][speed.value];
        const end = performance.now() + 10;
        while (owed >= 1 && tree.tries < MOST && performance.now() < end) {
          tree.grow(1);
          owed -= 1;
          if (!first && Number.isFinite(tree.length)) first = { tries: tree.tries, length: tree.length };
          dirty = true;
        }
        owed = Math.min(owed, 1);
        if (tree.tries >= MOST) {
          running = false;
          run.textContent = "Start again";
        }
      }
      if (dirty || view.dirty) show();
      dirty = view.dirty = false;
    },
  };
}
