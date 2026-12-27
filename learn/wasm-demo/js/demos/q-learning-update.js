// One update of Q-learning after the other, in four parts, with all numbers.

import { View, colors, fade } from "../view.js";
import { box, letters, stroke } from "../flat.js";
import { WAYS, WAY_NAMES, drawAgent, drawCells, layout, lettersOf, signed } from "../reward-map.js";
import { caption, controls, h, player, stage } from "../ui.js";

const PICTURE = "S..G\n..x.";
const [COLUMNS, ROWS] = [4, 2];
const EPISODES = 12;
const NAMES = ["cell", "action", "explored", "reward", "next", "ahead", "old", "target", "fresh"];
const PARTS = 4;

export function mount(root, { qLearningUpdates }) {
  const canvas = stage(root, "A small map. The agent stands in one cell, moves to the next one, and changes one of its four numbers", "low");
  const say = caption(root);
  const lines = ["Old number", "Target", "New number"].map((name) => {
    const [formula, numbers] = [h("div", { class: "formula" }), h("div", { "data-value": name })];
    return { name, formula, numbers };
  });
  root.append(h("div", { class: "formulas explained" }, ...lines.flatMap(({ formula, numbers }) => [formula, numbers])));
  const steps = player(root, { label: "Part", interval: 1.1, onChange: () => (dirty = true) });
  const bar = controls(root);
  bar.button("Next surprise", () => {
    const now = Math.floor(steps.step / PARTS);
    const next = updates.findIndex((update, i) => i > now && Math.abs(update.fresh - update.old) > 1e-6);
    if (next >= 0) steps.go(next * PARTS + PARTS - 1);
  });
  const rate = bar.slider("Learning rate", { min: 10, max: 100, step: 10, value: 50, format: (v) => `${v}%` }, () => load());
  const discount = bar.slider("Discount", { min: 0, max: 100, step: 10, value: 90, format: (v) => (v / 100).toFixed(1) }, () => load());

  const view = new View(canvas, { flat: true });
  const cells = lettersOf(PICTURE).map((letter) => (letter === "S" ? "." : letter));
  let updates = [];
  let dirty = true;

  function load() {
    const flat = qLearningUpdates(PICTURE, 4, EPISODES, rate.value / 100, discount.value / 100, 0.2);
    updates = Array.from({ length: flat.length / NAMES.length }, (_, i) =>
      Object.fromEntries(NAMES.map((name, k) => [name, flat[i * NAMES.length + k]])));
    steps.setMax(updates.length * PARTS - 1);
    dirty = true;
  }

  function draw() {
    const index = Math.floor(steps.step / PARTS);
    const part = steps.step % PARTS;
    const update = updates[index];
    const values = new Array(cells.length * 4).fill(0);
    for (const { cell, action, fresh } of updates.slice(0, index + (part === 3 ? 1 : 0))) values[cell * 4 + action] = fresh;
    const { cell, action, explored, reward, next, ahead, old, target, fresh } = update;
    const [dx, dy] = WAYS[action];
    const ended = next < 0;
    const landed = ended ? cell + dx + dy * COLUMNS : next;
    const bestAhead = ended ? 0 : values[next * 4 + ahead];
    const gamma = discount.value / 100;

    const at = layout(view, COLUMNS, ROWS, 6);
    const c = view.context;
    view.clear();
    drawCells(c, at, cells, values, { numbers: false, arrows: false });
    if (part > 0 && landed !== cell) {
      const [from, to] = [at.middle(cell), at.middle(landed)];
      const mid = (t) => [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
      stroke(c, [mid(0.05), mid(0.72)], fade(colors.s1, 0.7), 3, { arrow: true, dash: [5, 5] });
    }
    // All four numbers of the two cells that matter now, each on its own ground.
    const show = new Set([cell, ...(ended ? [] : [landed])]);
    const size = Math.max(10, Math.min(14, 0.13 * at.side));
    for (const one of show) {
      const [x, y] = at.middle(one);
      WAYS.forEach(([wx, wy], way) => {
        const active = one === cell && way === action && part !== 2;
        const looked = part === 2 && !ended && one === landed && way === ahead;
        const [tx, ty] = [x + wx * 0.34 * at.side, y + wy * 0.38 * at.side];
        box(c, tx - 1.4 * size, ty - 0.6 * size, 2.8 * size, 1.2 * size, { fill: colors.stage });
        if (active || looked) box(c, tx - 1.65 * size, ty - 0.8 * size, 3.3 * size, 1.6 * size, { fill: colors.stage, stroke: looked ? colors.s2 : colors.s1, line: 2.5 });
        letters(c, signed(values[one * 4 + way]), tx, ty, { size });
      });
    }
    drawAgent(c, at.middle(part === 0 ? cell : landed), 0.55 * at.side, { way: action });

    const [first, second, third] = lines;
    first.formula.textContent = `Q(cell, ${WAY_NAMES[action]})`;
    first.numbers.textContent = signed(old, 3);
    second.formula.textContent = "reward + discount · best next Q";
    second.numbers.textContent = part < 1 ? "not known yet" : part < 2 ? `${signed(reward, 0)} + ${gamma.toFixed(1)} · ?` : `${signed(reward, 0)} + ${gamma.toFixed(1)} · ${signed(bestAhead, 3)} = ${signed(target, 3)}`;
    third.formula.textContent = "old + rate · (target − old)";
    third.numbers.textContent = part < 3 ? "not known yet" : `${signed(old, 3)} + ${(rate.value / 100).toFixed(1)} · (${signed(target, 3)} − ${signed(old, 3)}) = ${signed(fresh, 3)}`;

    const episode = 1 + updates.slice(0, index).filter((u) => u.next < 0).length;
    const texts = [
      `Episode ${episode}. The agent goes ${WAY_NAMES[action]}, ${explored ? "because this step is a random one" : "because no other number of this cell is higher"}.`,
      ended ? `It reaches ${reward > 0 ? "the goal" : "the pit"} and gets ${signed(reward, 0)}. The episode is over, so nothing comes after this.`
        : landed === cell ? "The way is blocked, so it stays where it is and gets no reward." : "It is in the next cell now, and there was no reward for this step.",
      ended ? "There is no next cell, so the target is only the reward." : `What is the next cell worth? Its best number is ${signed(bestAhead, 3)}. One step later counts a little less, so it is multiplied by the discount.`,
      Math.abs(fresh - old) < 5e-4 ? "The target is what the agent expected. Nothing to learn here." : `The number moves toward the target. The surprise was ${signed(target - old, 3)}.`,
    ];
    say(texts[part]);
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
