// Five sorting algorithms race on the same list, one step at a time.

import { colors } from "../view.js";
import { barChart } from "../chart.js";
import { choice, controls, h, legend, player, readouts } from "../ui.js";
import { groups, sheet } from "../flat.js";

const METHODS = [
  ["insertion", "Insertion sort"], ["heap", "Heapsort"], ["merge", "Merge sort"],
  ["quick", "Quicksort"], ["radix", "Radix sort"],
];

export function mount(root, { sortInput, sortSteps }) {
  const order = choice(root, "Order at the start",
    [["random", "Random"], ["sorted", "Sorted"], ["reversed", "Reversed"], ["few", "Few different"]], "random", () => build());
  const grid = h("div", { class: "triple" });
  root.append(grid);
  const lanes = METHODS.map(([id, name]) => {
    const cell = h("div", {}, h("h3", {}, name));
    grid.append(cell);
    const view = sheet(cell, `A list of bars while ${name} puts them in order`, "lane");
    return { id, view, numbers: readouts(cell, { [`${id}-compared`]: "Compared", [`${id}-moved`]: "Moved" }) };
  });
  const total = h("div");
  grid.append(total);
  const chart = barChart(total, { title: "Steps until the list is sorted", format: String });
  legend(root, [["s1", "The two that it compares"], ["s2", "Just moved here"], ["s3", "Sorted"]]);
  const steps = player(root, { label: "Step", interval: 0.012, onChange: () => (dirty = true) });
  const bar = controls(root);
  const count = bar.slider("Number of bars", { min: 8, max: 64, value: 40 }, () => build());
  let dirty = true;

  function build() {
    const list = sortInput(order.value, count.value, 1);
    for (const lane of lanes) {
      lane.steps = groups(sortSteps(lane.id, list), 3);
      lane.list = list;
      lane.at = Infinity; // The next draw starts from the beginning.
    }
    chart.update(lanes.map((lane, i) => ({ name: METHODS[i][1], value: lane.steps.length })));
    steps.restart();
    steps.setMax(Math.max(...lanes.map((lane) => lane.steps.length)));
    dirty = true;
  }

  /** Repeats the steps up to `step` on the bars. */
  function replay(lane, step) {
    if (step < lane.at) Object.assign(lane, { bars: [...lane.list], at: 0, compared: 0, moved: 0 });
    for (; lane.at < step; lane.at++) {
      const [kind, place, item] = lane.steps[lane.at];
      if (kind) lane.bars[place] = item;
      kind ? lane.moved++ : lane.compared++;
    }
  }

  function draw(lane) {
    const { view, steps: all, id } = lane;
    const step = Math.min(steps.step, all.length);
    replay(lane, step);
    const [kind, a, b] = all[step - 1] ?? [];
    const c = view.context;
    const wide = (view.width - 12) / lane.bars.length;
    view.clear();
    lane.bars.forEach((item, i) => {
      const high = 3 + (item / 65535) * (view.height - 16);
      let color = step === all.length ? colors.s3 : colors.shape;
      if (step < all.length && kind === 0 && (i === a || i === b)) color = colors.s1;
      if (step < all.length && kind === 1 && i === a) color = colors.s2;
      c.fillStyle = color;
      c.fillRect(6 + i * wide, view.height - 6 - high, Math.max(1, wide - 1.5), high);
    });
    lane.numbers.set({ [`${id}-compared`]: lane.compared, [`${id}-moved`]: lane.moved });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      for (const lane of lanes) {
        draw(lane);
        lane.view.dirty = false;
      }
      dirty = false;
    },
  };
}
