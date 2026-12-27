// A line through a small dish with the amounts of U and V, and what changes them at one place.

import { View, colors, draggable } from "../view.js";
import { Plot } from "../plot.js";
import { Pixels } from "../pixels.js";
import { barChart } from "../chart.js";
import { DISH_COLORS, NAMED } from "../dish.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const [W, H] = [96, 60];
const KINDS = [["cells", "Dividing cells"], ["stripes", "Stripes"], ["holes", "Holes"]];

export function mount(root, { PatternDish }) {
  const kind = choice(root, "Pattern", KINDS, "cells", () => begin());
  const split = h("div", { class: "pair" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A small dish with a horizontal line and a dot on it. Drag the dot to another place", "photo paint");
  const curves = stage(right, "The amounts of U and V along the line. The dot shows the same place", "photo paint");
  legend(right, [["s1", "U"], ["s2", "V"]]);
  const bar = controls(left);
  const across = bar.slider("Place, left to right", { min: 0, max: W - 1, value: W / 2 }, () => (dirty = true));
  const down = bar.slider("Place, top to bottom", { min: 0, max: H - 1, value: H / 2 }, () => (dirty = true));
  const pause = bar.button("Pause", () => {
    paused = !paused;
    pause.textContent = paused ? "Go on" : "Pause";
  });
  const speed = bar.slider("Speed", { min: 1, max: 20, value: 2, format: (v) => `${60 * v} units per second` });
  bar.button("Start again", () => begin());
  const numbers = readouts(right, { u: "U here", v: "V here", time: "Time" });
  const say = caption(root);
  const chart = barChart(root, { title: "What changes this place, in thousandths per unit of time", format: (v) => v.toFixed(2).replace("-", "−") });

  const view = new View(canvas, { flat: true, fit: [W / 2, H / 2] });
  const plane = new View(curves, { flat: true });
  const picture = new Pixels(W, H);
  const dish = new PatternDish(W, H);
  let time = 0;
  let paused = false;
  let dirty = true;

  function begin() {
    const { feed, kill } = NAMED[kind.value];
    dish.set(feed, kill, 2);
    dish.drops(0, 0, 1);
    // Two drops next to each other, because a perfectly round one would stay round for ever. This
    // one splits along the line.
    for (const x of [-1, 1]) dish.paint(W / 2 + x, H / 2, 5, false);
    time = 0;
    dirty = true;
  }

  const inside = (v, size) => Math.max(0, Math.min(size - 1, Math.floor(v)));
  draggable(view, () => [{
    at: [across.value + 0.5 - W / 2, H / 2 - down.value - 0.5, 0],
    reach: 1e9,
    move: ([x, y]) => {
      [across.value, down.value] = [inside(x + W / 2, W), inside(H / 2 - y, H)];
      dirty = true;
    },
  }]);
  const plot = () => new Plot(plane, { x: [0, W - 1], y: [0, 1], box: [34, 18, -10, -24] });
  draggable(plane, () => [plot().handle([across.value, 0.5], (x) => {
    across.value = inside(x + 0.5, W);
    dirty = true;
  }, 1e9)]);

  function draw() {
    const [x, y] = [across.value, down.value];
    view.clear();
    picture.rgba(dish.picture(DISH_COLORS)).draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    const height = H / 2 - y - 0.5;
    view.line([-W / 2, height, 0], [W / 2, height, 0], "#ffffff", 1.5, { dash: [5, 4] });
    view.dot([x + 0.5 - W / 2, height, 0], 7, colors.s2);
    view.flush();

    const row = dish.row(y);
    const [u, v] = [row.subarray(0, W), row.subarray(W)];
    plane.clear();
    const p = plot();
    p.axes({ xs: [], ys: [0, 0.25, 0.5, 0.75, 1], formatY: String });
    p.label((p.left + p.right) / 2, p.bottom + 16, "along the line", { align: "center", light: true, color: colors.muted });
    p.line([[x, 0], [x, 1]], colors.muted, 1.5, [5, 4]);
    p.line(Array.from(u, (value, i) => [i, value]), colors.s1, 2.5);
    p.line(Array.from(v, (value, i) => [i, value]), colors.s2, 2.5);
    p.dot([x, u[x]], 6, colors.s1);
    p.dot([x, v[x]], 6, colors.s2);

    const [fromU, fromV, reaction, feed, goneU, goneV] = Array.from(dish.changes(x, y), (value) => 1000 * value);
    // Without this, a chart in which nothing happens would show the noise of the last digit.
    const round = (value) => Math.round(100 * value) / 100 + 0;
    const [sumU, sumV] = [fromU - reaction + feed - goneU, fromV + reaction - goneV];
    const rows = [
      { name: "U, neighbors", value: fromU, color: "s1" },
      { name: "U, reaction", value: -reaction, color: "s1" },
      { name: "U, feed", value: feed - goneU, color: "s1" },
      { name: "U, together", value: sumU, color: "s1", active: true },
      { name: "V, neighbors", value: fromV, color: "s2" },
      { name: "V, reaction", value: reaction, color: "s2" },
      { name: "V, removed", value: -goneV, color: "s2" },
      { name: "V, together", value: sumV, color: "s2", active: true },
    ];
    chart.update(rows.map((bar) => ({ ...bar, value: round(bar.value) })));
    numbers.set({ u: u[x].toFixed(3), v: v[x].toFixed(3), time: Math.round(time).toLocaleString("en") });
    say(sentence(v[x], sumV, fromU, reaction));
  }

  function sentence(v, sumV, fromU, reaction) {
    if (v < 0.01) return "There is hardly any V here, so nothing reacts. The feed fills U up to 1.";
    if (Math.abs(sumV) < 0.05) {
      return reaction > 0.5
        ? "The sum is nearly zero, but this place is not at rest. The reaction makes as much V as leaves, and U keeps flowing in."
        : "Hardly anything changes here at the moment.";
    }
    if (sumV > 0) return "V grows here. The reaction makes more of it than what leaves to the outside and to the neighbors.";
    return fromU > 0 && reaction > 0.5
      ? "V shrinks here. The U that is left and what the neighbors send are not enough for the reaction."
      : "V shrinks here.";
  }

  begin();
  return {
    redraw: () => (dirty = plane.dirty = true),
    frame() {
      if (!paused) {
        dish.run(speed.value);
        time += speed.value;
        dirty = true;
      }
      if (dirty || view.dirty || plane.dirty) draw();
      dirty = view.dirty = plane.dirty = false;
    },
  };
}
