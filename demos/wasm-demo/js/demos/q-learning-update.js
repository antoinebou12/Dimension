// One step of Q-learning in slow motion: five parts, with the real numbers in the colors of their places.

import { View, colors } from "../view.js";
import { letters, setHeight, sheet, stroke } from "../flat.js";
import { Glide, SMALL, WAY_NAMES, beside, drawAgent, drawCells, drawFour, drawReward, groundOf, layout, namesOf, precise, rowOf, signed } from "../reward-map.js";
import { caption, choice, h, player, stage } from "../ui.js";

const { picture, columns, rows } = SMALL;
const [RATE, DISCOUNT, RANDOM, SEED, EPISODES] = [0.5, 0.9, 0.2, 3, 60];
const NAMES = ["cell", "action", "explored", "reward", "next", "ahead", "old", "target", "fresh"];
/** Before the step, and its five parts as in the list. */
const [MOVE, LOOK, BELIEVE, LEARN] = [2, 3, 4, 5];

/** The first step of each kind in the training of a real agent. */
const KINDS = {
  goal: ["The first goal", (u) => u.reward > 0],
  before: ["One cell before it", (u) => u.next >= 0 && u.old === 0 && u.target > 0],
  again: ["The same step, later", (u, all) => u.old > 0 && u.next >= 0 && u.target > u.old + 0.1 && same(u, all.find(KINDS.before[1]))],
  pit: ["Into the pit", (u) => u.reward < 0],
  nothing: ["Nothing new", (u) => u.next >= 0 && u.next !== u.cell && u.target === 0 && u.old === 0],
};
const same = (a, b) => b && a.cell === b.cell && a.action === b.action;

