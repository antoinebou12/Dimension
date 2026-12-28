// How quickly the ways of the four rules get shorter, as the average of many trees.

import { lineChart } from "../chart.js";
import { caption, choice, digits } from "../ui.js";
import { Queue } from "../flat.js";
import { ROOMS, RULES, grow } from "../tree-room.js";

const TREES = 12;
const [STEP, STEPS] = [100, 20];
const COLORS = { random: "muted", better: "s1", ellipse: "s3", tight: "s2" };

export function mount(root, { InformedTree }) {
  const room = choice(root, "Room", ["furniture", "door", "wall"].map((id) => [id, ROOMS[id][0]]), "furniture", () => begin());
  const chart = lineChart(root, { title: "Way longer than the best one that we know, average of all trees that found one", x: "Tries", y: "Longer, in percent", format: (v) => (Number.isFinite(v) ? `${v.toFixed(1)}%` : "–"), height: 300 });
  const say = caption(root);
  const queue = new Queue(12);
  let lengths = {};
  let best = Infinity;

  function begin() {
    const [, ends, obstacles] = ROOMS[room.value];
    lengths = Object.fromEntries(RULES.map(([rule]) => [rule, []]));
    best = Infinity;
    root.dataset.done = "false";
    // The best way that we know comes from all of these trees.
    queue.start(TREES * RULES.length, (i) => {
      const [rule] = RULES[i % RULES.length];
      const tree = grow(InformedTree, ends, obstacles, rule, 1 + Math.floor(i / RULES.length));
      const row = [];
      for (let step = 0; step < STEPS; step++) {
        tree.grow(STEP);
        row.push(tree.length);
      }
      if (rule === "tight") {
        tree.grow(1000);
        best = Math.min(best, tree.length);
      }
      tree.free();
      lengths[rule].push(row);
    });
  }

  function show() {
    const series = RULES.map(([rule, name]) => ({
      name,
      color: COLORS[rule],
      quiet: rule === "random",
      points: Array.from({ length: STEPS }, (_, step) => {
        const found = lengths[rule].map((row) => row[step]).filter(Number.isFinite);
        // An average of only a few trees would jump when the next one finds its first way.
        return found.length * 2 < lengths[rule].length ? null : [(step + 1) * STEP, 100 * (found.reduce((a, b) => a + b, 0) / found.length / best - 1)];
      }).filter(Boolean),
    }));
    chart.update({ series });
    const at = (i, tries) => `${digits(series[i].points.find(([x]) => x === tries)?.[1] ?? NaN, 2)}%`;
    const all = (tries) => `RRT* is ${at(1, tries)} too long, in the ellipse it is ${at(2, tries)}, and pulled tight ${at(3, tries)}`;
    root.dataset.done = String(queue.done);
    say(queue.done
      ? `After ${5 * STEP} tries, the way of ${all(5 * STEP)}. After ${STEP * STEPS} tries, ${all(STEP * STEPS)}.`
      : `Growing ${TREES} trees with each rule …`);
  }

  begin();
  return {
    frame() {
      if (queue.done) return;
      queue.run();
      if (lengths.tight.length) show();
    },
  };
}
