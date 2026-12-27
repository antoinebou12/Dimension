// A table of payoffs, what each mix of actions guarantees, and the best mix.

import { View, colors, draggable } from "../view.js";
import { barChart } from "../chart.js";
import { GAMES, Triangle, gameOptions, inText, percents, signed } from "../games.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const MOST = 9;

export function mount(root, { minimaxAnswers, minimaxSolve, minimaxTriangle }) {
  const game = choice(root, "Game", gameOptions, "double", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "A triangle of all mixes of your three actions. Darker green means that the mix guarantees more."), { flat: true });
  const triangle = new Triangle(view, minimaxTriangle);
  legend(left, [["s2", "Your mix"], ["ink", "Best mix"]]);

  const inputs = Array.from({ length: 9 }, () => h("input", { type: "number", style: "border-color: var(--border)", min: -MOST, max: MOST, step: 1, oninput: () => read() }));
  const heads = [0, 1, 2].map(() => h("th", { scope: "col", class: "wide" }));
  const sides = [0, 1, 2].map(() => h("th", { scope: "row" }));
  right.append(h("div", { class: "number-grids" }, h("table", { class: "number-grid" },
    h("caption", {}, "What you get. The other player pays it."),
    h("thead", {}, h("tr", {}, h("th", {}, "You ↓ Other →"), ...heads)),
    h("tbody", {}, ...sides.map((side, i) => h("tr", {}, side, ...inputs.slice(3 * i, 3 * i + 3).map((input) => h("td", {}, input))))))));
  const bars = barChart(right, { title: "Your average payoff with this mix", format: (v) => signed(v) });
  const say = caption(root);
  const row = controls(root);
  const parts = [0, 1].map((k) => row.slider(`Part ${k + 1}`, { min: 0, max: 100, value: 34, format: (v) => `${v}%` }, () => slide(k)));
  row.button("Best mix", () => {
    own = [...best.row];
    show();
  });
  const names = parts.map(({ input }) => input.labels[0].firstChild);
  const out = readouts(root, { value: "Value of the game", sure: "Your mix guarantees", row: "Your best mix", column: "Best mix of the other" });

  let payoffs = [];
  let own = [0.7, 0.15, 0.15];
  let best = { value: 0, row: [], column: [] };

  function load() {
    const { rows, columns, payoffs: numbers } = GAMES[game.value];
    heads.forEach((head, j) => (head.textContent = columns[j]));
    sides.forEach((side, i) => (side.textContent = rows[i]));
    inputs.forEach((input, k) => {
      input.value = numbers[k];
      input.setAttribute("aria-label", `You ${rows[Math.floor(k / 3)]}, other ${columns[k % 3]}`);
    });
    names.forEach((name, k) => (name.textContent = `You take ${inText(rows[k])}`));
    read();
  }

  function read() {
    // An empty field counts as zero while somebody types.
    payoffs = inputs.map((input) => Math.max(-MOST, Math.min(MOST, Number(input.value) || 0)));
    const all = minimaxSolve(Float64Array.from(payoffs), 3);
    best = { value: all[0], row: all.slice(1, 4), column: all.slice(4) };
    show();
  }

  function slide(k) {
    const value = parts[k].value / 100;
    // The other two parts share the rest as before.
    const rest = own.reduce((sum, part, i) => (i === k ? sum : sum + part), 0);
    own = own.map((part, i) => (i === k ? value : (1 - value) * (rest > 0 ? part / rest : 0.5)));
    show();
  }

  function show() {
    const { columns } = GAMES[game.value];
    parts.forEach((slider, k) => (slider.value = Math.round(100 * own[k])));
    const answers = [...minimaxAnswers(Float64Array.from(payoffs), 3, Float64Array.from(own))];
    const sure = Math.min(...answers);
    const worst = answers.indexOf(sure);
    bars.update(answers.map((value, j) => ({ name: `Other: ${columns[j]}`, value, color: j === worst ? "s2" : "s1", active: j === worst })));
    out.set({ value: signed(best.value, 3), sure: signed(sure, 3), row: percents(best.row), column: percents(best.column) });
    if (best.value - sure < 0.005) {
      const pure = Math.max(...best.row) > 0.999 && Math.max(...best.column) > 0.999;
      say(pure
        ? "This is the best mix, and it is a single action. Both players can tell their plan, and nobody wants to change."
        : "This is the best mix. The other player cannot push you below the value of the game, even if your plan is known.");
    } else say(`Someone who knows your mix takes ${inText(columns[worst])}. Then you get ${signed(sure)} on average, and the best mix would guarantee ${signed(best.value)}.`);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    triangle.draw(payoffs, GAMES[game.value].rows);
    triangle.star(best.row, colors.ink);
    triangle.dot(own, 9, colors.s2);
  }

  draggable(view, () => [triangle.handle(own, (mix) => {
    own = mix;
    show();
  })]);
  load();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
