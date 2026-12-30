// One number of the table on slippery ground, visit after visit, with a learning rate to choose.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { SMALL, drawAgent, drawCells, drawFour, groundOf, layout, namesOf, signed } from "../reward-map.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const { picture, columns, rows } = SMALL;
/** The cell next to the pit, and the step up from there to the cell next to the goal. */
const [PLACE, UP] = [6, 0];
const [VISITS, LATE, DISCOUNT, SLIP] = [200, 100, 0.9, 0.2];

export function mount(root, { OneNumber }) {
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const chart = new View(stage(left, "The number after each visit. Dots show what each visit told the robot", "q-rate"), { flat: true });
  legend(left, [["s1", "The number in the table"], ["muted", "What one visit says"], ["s2", "The true value"]]);
  const view = new View(stage(side, "The small world. The robot stands next to the pit and wants to go up", "small"), { flat: true });
  const out = readouts(side, { exact: "True value", off: "Mean error of the last 100 visits" });
  const say = caption(root);
  const bar = controls(root);
  const rate = bar.slider("Learning rate", { min: 1, max: 100, value: 100, format: (v) => `${v}%` }, () => learn());
  for (const value of [1, 10, 100])
    bar.button(`${value}%`, () => {
      rate.value = value;
      learn();
    });
  const slip = bar.toggle("Slippery ground", true, () => load());

  const cells = groundOf(picture);
  const names = namesOf(cells);
  let number = null;
  let exact = 0;
  let visits = [];
  let dirty = true;

  function load() {
    number?.free();
    number = new OneNumber(picture, PLACE, UP, slip.checked ? SLIP : 0);
    exact = number.exact(DISCOUNT);
    learn();
  }

  function learn() {
    const flat = number.learn(4, VISITS, rate.value / 100, DISCOUNT);
    visits = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    dirty = true;
  }

  function sentence() {
    if (!slip.checked) return rate.value > 60 ? "On firm ground, the same step always ends in the same place. So one visit says everything, and a high rate is best." : "On firm ground, every visit says the same. Being careful only costs time here.";
    if (rate.value > 60) return "The robot believes only its last visit. After one slip into the pit, it thinks that the step up is terrible.";
    if (rate.value > 30) return "Still nervous: each slip into the pit pulls the number down a lot.";
    if (rate.value >= 5) return "The number is a mean of many visits now. A slip pulls it down a little, and the good visits pull it up again.";
    return "Very calm, but slow. After 200 visits, the robot has still not caught up with the truth.";
  }

  function draw() {
    chart.clear();
    const plot = new Plot(chart, { x: [0, VISITS], y: [-1.15, 1.15], box: [46, 26, -14, -40] });
    plot.axes({ x: "Visits to this cell with a step up", y: "Value of the step up", ys: [-1, -0.5, 0, 0.5, 1], formatY: (v) => signed(v, 1) });
    visits.forEach(([target], i) => plot.dot([i + 1, target], 2.4, fade(colors.muted, 0.75), { ring: false }));
    plot.line([[0, exact], [VISITS, exact]], colors.s2, 2, [7, 5]);
    // A number stays the same until the next visit.
    plot.line([[0, 0], ...visits.flatMap(([, value], i) => [[i + 1, i ? visits[i - 1][1] : 0], [i + 1, value]])], colors.s1, 2.2);

    const at = layout(view, columns, rows);
    const c = view.context;
    view.clear();
    drawCells(c, at, cells, new Array(4 * cells.length).fill(0), { names, numbers: false, arrows: false });
    const last = visits.at(-1)[1];
    drawFour(c, at, PLACE, [last, null, null, null], { [UP]: colors.s1 });
    drawAgent(c, [at.middle(PLACE)[0], at.middle(PLACE)[1] + 0.12 * at.side], 0.75 * at.side, { way: UP });

    const late = visits.slice(-LATE);
    out.set({ exact: signed(exact), off: (late.reduce((sum, [, value]) => sum + Math.abs(value - exact), 0) / late.length).toFixed(2) });
    say(sentence());
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
