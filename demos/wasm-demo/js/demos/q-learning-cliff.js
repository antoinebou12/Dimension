// The cliff of Sutton and Barto: Q-learning and Sarsa learn next to each other.

import { View, colors } from "../view.js";
import { Queue, letters, stroke } from "../flat.js";
import { lineChart } from "../chart.js";
import { drawAgent, drawCells, layout, signed } from "../reward-map.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [12, 4];
const [AGENTS, EPISODES, GROUP] = [50, 500, 10];
const RULES = [["Q-learning", "s2"], ["Sarsa", "s1"]];
const CELLS = Array.from({ length: COLUMNS * ROWS }, (_, i) => (i === 47 ? "end" : i > 36 ? "cliff" : "."));

export function mount(root, { CliffRace }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const views = RULES.map(([name]) => {
    const half = h("div", {}, h("h3", {}, name));
    pair.append(half);
    return new View(stage(half, `The map with the cliff, and the way that ${name} has learned`, "small"), { flat: true });
  });
  const say = caption(root);
  const bar = controls(root);
  const random = bar.slider("Random steps", { min: 0, max: 40, step: 2, value: 10, format: (v) => `${v}%` }, () => restart());
  const rate = bar.slider("Learning rate", { min: 10, max: 100, step: 10, value: 50, format: (v) => `${v}%` }, () => restart());
  bar.button("Other random steps", () => {
    seed++;
    restart();
  });
  const out = readouts(root, { q: "Q-learning, reward per episode", sarsa: "Sarsa, reward per episode", ways: "Steps on the learned way" });
  const chart = lineChart(root, { title: `Mean reward of ${AGENTS} agents in each episode`, x: "Episode", y: "Reward", format: (v) => signed(v, 0) });

  const queue = new Queue(6);
  let race = null;
  let seed = 1;
  let dirty = true;

  function restart() {
    race?.free();
    race = new CliffRace(AGENTS, rate.value / 100, random.value / 100, seed);
    queue.start(EPISODES, () => race.episode());
    dirty = true;
  }

  function drawMap(view, rule) {
    const at = layout(view, COLUMNS, ROWS, 2);
    const c = view.context;
    const values = Array.from(race.values(rule));
    const way = Array.from(race.bestWay(rule));
    const arrives = way.pop() === 1;
    view.clear();
    // The values are costs here, so only the directions are drawn, not the colors.
    drawCells(c, at, CELLS.map((cell) => (cell === "." ? "." : "#")), new Array(values.length).fill(0));
    CELLS.forEach((cell, i) => {
      if (cell === ".") return;
      const corner = at.corner(i);
      c.fillStyle = cell === "end" ? colors.good : colors.bad;
      c.globalAlpha = cell === "end" ? 1 : 0.85;
      c.fillRect(corner[0] + 1, corner[1] + 1, at.side - 2, at.side - 2);
      c.globalAlpha = 1;
    });
    letters(c, "Cliff, −100", ...[0.5, 0.5].map((t, k) => at.corner(37)[k] + (k ? t : 5) * at.side), { size: Math.min(14, 0.55 * at.side), color: colors.stage });
    stroke(c, [...way.map(at.middle), ...(arrives ? [at.middle(47)] : [])], colors[RULES[rule][1]], 3.5, { arrow: arrives });
    drawAgent(c, at.middle(36), at.side, { way: 0, color: colors[RULES[rule][1]] });
    return arrives ? way.length : null;
  }

  function draw() {
    const rewards = Array.from(race.rewards());
    const mean = (rule, from, to) => {
      let sum = 0;
      for (let i = from; i < to; i++) sum += rewards[2 * i + rule];
      return sum / (to - from);
    };
    const count = rewards.length / 2;
    chart.update({
      series: RULES.map(([name, color], rule) => ({
        name, color,
        points: Array.from({ length: Math.floor(count / GROUP) }, (_, i) => [(i + 1) * GROUP, mean(rule, i * GROUP, (i + 1) * GROUP)]).slice(2),
      })),
    });
    const ways = views.map(drawMap);
    if (!queue.done) return say(`Learning: episode ${count} of ${EPISODES}.`);
    const last = [0, 1].map((rule) => mean(rule, count - 200, count));
    out.set({ q: signed(last[0], 1), sarsa: signed(last[1], 1), ways: ways.map((way) => way ?? "none").join(" and ") });
    if (!random.value) say("Without random steps, nobody falls by accident, and both rules walk along the edge.");
    else if (ways[0] < ways[1] && last[0] < last[1]) say("Q-learning knows the shortest way, but it walks along the edge, and each random step can make it fall. Sarsa takes a longer way and earns more.");
    else say("With these settings, the difference between the two rules is not clear.");
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame() {
      const worked = queue.run();
      if (worked || dirty || views.some((view) => view.dirty)) draw();
      dirty = false;
      for (const view of views) view.dirty = false;
    },
  };
}
