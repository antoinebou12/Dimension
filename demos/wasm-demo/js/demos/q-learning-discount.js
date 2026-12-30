// A small prize that is near and a large one that is far. The discount decides where the robot goes.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { beside, drawAgent, drawCells, drawWay, groundOf, layout } from "../reward-map.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const PICTURE = "..........\ng.S......G\n..........";
/** The same way with only one of the prizes at its end. */
const [NEAR, FAR] = ["g.S", "S......G"];
const [COLUMNS, ROWS, START] = [10, 3, 12];
const [LEAST, MOST] = [50, 99];

export function mount(root, { RewardWalk }) {
  const pair = h("div", { class: "pair" });
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  root.append(pair);
  const view = new View(stage(left, "A world with a small prize two steps to the left and a large one seven steps to the right, and the way of the robot", "q-explore"), { flat: true });
  const chart = new View(stage(right, "What both prizes are worth at the start, for each discount. The two curves cross", "q-explore"), { flat: true });
  legend(right, [["s2", "Small prize, 2 steps away"], ["s3", "Large prize, 7 steps away"]]);
  const say = caption(root);
  const bar = controls(root);
  const discount = bar.slider("Discount", { min: LEAST, max: MOST, value: 90, format: (v) => (v / 100).toFixed(2) }, () => learn());
  const out = readouts(root, { near: "Small prize, worth at the start", far: "Large prize, worth at the start", way: "The robot takes" });

  const cells = groundOf(PICTURE);
  /** What a prize is worth at the start, for every discount. */
  const curve = (picture) => {
    const world = new RewardWalk(picture, 1);
    const points = Array.from({ length: 1 + MOST - LEAST }, (_, i) => {
      const four = world.exact((LEAST + i) / 100, 0).slice(4 * world.start, 4 * world.start + 4);
      return [(LEAST + i) / 100, Math.max(...four)];
    });
    world.free();
    return points;
  };
  const [near, far] = [curve(NEAR), curve(FAR)];
  let values = [];
  let way = [];
  let dirty = true;

  function learn() {
    const world = new RewardWalk(PICTURE, 2);
    // Only random steps and firm ground, so that it learns every number.
    world.practice(800, 1, discount.value / 100, 1, 0);
    values = Array.from(world.values());
    way = Array.from(world.bestWay(Float64Array.from(values)));
    if (way.pop() === 1) {
      const four = values.slice(4 * way.at(-1), 4 * way.at(-1) + 4);
      way.push(beside(way.at(-1), four.indexOf(Math.max(...four)), COLUMNS));
    }
    world.free();
    dirty = true;
  }

  const plotOf = () => new Plot(chart, { x: [LEAST / 100, 1], y: [0, 1], box: [44, 26, -14, -40] });
  draggable(chart, () => [plotOf().handle([discount.value / 100, 0.5], (x) => {
    const next = Math.max(LEAST, Math.min(MOST, Math.round(100 * x)));
    if (next === discount.value) return;
    discount.value = next;
    learn();
  }, 400)]);

  function draw() {
    const at = layout(view, COLUMNS, ROWS);
    const c = view.context;
    view.clear();
    const under = () => drawWay(c, at, cells, way, fade(colors.s1, 0.55), Math.max(4, 0.13 * at.side));
    drawCells(c, at, cells, values, { numbers: false, here: START, under });
    const toLarge = cells[way.at(-1)] === "G";
    drawAgent(c, at.middle(START), 0.9 * at.side, { way: toLarge ? 1 : 3 });

    const plot = plotOf();
    const i = discount.value - LEAST;
    chart.clear();
    plot.axes({ x: "Discount", y: "Worth at the start", ys: [0, 0.25, 0.5, 0.75, 1], xs: [0.5, 0.6, 0.7, 0.8, 0.9, 1], formatX: (v) => v.toFixed(1), formatY: (v) => v.toFixed(2) });
    plot.line([[discount.value / 100, 0], [discount.value / 100, 1]], fade(colors.ink, 0.45), 1.5);
    plot.line(near, colors.s2, 2.5);
    plot.line(far, colors.s3, 2.5);
    plot.dot(near[i], 6, colors.s2);
    plot.dot(far[i], 6, colors.s3);

    const [small, large] = [near[i][1], far[i][1]];
    out.set({ near: small.toFixed(2), far: large.toFixed(2), way: toLarge ? "the large prize" : "the small prize" });
    const g = (discount.value / 100).toFixed(2);
    say(large > small
      ? `The large prize is seven steps away. Six steps of waiting leave 1 × ${g}⁶ = ${large.toFixed(2)}, and that is more than ${small.toFixed(2)}. A patient robot walks the long way.`
      : `Six steps of waiting leave only 1 × ${g}⁶ = ${large.toFixed(2)} of the large prize. The small one is worth ${small.toFixed(2)}. An impatient robot takes what is near.`);
  }

  learn();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
