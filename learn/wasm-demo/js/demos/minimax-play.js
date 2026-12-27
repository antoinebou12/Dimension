// The reader plays against the computer, which either has a fixed mix or learns.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { barChart } from "../chart.js";
import { GAMES, inText, signed } from "../games.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const { rows: HANDS, payoffs: PAYOFFS } = GAMES.hands;
const MANY = 20;
const WINS = ["Scissors cut paper.", "Paper covers rock.", "Rock breaks scissors."];

export function mount(root, { MinimaxOpponent }) {
  const kind = choice(root, "The computer", [["learns", "It learns from you"], ["best", "It plays the best mix"]], "learns", () => start());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "Your points over the rounds"), { flat: true });
  const bars = barChart(right, { title: "What the computer plans for the next round", format: (v) => `${Math.round(100 * v)}%` });
  const mine = barChart(right, { title: "What you have taken so far", format: (v) => `${Math.round(100 * v)}%` });
  const say = caption(root);
  const row = controls(root);
  HANDS.forEach((hand, i) => row.button(hand, () => play([i])));
  row.button(`Rock ${MANY} times`, () => play(Array(MANY).fill(0)));
  row.button(`In turn, ${MANY} times`, () => play(Array.from({ length: MANY }, (_, i) => (counts[0] + counts[1] + counts[2] + i) % 3)));
  row.button(`At random, ${MANY} times`, () => play(Array.from({ length: MANY }, () => dice.answer(0))));
  row.button("Start again", () => start());
  const out = readouts(root, { rounds: "Rounds", points: "Your points", mean: "Points per round" });

  let opponent = null;
  // The best mix of this game takes all three hands equally often, so it can also play for the reader.
  const dice = new MinimaxOpponent(Float64Array.from(PAYOFFS), 3, false, 77);
  let points = [];
  let counts = [];
  let seed = 1;

  function start() {
    opponent?.free();
    opponent = new MinimaxOpponent(Float64Array.from(PAYOFFS), 3, kind.value === "learns", seed++);
    points = [0];
    counts = [0, 0, 0];
    say("Take rock, paper or scissors. A win is one point, a loss costs one.");
    show();
  }

  function play(hands) {
    let text = "";
    for (const hand of hands) {
      const other = opponent.answer(hand);
      const gain = PAYOFFS[3 * hand + other];
      counts[hand] += 1;
      points.push(points.at(-1) + gain);
      const why = WINS.find((line) => line.startsWith(HANDS[gain > 0 ? hand : other])) ?? "";
      text = `You took ${inText(HANDS[hand])}, the computer took ${inText(HANDS[other])}. ${gain === 0 ? "A draw." : `${why} ${gain > 0 ? "You win." : "You lose."}`}`;
    }
    if (hands.length > 1) {
      const sum = points.at(-1) - points.at(-1 - hands.length);
      text = `${hands.length} rounds brought you ${signed(sum, 0)} points. ${kind.value === "learns"
        ? (sum < -hands.length / 3 ? "The computer has seen the habit and answers it." : "There was not much to learn from.")
        : "Against the best mix, no habit helps and none hurts. Only luck is left."}`;
    }
    say(text);
    show();
  }

  function show() {
    const plan = [...opponent.mix()];
    const top = Math.max(...plan);
    bars.update(HANDS.map((name, i) => ({ name, value: plan[i], color: plan[i] === top && top > 0.4 ? "s2" : "s1" })));
    const all = Math.max(1, points.length - 1);
    mine.update(HANDS.map((name, i) => ({ name, value: counts[i] / all, color: "s3" })));
    out.set({ rounds: points.length - 1, points: signed(points.at(-1), 0), mean: signed(points.at(-1) / all) });
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const high = Math.max(6, ...points.map(Math.abs));
    const plot = new Plot(view, { x: [0, Math.max(20, points.length - 1)], y: [-high * 1.1, high * 1.1], box: [44, 26, -14, -40] });
    plot.axes({ x: "Rounds", y: "Your points" });
    plot.line([[0, 0], [plot.x[1], 0]], colors.muted, 1);
    plot.band(points.map((y, i) => [i, Math.min(0, y), Math.max(0, y)]), fade(points.at(-1) < 0 ? colors.bad : colors.good, 0.14));
    plot.line(points.map((y, i) => [i, y]), colors.s3, 2.5);
    plot.dot([points.length - 1, points.at(-1)], 6, colors.s3);
  }

  start();
  // Somebody with a habit has already played, so that there is something to see.
  play(Array(MANY).fill(0));
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
