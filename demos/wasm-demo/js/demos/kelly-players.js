// Three groups of players who make the same bets and stake different shares.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { money, percent, power } from "../money.js";
import { caption, controls, digits, h, legend, stage } from "../ui.js";

const PLAYERS = 1000;
/** Lines of single players in each group. */
const SHOWN = 12;
const SECONDS = 9;
const LOWEST = -9;

export function mount(root, { KellyCrowd, kellyShare }) {
  const canvas = stage(root, "Money of players in three groups over the rounds, on a scale of powers of ten", "tall");
  const view = new View(canvas, { flat: true });
  legend(root, [["s3", "Half the Kelly share"], ["s1", "Kelly share"], ["s2", "More than the Kelly share"]]);
  const say = caption(root);
  const row = controls(root);
  const chance = row.slider("Chance to win", { min: 51, max: 90, value: 60, format: (v) => `${v}%` }, () => start());
  const payout = row.slider("A win pays, for 1 staked", { min: 0.5, max: 3, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => start());
  const factor = row.slider("The third group stakes", { min: 1.25, max: 3, step: 0.25, value: 2, format: (v) => `Kelly × ${v}` }, () => start());
  const rounds = row.slider("Rounds", { min: 100, max: 1000, step: 100, value: 300 }, () => start());
  row.button("Other players", () => {
    seed += 1;
    start();
  });
  const body = h("tbody");
  root.append(h("div", { class: "scroll-x" }, h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["Group", "Stake", "Median", "Average", "Has less than at first", "Once had half or less"].map((name) => h("th", { scope: "col" }, name)))),
    body)));

  let seed = 1;
  let crowd = null;
  let list = [];
  let wait = 0;
  let dirty = true;

  function start(part = 0) {
    crowd?.free();
    const best = kellyShare(chance.value / 100, payout.value);
    list = [["Half Kelly", "s3", 0.5], ["Kelly", "s1", 1], [`Kelly × ${factor.value}`, "s2", factor.value]]
      .map(([name, color, times]) => ({ name, color, share: Math.min(1, times * best), history: [] }));
    crowd = new KellyCrowd(chance.value / 100, payout.value, Float64Array.from(list, (g) => g.share), PLAYERS, seed);
    wait = 0;
    note();
    while (crowd.rounds < part * rounds.value) round();
    say(best > 0
      ? "Everybody starts with 100. Thick lines are the median: half of the group has more, half has less. Dashed lines are the average of the group."
      : "This bet has no edge, so the Kelly share is zero and nobody plays.");
    dirty = true;
  }

  function note() {
    list.forEach((group, i) => group.history.push([crowd.rounds, ...crowd.money(i, SHOWN)]));
  }

  function round() {
    crowd.play();
    note();
  }

  function draw() {
    view.clear();
    const decade = (log) => Math.max(LOWEST, (log + Math.log(100)) / Math.LN10);
    let [low, high] = [1, 3];
    for (const { history } of list) {
      for (const [, ...logs] of history) {
        for (const log of logs) {
          const v = decade(log);
          if (v < low) low = v;
          if (v > high) high = v;
        }
      }
    }
    const plot = new Plot(view, { x: [0, rounds.value], y: [low - 0.2, high + 0.3], box: [58, 26, -16, -40] });
    const every = Math.ceil((high - low) / 7);
    const ys = Array.from({ length: 60 }, (_, i) => every * (i - 30)).filter((v) => v >= plot.y[0] && v <= plot.y[1]);
    plot.axes({ x: "Rounds", y: "Money", ys, formatY: power });
    plot.line([[0, 2], [rounds.value, 2]], colors.muted, 1);
    // Lines have at most 400 points, so that long games stay fast.
    const step = Math.ceil(crowd.rounds / 400);
    const line = (history, k) => history.filter((_, i) => i % step === 0 || i === history.length - 1).map((point) => [point[0], decade(point[k])]);
    plot.clip(() => {
      for (const { color, history } of list)
        for (let k = 0; k < SHOWN; k++) plot.line(line(history, 3 + k), fade(colors[color], 0.22), 1);
      for (const { color, history } of list) plot.line(line(history, 2), colors[color], 1.8, [7, 5]);
      for (const { color, history } of list) plot.line(line(history, 1), colors[color], 3.5);
    });
    body.replaceChildren(...list.map(({ name, color, share, history }, i) => {
      const [, median, average] = history.at(-1);
      const [below, half] = crowd.losers(i);
      const cell = (key, text) => h("td", { "data-value": `${key}-${i}` }, text);
      return h("tr", {},
        h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name),
        cell("stake", `${digits(100 * share)}%`), cell("median", money(median)), cell("average", money(average)),
        cell("below", percent(below)), cell("half", percent(half)));
    }));
  }

  start(0.4);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (crowd.rounds < rounds.value) {
        wait += (dt * rounds.value) / SECONDS;
        for (; wait >= 1 && crowd.rounds < rounds.value; wait--) round();
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
