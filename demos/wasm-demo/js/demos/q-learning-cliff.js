// The cliff of Sutton and Barto: Q-learning and Sarsa learn next to each other, and then one robot of each walks.

import { View, colors, fade } from "../view.js";
import { Queue, letters, stroke } from "../flat.js";
import { lineChart } from "../chart.js";
import { Glide, beside, drawAgent, drawCells, drawReward, layout, signed } from "../reward-map.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [12, 4];
const [START, END] = [36, 47];
const [AGENTS, EPISODES, GROUP] = [50, 500, 10];
const RULES = [["Q-learning", "s2"], ["Sarsa", "s1"]];
const EMPTY = new Array(COLUMNS * ROWS).fill(".");
/** Seconds for one step, and for the moment after a fall. */
const [STEP, FALL] = [0.13, 0.55];

export function mount(root, { CliffRace }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const halves = RULES.map(([name, color], rule) => {
    const half = h("div", {}, h("h3", {}, name));
    pair.append(half);
    const view = new View(stage(half, `The map with the cliff, the way that ${name} has learned, and a robot that walks there`, "q-cliff"), { flat: true });
    return { view, color, rule, robot: new Glide(START, STEP), falls: 0, steps: 0, fallen: 0, home: false, way: [], arrives: false };
  });
  const say = caption(root);
  const bar = controls(root);
  const random = bar.slider("Random steps", { min: 0, max: 40, step: 2, value: 10, format: (v) => `${v}%` }, () => restart());
  bar.button("Other random steps", () => {
    seed++;
    restart();
  });
  const out = readouts(root, { q: "Q-learning, reward per episode", sarsa: "Sarsa, reward per episode", ways: "Steps on the learned way", falls: "Falls while you watch" });
  const chart = lineChart(root, { title: `Mean reward of ${AGENTS} robots in each episode`, x: "Episode", y: "Reward", format: (v) => signed(v, 0) });

  const queue = new Queue(6);
  let race = null;
  let seed = 1;
  let dirty = true;

  function restart() {
    race?.free();
    race = new CliffRace(AGENTS, 0.5, random.value / 100, seed);
    queue.start(EPISODES, () => race.episode());
    for (const half of halves) {
      Object.assign(half, { falls: 0, fallen: 0, home: false });
      half.robot.jump(START);
    }
    dirty = true;
  }

  /** The first robot of a rule takes one real step and goes on learning. */
  function walk(half) {
    const [cell, action, , reward, next] = race.step(half.rule);
    if (half.home) half.robot.jump(START);
    half.home = next < 0;
    const fell = reward < -50;
    if (fell) {
      half.falls++;
      half.fallen = FALL;
    }
    half.robot.go(fell || next < 0 ? beside(cell, action, COLUMNS) : next, action);
    if (fell) half.home = true;
  }

  function drawMap(half) {
    const { view, robot, color, way, arrives } = half;
    const at = layout(view, COLUMNS, ROWS, 2);
    const c = view.context;
    view.clear();
    // The values are costs here, so only the way is drawn, not the colors.
    drawCells(c, at, EMPTY, new Array(4 * EMPTY.length).fill(0));
    const [x, y] = at.corner(START + 1);
    c.fillStyle = colors.bad;
    c.fillRect(x, y, 10 * at.side, at.side);
    c.fillStyle = colors.good;
    c.fillRect(x + 10 * at.side, y, at.side, at.side);
    letters(c, "Cliff, −100", x + 5 * at.side, y + 0.5 * at.side, { size: Math.min(15, 0.55 * at.side), color: colors.stage });
    letters(c, "Goal", x + 10.5 * at.side, y + 0.5 * at.side, { size: Math.min(13, 0.4 * at.side), color: colors.stage });
    // It stops at the edge of the goal, so that the word stays free.
    const [ex, ey] = at.middle(END);
    stroke(c, [...way.map(at.middle), ...(arrives ? [[ex, ey - 0.36 * at.side]] : [])], fade(colors[color], 0.45), Math.max(3, 0.12 * at.side), { arrow: arrives });
    const middle = robot.middle(at);
    drawAgent(c, middle, 1.05 * at.side, { way: robot.way, color: colors[color] });
    if (half.fallen > 0) drawReward(c, [middle[0], middle[1] - 0.62 * at.side], -100, Math.min(14, 0.34 * at.side));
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
    for (const half of halves) {
      half.way = Array.from(race.bestWay(half.rule));
      half.arrives = half.way.pop() === 1;
    }
    if (!queue.done) return say(`Learning: episode ${count} of ${EPISODES}.`);
    const last = [0, 1].map((rule) => mean(rule, count - 200, count));
    const ways = halves.map(({ way, arrives }) => (arrives ? way.length : null));
    out.set({ q: signed(last[0], 1), sarsa: signed(last[1], 1), ways: ways.map((way) => way ?? "none").join(" and ") });
    if (!random.value) say("Without random steps, nobody falls by accident, and both rules walk along the edge.");
    else if (ways[0] < ways[1] && last[0] < last[1]) say("Q-learning knows the shortest way, but it walks along the edge, and each random step can make it fall. Sarsa takes a longer way and earns more.");
    else say("With these settings, the difference between the two rules is not clear.");
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      const worked = queue.run();
      if (worked || dirty) draw();
      for (const half of halves) {
        let moved = half.robot.tick(dt);
        if (!moved && half.fallen > 0) {
          half.fallen -= dt;
          moved = true;
        } else if (!moved && queue.done) {
          walk(half);
          moved = true;
        }
        if (moved || worked || dirty || half.view.dirty) drawMap(half);
        half.view.dirty = false;
      }
      out.set({ falls: queue.done ? halves.map((half) => half.falls).join(" and ") : "–" });
      dirty = false;
    },
  };
}
