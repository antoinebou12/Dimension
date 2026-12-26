// A Markov chain with three states: a walk jumps between them, and its shares settle.

import { View, colors, fade } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, choice, controls, h, stage } from "../ui.js";

const STATES = [["Sunny", "s2"], ["Cloudy", "s3"], ["Rainy", "s1"]];
const PRESETS = {
  weather: { name: "Weather", chances: [0.7, 0.2, 0.1, 0.3, 0.4, 0.3, 0.2, 0.4, 0.4] },
  circle: { name: "In a circle", chances: [0, 1, 0, 0, 0, 1, 1, 0, 0] },
  parts: { name: "Two parts", chances: [0.6, 0.4, 0, 0.3, 0.7, 0, 0, 0, 1] },
};
const SPEEDS = [1, 2, 5, 20, 100, 1000];
const percent = (x, places = 0) => `${(100 * x).toFixed(places)}%`;

export function mount(root, { MarkovWalk }) {
  const preset = choice(root, "Chain", Object.entries(PRESETS).map(([id, { name }]) => [id, name]), "weather", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const graph = new View(stage(left, "Three states with arrows between them, and a dot that jumps along the arrows"), { flat: true });
  const chart = new View(stage(right, "The share of days in each state, over the number of days, with a dashed line for the final share", "low"), { flat: true });
  const table = h("table", { class: "shares" });
  right.append(table);
  const say = caption(root);

  const bar = controls(root);
  const start = bar.select("First day", STATES.map(([name], i) => [i, name]), 0, () => restart());
  const speed = bar.slider("Days per second", { min: 0, max: SPEEDS.length - 1, value: 2, format: (i) => String(SPEEDS[i]) });
  const run = bar.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  bar.button("Start again", () => restart());

  // One slider for each chance. The others in the row make room, so that the sum stays 100%.
  const cells = [];
  const rows = STATES.map(([from, color], i) => h("tr", {},
    h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), from),
    ...STATES.map(([to], j) => {
      const shown = h("output");
      const input = h("input", { type: "range", min: 0, max: 100, "aria-label": `Chance from ${from} to ${to}`, oninput: () => change(i, j, Number(input.value) / 100) });
      cells.push({ input, shown });
      return h("td", {}, shown, input);
    })));
  root.append(h("table", { class: "chances" },
    h("thead", {}, h("tr", {}, h("th", {}, "Today"), ...STATES.map(([name]) => h("th", { scope: "col" }, `Tomorrow ${name.toLowerCase()}`)))),
    h("tbody", {}, ...rows)));

  let chances = [];
  let walk = null;
  let settled = null;
  let [state, before, days] = [0, 0, 0];
  let history = [];
  let running = true;
  let wait = 0;
  let dirty = true;

  function load() {
    chances = [...PRESETS[preset.value].chances];
    restart();
  }

  function change(i, j, value) {
    const row = chances.slice(3 * i, 3 * i + 3);
    const others = row.reduce((sum, x, k) => (k === j ? sum : sum + x), 0);
    for (let k = 0; k < 3; k++) row[k] = k === j ? value : (1 - value) * (others > 0 ? row[k] / others : 0.5);
    chances.splice(3 * i, 3, ...row);
    restart();
  }

  function restart() {
    walk?.free();
    state = before = Number(start.value);
    walk = new MarkovWalk(3, Float64Array.from(chances), state);
    settled = walk.settled();
    days = 0;
    history = [];
    wait = 0;
    cells.forEach(({ input, shown }, k) => {
      input.value = Math.round(100 * chances[k]);
      shown.textContent = percent(chances[k]);
    });
    if (walk.mixes()) say("Some days later, every state can follow every state. So every walk ends with the same shares, and the first day does not matter.");
    else if (settled) say("This walk cannot leave the part in which it starts. Choose another first day, and the final shares are different.");
    else say("This chain has a fixed rhythm. The chance for today jumps around forever, even if the counted shares look calm.");
    dirty = true;
  }

  function jump(times) {
    before = state;
    state = walk.jump(times);
    days += times;
    const counts = walk.counts();
    history.push([days, ...Array.from(counts, (n) => n / days)]);
    // Keep the curve short: on a logarithmic scale, late points lie close together.
    if (history.length > 600) history = history.filter((_, i) => i % 2 === 0 || i > 500);
    dirty = true;
  }

  function draw() {
    const { width, height } = graph;
    const c = graph.context;
    const r = Math.min(38, 0.08 * Math.min(width, height) + 7);
    const reach = Math.min(0.52 * width - 1.8 * r - 18, 0.4 * height - 14);
    const middle = [width / 2, 0.6 * height];
    const angles = [-Math.PI / 2, Math.PI / 6, (5 * Math.PI) / 6];
    const at = angles.map((a) => [middle[0] + 1.1 * reach * Math.cos(a), middle[1] + reach * Math.sin(a)]);
    graph.clear();

    /** A point on the bent arrow from `i` to `j`, with `t` from 0 to 1. */
    const path = (i, j, t) => {
      const [p, q] = [at[i], at[j]];
      if (i === j) {
        const a = angles[i] - Math.PI + 2 * Math.PI * t;
        const loop = 0.62 * r;
        const out = r + 0.55 * loop;
        const center = [p[0] + out * Math.cos(angles[i]), p[1] + out * Math.sin(angles[i])];
        return [center[0] + loop * Math.cos(a), center[1] + loop * Math.sin(a)];
      }
      const [dx, dy] = [q[0] - p[0], q[1] - p[1]];
      const bend = 0.16 * 4 * t * (1 - t);
      return [p[0] + dx * t - dy * bend, p[1] + dy * t + dx * bend];
    };

    for (let i = 0; i < 3; i++) {
      for (let j = 0; j < 3; j++) {
        const chance = chances[3 * i + j];
        if (chance < 0.005) continue;
        const length = Math.hypot(at[j][0] - at[i][0], at[j][1] - at[i][1]);
        const [from, to] = i === j ? [0.14, 0.84] : [r / length, 1 - (r + 7) / length];
        const last = i === before && j === state && days > 0;
        const color = last ? colors.ink : fade(colors.ink, 0.45);
        const pixels = Array.from({ length: 25 }, (_, k) => path(i, j, from + ((to - from) * k) / 24));
        c.beginPath();
        pixels.forEach(([x, y], k) => (k ? c.lineTo(x, y) : c.moveTo(x, y)));
        c.strokeStyle = color;
        c.lineWidth = 1 + 5 * chance;
        c.stroke();
        const [x, y] = pixels[24];
        const [bx, by] = pixels[22];
        const turn = Math.atan2(y - by, x - bx);
        const size = 7 + 4 * chance;
        c.beginPath();
        for (const [away, side] of [[size, 0], [-size * 0.5, size * 0.75], [-size * 0.5, -size * 0.75]])
          c.lineTo(x + away * Math.cos(turn) - side * Math.sin(turn), y + away * Math.sin(turn) + side * Math.cos(turn));
        c.closePath();
        c.fillStyle = color;
        c.fill();
      }
    }
    for (let i = 0; i < 3; i++) {
      for (let j = 0; j < 3; j++) {
        if (chances[3 * i + j] < 0.005) continue;
        const [x, y] = path(i, j, i === j ? 0.5 : 0.42);
        label(c, x, y + 5, percent(chances[3 * i + j]), { align: "center", color: colors.ink });
      }
    }
    STATES.forEach(([name, color], i) => {
      c.beginPath();
      c.arc(...at[i], r, 0, 7);
      c.fillStyle = colors.stage;
      c.fill();
      c.fillStyle = fade(colors[color], i === state ? 0.55 : 0.18);
      c.fill();
      c.strokeStyle = colors[color];
      c.lineWidth = i === state ? 4 : 2;
      c.stroke();
      label(c, at[i][0], at[i][1] + 5, name, { align: "center" });
    });
    if (SPEEDS[speed.value] <= 5 && days > 0 && running) {
      const t = Math.min(1, wait * SPEEDS[speed.value] * 1.6);
      if (t < 1) {
        const [x, y] = path(before, state, t);
        c.beginPath();
        c.arc(x, y, 8, 0, 7);
        c.fillStyle = colors.ink;
        c.fill();
      }
    }

    chart.clear();
    const plot = new Plot(chart, { x: [1, Math.max(100, days)], y: [0, 1], box: [44, 26, -14, -36], log: true });
    const decades = Array.from({ length: 8 }, (_, k) => 10 ** k).filter((v) => v <= plot.x[1]);
    plot.axes({ xs: decades, ys: [0, 0.25, 0.5, 0.75, 1], formatX: (v) => v.toLocaleString("en-US"), formatY: (v) => percent(v), x: "Days", y: "Share of days so far" });
    STATES.forEach(([, color], i) => {
      if (settled) plot.line([[1, settled[i]], [plot.x[1], settled[i]]], colors[color], 1.5, [6, 5]);
      plot.line(history.map((row) => [row[0], row[i + 1]]), colors[color], 2.5);
    });

    const counts = walk.counts();
    const shares = walk.shares();
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, `Day ${days.toLocaleString("en-US")}`), h("th", {}, "Counted"), h("th", {}, "Chance today"), h("th", {}, "In the end"))),
      h("tbody", {}, ...STATES.map(([name, color], i) => h("tr", {},
        h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name),
        h("td", { "data-value": `counted-${i}` }, days ? percent(counts[i] / days, 1) : "–"),
        h("td", { "data-value": `today-${i}` }, percent(shares[i], 1)),
        h("td", { "data-value": `final-${i}` }, settled ? percent(settled[i], 1) : "never settles")))));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) {
        wait += dt;
        const times = Math.floor(wait * SPEEDS[speed.value]);
        if (times > 0 && days < 1e6) {
          wait -= times / SPEEDS[speed.value];
          jump(times);
        }
        if (SPEEDS[speed.value] <= 5) dirty = true;
      }
      if (dirty || graph.dirty || chart.dirty) draw();
      dirty = graph.dirty = chart.dirty = false;
    },
  };
}