export function mount(root, { qLearningUpdates }) {
  const kind = choice(root, "Which step", Object.entries(KINDS).map(([id, [name]]) => [id, name]), "goal", () => load());
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const view = new View(stage(left, "The world. The robot goes from one cell to the next, and one of its four numbers changes", "q-map"), { flat: true });
  const lines = ["Choose", "Move", "Look ahead", "What it believes now", "Learn"].map((name) => {
    const [about, numbers] = [h("span"), h("div", { class: "q-numbers", "data-value": name })];
    return { row: h("li", {}, h("strong", {}, name), about, numbers), about, numbers };
  });
  const steps = player(left, { label: "Part", interval: 1.8, onChange: (step) => show(step) });
  const say = caption(left);
  side.append(h("ol", { class: "q-steps" }, ...lines.map((line) => line.row)));
  const scale = sheet(side, "A line of numbers. The old number moves a part of the way to what the robot believes now", "strip");
  setHeight(scale, 96);

  const cells = groundOf(picture);
  const names = namesOf(cells);
  const robot = new Glide(0, 0.6);
  const flat = qLearningUpdates(picture, SEED, EPISODES, RATE, DISCOUNT, RANDOM);
  const updates = Array.from({ length: flat.length / NAMES.length }, (_, i) =>
    Object.fromEntries(NAMES.map((name, k) => [name, flat[i * NAMES.length + k]])));
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let update = null;
  let before = [];
  let slide = 1;
  let part = 0;
  let dirty = true;

  /** Finds the step, and the table just before it. */
  function load() {
    const index = Math.max(0, updates.findIndex((u) => KINDS[kind.value][1](u, updates)));
    update = updates[index];
    before = new Array(4 * cells.length).fill(0);
    for (const { cell, action, fresh } of updates.slice(0, index)) before[4 * cell + action] = fresh;
    part = 0;
    robot.jump(update.cell);
    robot.way = update.action;
    if (!calm) steps.restart();
    steps.setMax(LEARN, 0);
    dirty = true;
  }

  const landed = () => (update.next < 0 ? beside(update.cell, update.action, columns) : update.next);

  function show(step) {
    if (!update) return;
    if (step === MOVE && part < MOVE) robot.go(landed(), update.action);
    else if (step !== part) robot.jump(step < MOVE ? update.cell : landed());
    if (step === LEARN && part < LEARN) slide = 0;
    else if (step < LEARN) slide = 1;
    part = step;
    dirty = true;
  }

  const chip = (name, value) => h("b", { class: `q-${name}` }, precise(value));

  function write() {
    const { cell, action, explored, reward, next, old, target, fresh } = update;
    const ended = next < 0;
    const best = ended ? 0 : before[4 * next + update.ahead];
    const way = WAY_NAMES[action];
    const known = before.slice(4 * cell, 4 * cell + 4).some((v) => v !== before[4 * cell]);
    const rewarded = h("b", { class: "q-reward" }, reward > 0 ? `+${reward}` : signed(reward, 0));
    const texts = [
      [`In cell ${names[cell]}, it goes ${way}${explored ? ", only to try something" : known ? ", its largest number" : ". All numbers are equal"}`, ["Old number: ", chip("old", old)]],
      [ended ? `It arrives at the ${reward > 0 ? "goal" : "pit"}` : `It arrives in cell ${names[next]}`, ["Reward: ", rewarded]],
      [ended ? "The episode is over, so nothing comes after this" : `What is the best number of cell ${names[next]}?`, ["Best number there: ", ended ? h("b", { class: "q-ahead" }, "none") : chip("ahead", best)]],
      ["Reward + 0.9 × best number there", [rewarded.cloneNode(true), " + 0.9 × ", chip("ahead", best), " = ", chip("target", target)]],
      ["Half of the way from the old number to that", [chip("old", old), " + 0.5 × (", chip("target", target), " − ", chip("old", old), ") = ", chip("new", fresh)]],
    ];
    lines.forEach(({ row, about, numbers }, i) => {
      const later = i + 1 > part;
      row.classList.toggle("later", later);
      if (i + 1 === part) row.setAttribute("aria-current", "step");
      else row.removeAttribute("aria-current");
      about.textContent = later ? "" : texts[i][0];
      numbers.replaceChildren(...(later ? [] : texts[i][1]));
    });
    say(sentence(ended, best));
  }

  function sentence(ended, best) {
    const { reward, old, target, fresh } = update;
    if (part < LEARN) {
      return [`The robot stands in cell ${names[update.cell]}. Its four numbers are what it expects from each direction. Press Play.`,
        "It picks one of the four directions. Look at the number with the blue frame: only this one will change.",
        reward ? "The world answers with a reward. This is the only moment when it tells the robot something." : "No reward. But the robot is in another cell now, and this cell has numbers of its own.",
        ended ? "After a goal or a pit, there is no next cell to look at." : `The robot looks at the four numbers of the new cell. The best one, with the orange frame, says how good this place is: ${precise(best)}.`,
        ended ? "So the step was worth its reward, and nothing more." : "The step was worth its reward, plus what the new place promises. That reward comes one step later, so it counts 0.9 times."][part];
    }
    if (kind.value === "goal") return "The number went from 0 to 0.5. One more visit makes it 0.75, then 0.875, and so on. Now press “One cell before it”.";
    if (kind.value === "before") return "No reward here, and still the number grew. The robot learned from the number of the next cell. This is the whole trick.";
    if (Math.abs(fresh - old) < 5e-4) return "The robot expected 0, and it got 0. Without a surprise, nothing changes. Most first steps are like this.";
    return `It expected ${precise(old)}, and now it believes ${precise(target)}. The difference is the surprise, and half of it goes into the number.`;
  }

  function draw() {
    const { cell, action, reward, next, ahead } = update;
    const at = layout(view, columns, rows);
    const c = view.context;
    view.clear();
    const values = [...before];
    if (part === LEARN) values[4 * cell + action] = update.old + slide * (update.fresh - update.old);
    drawCells(c, at, cells, values, { names, numbers: false, arrows: false });
    const to = landed();
    if (part >= MOVE && to !== cell) {
      // Where the robot came from.
      c.globalAlpha = 0.25;
      drawAgent(c, at.middle(cell), 0.5 * at.side, { way: action });
      c.globalAlpha = 1;
    }
    const middle = robot.middle(at);
    drawAgent(c, middle, 0.5 * at.side, { way: action });
    drawFour(c, at, cell, rowOf(values, cell), part ? { [action]: colors.s1 } : {}, precise);
    if (part >= LOOK && next >= 0 && next !== cell) drawFour(c, at, next, rowOf(values, next), { [ahead]: colors.s2 }, precise);
    if (part >= MOVE && robot.t >= 1) {
      const high = next < 0 || part < LOOK;
      drawReward(c, [middle[0], middle[1] - (high ? 0.3 : 0.2) * at.side], reward, Math.min(17, (high ? 0.16 : 0.12) * at.side));
    }
    drawScale();
  }

  /** The old number on its way to the target. */
  function drawScale() {
    const { old, target, fresh } = update;
    const c = scale.context;
    scale.clear();
    const [low, high] = [Math.min(0, target), Math.max(target > 0 ? 1 : 0, 0)];
    const px = (v) => 26 + ((v - low) / (high - low || 1)) * (scale.width - 52);
    const y = 50;
    stroke(c, [[px(low), y], [px(high), y]], colors.line, 3);
    for (const v of [low, high]) {
      stroke(c, [[px(v), y - 6], [px(v), y + 6]], colors.muted, 1.5);
      letters(c, signed(v, 0), px(v), y + 34, { size: 12, weight: 400, color: colors.muted });
    }
    const dot = (v, color, ring) => {
      c.beginPath();
      c.arc(px(v), y, 7, 0, 7);
      c.fillStyle = ring ? colors.stage : color;
      c.fill();
      c.strokeStyle = color;
      c.lineWidth = 2.5;
      c.stroke();
    };
    const now = part === LEARN ? old + slide * (fresh - old) : old;
    if (part >= BELIEVE) {
      dot(target, colors.ink, true);
      if (Math.abs(px(target) - px(now)) > 40) letters(c, precise(target), px(target), y - 22, { size: 13 });
    }
    if (part === LEARN && Math.abs(px(now) - px(old)) > 12) stroke(c, [[px(old), y], [px(now) - 9 * Math.sign(target - old), y]], colors.s1, 4);
    if (part === LEARN) dot(old, colors.s1, true);
    dot(now, colors.s1);
    letters(c, precise(now), px(now), y + 20, { size: 13, color: colors.s1 });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (robot.tick(dt)) dirty = true;
      if (slide < 1) {
        slide = Math.min(1, slide + dt / 0.8);
        dirty = true;
      }
      if (dirty || view.dirty || scale.dirty) {
        write();
        draw();
      }
      dirty = view.dirty = scale.dirty = false;
    },
  };
}
