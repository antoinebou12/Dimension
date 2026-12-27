// Machines swap their rooms, step by step. A list of bans keeps the search from going in circles.

import { colors, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { box, letters, sheet } from "../flat.js";
import { caption, choice, controls, h, legend, readouts } from "../ui.js";

/** Buildings: how many machines, rooms side by side, and the best cost if it is known. */
const PLANS = {
  nugent: { name: "12 departments", kind: "nugent", count: 12, columns: 4, best: 578 },
  small: { name: "9 machines", kind: "random", count: 9, columns: 3 },
  large: { name: "25 machines", kind: "random", count: 25, columns: 5 },
};
const NAMES = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/** Seconds that two machines need to change their rooms. */
const MOVE = 0.35;

export function mount(root, { TabuSearch, tabuBest, tabuFlow }) {
  const plan = choice(root, "Building", Object.entries(PLANS).map(([id, { name }]) => [id, name]), "nugent", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [building, memory] = [["The building", "Machines in their rooms. Thicker lines mean more transport"], ["Its memory", "Which machine may not go back to which room"]].map(([name, label]) => {
    const side = h("div");
    split.append(side);
    side.append(h("h3", {}, name));
    return sheet(side, label);
  });
  const chart = sheet(root, "Cost over the steps, for both searches", "low");
  legend(root, [["s1", "Tabu search"], ["s2", "Only better swaps, from the same start"], ["s3", "Best plan of all, if known"]]);
  const say = caption(root);
  const row = controls(root);
  const speed = row.slider("Steps per second", { min: 0, max: 40, value: 2, format: (v) => (v ? String(v) : "paused") });
  row.button("One step", () => {
    speed.value = 0;
    step();
  });
  row.button("Start again", () => {
    seed += 1;
    restart();
  });
  const ban = row.slider("Ban lasts", { min: 0, max: 30, value: 9, format: (v) => (v ? `${v} steps` : "no ban") });
  const out = readouts(root, { steps: "Steps", cost: "Cost now", best: "Best so far", greedy: "Only better swaps", exact: "Best of all" });

  let seed = 1;
  let flow;
  let exact;
  let search = null;
  let greedy = null;
  /** Cost of both searches after each step. */
  let history = [];
  let last = null;
  let before = [];
  let moving = 0;
  let part = 0;
  let dirty = true;

  const shape = () => PLANS[plan.value];

  function load() {
    const { kind, count, columns, best } = shape();
    flow = tabuFlow(kind, count, 4);
    exact = best ?? tabuBest(flow, columns);
    restart();
  }

  function restart() {
    search?.free();
    greedy?.free();
    [search, greedy] = [0, 1].map(() => new TabuSearch(flow, shape().columns, seed));
    history = [[search.cost, greedy.cost]];
    [last, moving, part] = [null, 0, 0];
    before = search.rooms();
    dirty = true;
  }

  function step() {
    before = search.rooms();
    const [a, b, change, banned] = search.step(ban.value);
    greedy.stepDown();
    dirty = true;
    history.push([search.cost, greedy.cost]);
    if (history.length > 100_000) history = [history.at(-1)];
    // With a long ban and few machines, it can happen that no swap is allowed.
    if (a === undefined) {
      last = { machines: [] };
      return;
    }
    last = { machines: [a, b], change, banned: banned === 1, record: search.cost <= search.bestCost && change < 0 };
    moving = 1;
  }

  function drawBuilding() {
    const { count, columns } = shape();
    const { context: c, width, height } = building;
    building.clear();
    const rows = count / columns;
    const size = Math.min((width - 20) / columns, (height - 20) / rows);
    const [x0, y0] = [(width - size * columns) / 2, (height - size * rows) / 2];
    const middle = (room) => [x0 + (room % columns + 0.5) * size, y0 + (Math.floor(room / columns) + 0.5) * size];
    for (let room = 0; room < count; room++) {
      const [x, y] = middle(room);
      box(c, x - size / 2 + 3, y - size / 2 + 3, size - 6, size - 6, { stroke: colors.line, radius: 6 });
      letters(c, room + 1, x - size / 2 + 13, y - size / 2 + 14, { size: 11, weight: 400, color: colors.muted });
    }
    const now = search.rooms();
    const t = 1 - moving * moving;
    const at = Array.from(now, (room, machine) => {
      const [[ax, ay], [bx, by]] = [middle(before[machine]), middle(room)];
      return [ax + (bx - ax) * t, ay + (by - ay) * t];
    });
    const most = flow.reduce((a, b) => Math.max(a, b), 1);
    const busy = (machine) => last?.machines.includes(machine);
    for (let a = 0; a < count; a++) {
      for (let b = 0; b < a; b++) {
        const much = flow[a * count + b] / most;
        if (!much) continue;
        c.beginPath();
        c.moveTo(...at[a]);
        c.lineTo(...at[b]);
        c.lineWidth = 0.5 + 5 * much;
        c.strokeStyle = fade(busy(a) || busy(b) ? colors.s1 : colors.muted, (count > 12 ? 0.1 : 0.14) + 0.3 * much);
        c.stroke();
      }
    }
    const radius = Math.min(17, 0.27 * size);
    at.forEach(([x, y], machine) => {
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
      c.fillStyle = busy(machine) ? colors.s1 : colors.ink;
      c.fill();
      letters(c, NAMES[machine], x, y, { size: Math.min(14, radius), color: colors.stage });
    });
  }

  function drawMemory() {
    const { count } = shape();
    const { context: c, width, height } = memory;
    memory.clear();
    const [left, top] = [34, 40];
    const [wide, high] = [(width - left - 12) / count, (height - top - 10) / count];
    letters(c, "Room", left, 12, { align: "left", size: 12, weight: 400, color: colors.muted });
    const bans = search.bans();
    const now = search.rooms();
    for (let machine = 0; machine < count; machine++) {
      const y = top + machine * high;
      letters(c, NAMES[machine], left - 12, y + high / 2, { size: Math.min(12, high), color: last?.machines.includes(machine) ? colors.s1 : colors.ink });
      letters(c, machine + 1, left + (machine + 0.5) * wide, top - 9, { size: Math.min(11, 0.6 * wide), weight: 400, color: colors.muted });
      for (let room = 0; room < count; room++) {
        const here = now[machine] === room;
        box(c, left + room * wide + 1, y + 1, wide - 2, high - 2, {
          fill: here ? colors.s1 : bans[machine * count + room] ? fade(colors.bad, 0.55) : mix(colors.stage, colors.line, 0.4), radius: 3,
        });
      }
    }
  }

  function drawChart() {
    chart.clear();
    // The first steps go down so far that later ones would look flat.
    const costs = history.slice(history.length > 40 ? 5 : 0).flat();
    const known = Number.isNaN(exact) ? [] : [exact];
    const [low, high] = [Math.min(...costs, ...known), Math.max(...costs)];
    const room = Math.max(1, high - low);
    const plot = new Plot(chart, { x: [0, Math.max(60, history.length - 1)], y: [low - 0.12 * room, high + 0.05 * room], box: [48, 24, -14, -40] });
    plot.axes({ x: "Steps", y: "Cost" });
    const every = Math.ceil(history.length / 1500);
    const line = (k) => history.map((all, i) => [i, all[k]]).filter((_, i) => i % every === 0 || i === history.length - 1);
    if (known.length) plot.line([[0, exact], [plot.x[1], exact]], colors.s3, 2, [6, 5]);
    plot.clip(() => {
      plot.line(line(1), colors.s2, 2.5);
      plot.line(line(0), colors.s1, 2);
    });
    plot.dot([history.length - 1, search.cost], 4.5, colors.s1);
  }

  function sentence() {
    if (!last) return "The machines start in random rooms. Each step compares all swaps of two machines and makes the best one that is allowed.";
    if (!last.machines.length) return "Every swap is banned at the moment, so this step passes.";
    const [a, b] = last.machines.map((machine) => NAMES[machine]);
    const pair = `${a} and ${b} change their rooms`;
    const by = Math.abs(last.change);
    if (last.record && search.bestCost === exact) return `${pair}, and this is the best plan of all.`;
    if (last.banned) return `${pair}. This was banned, but it gives the best plan so far, so the ban does not count.`;
    if (last.change < 0) return `${pair}. The cost falls by ${by}.${last.record ? " This is the best plan so far." : ""}`;
    if (ban.value === 0 && last.change >= 0) return `${pair}. The cost rises by ${by}, and without a ban, the next step goes straight back. The search is caught.`;
    return `${pair}. No allowed swap lowers the cost, so it takes the one that costs least: ${by} more. Going straight back is banned.`;
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      part += dt * speed.value;
      for (let i = 0; i < Math.min(6, Math.floor(part)); i++) step();
      if (part >= 1) part %= 1;
      const moved = moving > 0;
      moving = speed.value > 8 ? 0 : Math.max(0, moving - dt / MOVE);
      if (moved || dirty || building.dirty) drawBuilding();
      if (dirty || memory.dirty || chart.dirty) {
        drawMemory();
        drawChart();
        out.set({
          steps: history.length - 1, cost: search.cost, best: search.bestCost, greedy: greedy.cost,
          exact: Number.isNaN(exact) ? "unknown" : exact,
        });
        say(sentence());
      }
      dirty = building.dirty = memory.dirty = chart.dirty = false;
    },
  };
}
