// How a limit becomes a price, for a single number.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups } from "../flat.js";
import { caption, controls, digits, legend, player, readouts, stage } from "../ui.js";

const [LOW, HIGH] = [0, 3.4];
const COUNT = 160;

export function mount(root, { limitRounds, limitToll }) {
  const view = new View(stage(root, "A valley with its lowest point beyond a limit. The price for the limit bends the curve, until its lowest point is at the limit", "low"), { flat: true });
  legend(root, [["muted", "Cost alone"], ["s2", "What the limit costs"], ["s1", "Both together"]]);
  const say = caption(root);
  const steps = player(root, { label: "Round", interval: 0.9, onChange: () => (dirty = true) });
  const bar = controls(root);
  const wish = bar.slider("Lowest point of the cost", { min: 0.5, max: 3, step: 0.1, value: 2.5, format: (v) => v.toFixed(1) }, () => plan());
  const limit = bar.slider("Limit", { min: 0.5, max: 3, step: 0.1, value: 1.5, format: (v) => v.toFixed(1) }, () => plan());
  const penalty = bar.slider("First penalty", { min: 0.5, max: 10, step: 0.5, value: 1, format: (v) => v.toFixed(1) }, () => plan());
  const out = readouts(root, { place: "Place", over: "Over the limit by", price: "Price", penalty: "Penalty" });

  let rows = [];
  let dirty = true;

  function plan() {
    rows = groups(limitRounds(wish.value, limit.value, penalty.value, 60), 3);
    // Nothing happens any more after the last change.
    const last = rows.findLastIndex((row, i) => i && Math.abs(row[0] - rows[i - 1][0]) + Math.abs(row[1] - rows[i - 1][1]) > 1e-4);
    rows = rows.slice(0, Math.max(2, last + 1));
    steps.setMax(rows.length - 1);
    dirty = true;
  }

  function draw() {
    const [place, price, steep] = rows[Math.min(steps.step, rows.length - 1)];
    const xs = Array.from({ length: COUNT + 1 }, (_, i) => LOW + ((HIGH - LOW) * i) / COUNT);
    const cost = (x) => 0.5 * (x - wish.value) ** 2;
    const tolls = limitToll(price, steep, Float64Array.from(xs, (x) => x - limit.value));
    const plot = new Plot(view, { x: [LOW, HIGH], y: [-1, 4], box: [40, 18, -14, -36] });
    view.clear();
    view.context.fillStyle = fade(colors.bad, 0.12);
    view.context.fillRect(plot.px(limit.value), plot.top, plot.right - plot.px(limit.value), plot.bottom - plot.top);
    plot.axes({ x: "The number that we look for", y: "Cost" });
    plot.clip(() => {
      plot.line(xs.map((x) => [x, cost(x)]), colors.muted, 2, [6, 5]);
      plot.line(xs.map((x, i) => [x, tolls[i]]), colors.s2, 2);
      plot.line(xs.map((x, i) => [x, cost(x) + tolls[i]]), colors.s1, 3);
    });
    plot.label(plot.px(limit.value) + 6, plot.top + 14, "Not allowed", { color: colors.muted });
    const [toll] = limitToll(price, steep, Float64Array.of(place - limit.value));
    plot.dot([place, cost(place) + toll], 8, colors.s1);
    const over = place - limit.value;
    out.set({ place: place.toFixed(3), over: over > 5e-4 ? over.toFixed(3) : "0", price: digits(price), penalty: digits(steep) });
    const before = rows[steps.step - 1];
    if (steps.step === 0) say("The ball is at the lowest point of the cost alone.");
    else if (over <= 5e-4) say(price > 1e-4 ? "The lowest point is at the limit now, and the price is as large as the slope of the cost there." : "The lowest point of the cost is allowed, so the limit costs nothing.");
    else if (before[1] !== price) say("The ball paid for being over the limit. This payment becomes the new price, so the curve changes.");
    else say("The ball rolls to the lowest point of the curve. It is still over the limit.");
  }

  plan();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
