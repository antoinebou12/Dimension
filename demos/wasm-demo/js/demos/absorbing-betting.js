// A player bets one coin at a time and stops at a goal or at zero: what a small disadvantage does.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";

const PLAYERS = 12;
const percent = (x) => (x > 0 && x < 0.001 ? "less than 0.1%" : `${digits(100 * x, 3)}%`);

export function mount(root, { bettingOdds, bettingWalk }) {
  const split = h("div", { class: "pair" });
  const [left, right] = [h("div"), h("div")];
  root.append(split);
  split.append(left, right);
  const walks = new View(stage(left, "The coins of twelve players over the rounds. Each line ends at zero or at the goal."), { flat: true });
  const odds = new View(stage(right, "The chance to reach the goal, over the number of coins at the start"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const start = row.slider("Coins at the start", { min: 1, max: 99, value: 50 }, () => change());
  const goal = row.slider("Goal", { min: 2, max: 100, value: 100 }, () => change());
  const win = row.slider("Chance to win a round", { min: 40, max: 60, step: 0.1, value: 48.6, format: (v) => `${v.toFixed(1)}%` }, () => change());
  row.button("Fair coin", () => ((win.value = 50), change()));
  row.button("Red in roulette", () => ((win.value = 48.6), change()));
  row.button("New players", () => ((seed += PLAYERS), change()));
  const out = readouts(root, { reach: "Chance to reach the goal", rounds: "Rounds until the end, on average", once: "Chance with a single bet of all coins, if the goal is twice as many" });

  let seed = 1;
  let lines = [];
  let table = [];

  function change() {
    if (start.value >= goal.value) start.value = goal.value - 1;
    const [g, s, p] = [goal.value, start.value, win.value / 100];
    table = Array.from(bettingOdds(g, p));
    const [reach, rounds] = [table[2 * s], table[2 * s + 1]];
    lines = Array.from({ length: PLAYERS }, (_, i) => Array.from(bettingWalk(g, p, s, 20000, seed + i)));
    out.set({ reach: percent(reach), rounds: Math.round(rounds).toLocaleString("en-US"), once: 2 * s === g ? percent(p) : "–" });
    if (win.value === 50) say(`With a fair coin, the chance is ${s} of ${g}, exactly the part of the goal that the player already has.`);
    else if (win.value < 50 && reach < 0.8 * p) say("Each round is almost fair, but many small bets give the disadvantage many chances. A single large bet would be a much better plan, and not to play is the best one.");
    else if (win.value < 50) say("The goal is close, so the disadvantage has little time to work.");
    else say("With a small advantage, time works for the player. Only the first rounds are dangerous.");
    walks.dirty = odds.dirty = true;
  }

  function drawWalks() {
    walks.clear();
    const longest = Math.max(...lines.map((l) => l.length - 1), 10);
    const plot = new Plot(walks, { x: [0, longest], y: [0, goal.value], box: [44, 24, -14, -40] });
    plot.axes({ x: "Rounds", y: `Coins of ${PLAYERS} players` });
    plot.stroke([[plot.left, plot.py(goal.value)], [plot.right, plot.py(goal.value)]], colors.s3, 2);
    plot.stroke([[plot.left, plot.py(0)], [plot.right, plot.py(0)]], colors.s2, 2);
    for (const line of lines) {
      const won = line.at(-1) === goal.value;
      const every = Math.max(1, Math.floor(line.length / 400));
      const points = line.map((coins, i) => [i, coins]).filter((_, i) => i % every === 0 || i === line.length - 1);
      plot.line(points, fade(won ? colors.s3 : colors.s2, 0.6), 1.3);
      plot.dot(points.at(-1), 4, won ? colors.s3 : colors.s2);
    }
    walks.flush();
  }

  function drawOdds() {
    odds.clear();
    const g = goal.value;
    const plot = new Plot(odds, { x: [0, g], y: [0, 1], box: [50, 24, -14, -40] });
    plot.axes({ x: "Coins at the start", y: "Chance to reach the goal", ys: [0, 0.25, 0.5, 0.75, 1], formatY: (v) => `${Math.round(100 * v)}%` });
    plot.line([[0, 0], [g, 1]], colors.muted, 1.5, [6, 5]);
    plot.label(plot.px(0.3 * g) - 6, plot.py(0.3) - 10, "fair", { align: "right", color: colors.muted });
    plot.line(Array.from({ length: g + 1 }, (_, i) => [i, table[2 * i]]), colors.s1, 3);
    plot.dot([start.value, table[2 * start.value]], 7, colors.s1);
    odds.flush();
  }

  change();
  return {
    redraw: () => (walks.dirty = odds.dirty = true),
    frame() {
      if (walks.dirty) drawWalks();
      if (odds.dirty) drawOdds();
      walks.dirty = odds.dirty = false;
    },
  };
}
