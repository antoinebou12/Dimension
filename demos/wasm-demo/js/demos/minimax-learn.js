// Two players who start without a plan and learn from their regrets.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { power } from "../money.js";
import { GAMES, Triangle, gameOptions, percents, signed } from "../games.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const MOST = 1_000_000;
/** Seconds until all rounds are played. The number of rounds grows by the same factor in each second. */
const SECONDS = 14;
const TRAIL = 60;

export function mount(root, { MinimaxMatch, minimaxSolve, minimaxTriangle }) {
  const game = choice(root, "Game", gameOptions, "double", () => start());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "The mixes of the first player in a triangle. The average runs to the best mix, and the mix of the moment jumps around."), { flat: true });
  const triangle = new Triangle(view, minimaxTriangle);
  legend(left, [["s1", "Average so far"], ["s2", "Mix of the moment"], ["ink", "Best mix"]]);
  const chart = new View(stage(right, "The gap to perfect play over the number of rounds, on scales of powers of ten"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const run = row.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  row.button("Start again", () => {
    seed += 1;
    start();
  });
  const out = readouts(root, { rounds: "Rounds", gap: "Gap to perfect play", earned: "First player per round", value: "Value of the game", row: "Average mix", best: "Best mix" });

  let seed = 1;
  let match = null;
  let best = [];
  let value = 0;
  let averages = [];
  let moments = [];
  let gaps = [];
  let running = true;
  let dirty = true;

  function start() {
    match?.free();
    const { payoffs } = GAMES[game.value];
    match = new MinimaxMatch(Float64Array.from(payoffs), 3, seed);
    const all = minimaxSolve(Float64Array.from(payoffs), 3);
    [value, best] = [all[0], [...all.slice(1, 4)]];
    [averages, moments, gaps] = [[], [], []];
    match.play(1);
    note();
  }

  function note() {
    averages.push([...match.average(0)]);
    moments.push([...match.mix(0)]);
    if (moments.length > TRAIL) moments.shift();
    gaps.push([match.rounds, match.gap]);
    dirty = true;
  }

  function draw() {
    const { payoffs, rows } = GAMES[game.value];
    view.clear();
    triangle.draw(payoffs, rows);
    triangle.path(moments, fade(colors.s2, 0.35), 1.5);
    triangle.star(best, colors.ink);
    triangle.path(averages, colors.s1, 3);
    triangle.dot(moments.at(-1), 5, colors.s2);
    triangle.dot(averages.at(-1), 8, colors.s1);

    chart.clear();
    const logs = gaps.filter(([, gap]) => gap > 1e-9).map(([n, gap]) => [n, Math.log10(gap)]);
    const low = Math.min(-2, ...logs.map(([, y]) => y));
    const plot = new Plot(chart, { x: [1, MOST], y: [Math.floor(low), 1], box: [52, 26, -14, -40], log: true });
    const ys = Array.from({ length: 1 - Math.floor(low) + 1 }, (_, i) => Math.floor(low) + i);
    plot.axes({ x: "Rounds", y: "Gap", ys, formatY: power, xs: [1, 100, 10_000, 1_000_000], formatX: (v) => power(Math.log10(v)) });
    plot.clip(() => {
      const first = Math.log10(4);
      plot.line([[1, first], [MOST, first - 3]], colors.muted, 1.5, [6, 5]);
      plot.line(logs, colors.s1, 3);
    });
    plot.label(plot.px(3000), plot.py(Math.log10(4) - Math.log10(3000) / 2) - 12, "4 / √rounds", { color: colors.muted });
    const rounds = match.rounds;
    out.set({
      rounds: rounds.toLocaleString("en-US"), gap: match.gap.toFixed(4), earned: signed(match.earned, 3),
      value: signed(value, 3), row: percents(averages.at(-1)), best: percents(best),
    });
    if (rounds < 200) say("Both players have no plan. After each round, they regret what another action would have earned, and take that action more often.");
    else if (Math.max(...best) > 0.999) say("In this game a single action is best. Both players find it, regret nothing any more and stay there.");
    else if (rounds < MOST) say("The mix of the moment never rests, because each player runs after the other. The average comes closer and closer to the best mix.");
    else say(`After a million rounds, the gap is ${match.gap.toFixed(4)}. Nobody told the players the best mix. They only counted what they had missed.`);
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running && match.rounds < MOST) {
        const goal = Math.min(MOST, Math.ceil(match.rounds * MOST ** (Math.min(dt, 0.05) / SECONDS)));
        match.play(goal - match.rounds);
        note();
      }
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
