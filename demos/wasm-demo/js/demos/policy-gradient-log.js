// Darts on a line with a hidden reward: how samples alone tell which way the aim has to move.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups, stroke } from "../flat.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { signed } from "../reward-map.js";

const LOW = -5;
const HIGH = 5;
/** Volleys for the histogram. */
const VOLLEYS = 400;
const curve = (count, f) => Array.from({ length: count + 1 }, (_, i) => f(LOW + ((HIGH - LOW) * i) / count));

export function mount(root, { dartRewards, dartSlope, throwDarts }) {
  const main = stage(root, "A line of places with a hidden reward. Darts land around the aim, and each one pulls the aim", "tall");
  legend(root, [["muted", "Reward, unknown to the player"], ["s1", "Where darts land, and the aim"], ["good", "Pull to the right"], ["bad", "Pull to the left"]]);
  const say = caption(root);
  const bar = controls(root);
  const aim = bar.slider("Aim", { min: -4, max: 4, step: 0.05, value: -0.4, format: (v) => signed(v, 1) }, () => fly());
  const spread = bar.slider("Spread", { min: 0.2, max: 1.5, step: 0.05, value: 0.7, format: (v) => v.toFixed(2) }, () => fly());
  const count = bar.slider("Darts at once", { min: 1, max: 100, value: 12 }, () => fly());
  const baseline = bar.toggle("Take the mean reward off first", false, () => fly());
  bar.button("Throw again", () => {
    seed++;
    fly();
  });
  const learn = bar.toggle("Let the darts move the aim", false);
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const small = new View(stage(left, "Mean pull of many other volleys, as a histogram, with the true slope as a line", "low"), { flat: true });
  const out = readouts(side, { reward: "Mean reward at this aim", exact: "True slope", guess: "Mean pull of these darts", wrong: "Volleys that point the wrong way" });

  const view = new View(main, { flat: true });
  const rewards = groups(dartRewards(LOW, HIGH, 201), 1).map(([reward], i) => [LOW + ((HIGH - LOW) * i) / 200, reward]);
  let seed = 1;
  let darts = [];
  let truth = [0, 0];
  let volleys = [];
  let wait = 0;
  let dirty = true;

  const mean = (list) => list.reduce((a, b) => a + b, 0) / list.length;

  function fly() {
    truth = Array.from(dartSlope(aim.value, spread.value));
    const base = baseline.checked ? truth[0] : 0;
    darts = groups(throwDarts(aim.value, spread.value, base, count.value, seed), 3);
    const all = throwDarts(aim.value, spread.value, base, count.value * VOLLEYS, 99);
    volleys = Array.from({ length: VOLLEYS }, (_, v) => {
      let sum = 0;
      for (let i = 0; i < count.value; i++) sum += all[3 * (v * count.value + i) + 2];
      return sum / count.value;
    });
    dirty = true;
  }

  const plotOf = () => new Plot(view, { x: [LOW, HIGH], y: [-4.5, 18], box: [40, 26, -14, -36] });
  draggable(view, () => [plotOf().handle([aim.value, 0], (x) => {
    aim.value = x;
    fly();
  })]);

  function draw() {
    const plot = plotOf();
    const [a, s] = [aim.value, spread.value];
    view.clear();
    plot.axes({ x: "Place", y: "Reward", ys: [0, 5, 10, 15] });
    plot.line(rewards, colors.muted, 2, [6, 5]);
    if (baseline.checked) {
      plot.line([[LOW, truth[0]], [HIGH, truth[0]]], fade(colors.ink, 0.4), 1.5, [2, 5]);
      plot.label(plot.left + 6, plot.py(truth[0]) + 16, "Mean reward", { light: true, color: colors.muted });
    }
    // The bell curve hangs below the line, so that it does not hide the darts.
    plot.band(curve(200, (x) => [x, -3.6 * Math.exp(-0.5 * ((x - a) / s) ** 2) * Math.min(1, 0.5 / s + 0.3), 0]), fade(colors.s1, 0.3));
    plot.line([[a, 0], [a, -4]], colors.s1, 2);
    // One arrow for each pull, all in the same scale.
    const c = view.context;
    const most = Math.max(...darts.map(([, , pull]) => Math.abs(pull)), 1e-9);
    const reach = 0.16 * (plot.right - plot.left);
    for (const [place, reward, pull] of darts) {
      if (place < LOW || place > HIGH) continue;
      const [x, y] = [plot.px(place), plot.py(reward)];
      const color = pull > 0 ? colors.good : colors.bad;
      if (Math.abs(pull) > 0.02 * most) stroke(c, [[x, y], [x + (reach * pull) / most, y]], color, 2, { arrow: true });
      plot.dot([place, reward], 4.5, color);
    }
    plot.dot([a, 0], 9, colors.s1);
    const pull = mean(darts.map(([, , p]) => p));
    stroke(c, [[plot.px(a), plot.py(0) + 14], [plot.px(a) + (reach * 1.6 * pull) / most, plot.py(0) + 14]], pull > 0 ? colors.good : colors.bad, 5, { arrow: true });

    // The histogram has the same scale with and without the baseline, so that both can be compared.
    small.clear();
    const wide = (3.2 * Math.max(truth[0], 3)) / (s * Math.sqrt(count.value));
    const bins = new Array(41).fill(0);
    for (const v of volleys) {
      const i = Math.round(((v - truth[1]) / wide + 1) * 20);
      if (i >= 0 && i <= 40) bins[i]++;
    }
    const hist = new Plot(small, { x: [truth[1] - wide, truth[1] + wide], y: [0, Math.max(...bins) * 1.1], box: [16, 24, -14, -36] });
    hist.axes({ x: "Mean pull of a volley", ys: [], grid: false });
    bins.forEach((n, i) => {
      const middle = truth[1] + (i / 20 - 1) * wide;
      if (n) hist.bar(middle - 0.023 * wide, middle + 0.023 * wide, 0, n, middle > 0 ? colors.good : colors.bad);
    });
    hist.line([[truth[1], 0], [truth[1], Math.max(...bins) * 1.1]], colors.ink, 2, [5, 4]);
    hist.label(hist.px(truth[1]) + 6, hist.top + 6, "True slope", { light: true });

    const wrong = volleys.filter((v) => v * truth[1] < 0).length / VOLLEYS;
    out.set({ reward: truth[0].toFixed(2), exact: signed(truth[1]), guess: signed(pull), wrong: `${Math.round(100 * wrong)}%` });
    if (Math.abs(truth[1]) < 0.05) say("The slope is almost zero here. The aim is at a top, or far away from every hill.");
    else if (baseline.checked) say("Only the difference to the mean counts. Darts with a small reward push the aim away, and the arrows agree more often.");
    else say("Every reward is positive, so every dart pulls the aim to its own side. The better ones only pull a little more.");
  }

  fly();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (learn.checked) {
        wait -= dt;
        if (wait <= 0) {
          wait = 0.25;
          seed++;
          // A step along the mean pull, but never farther than half of the spread.
          const step = 0.25 * spread.value ** 2 * mean(darts.map(([, , p]) => p));
          aim.value = Math.max(-4, Math.min(4, aim.value + Math.max(-0.5 * spread.value, Math.min(0.5 * spread.value, step))));
          fly();
        }
      }
      if (dirty || view.dirty || small.dirty) draw();
      dirty = view.dirty = small.dirty = false;
    },
  };
}
