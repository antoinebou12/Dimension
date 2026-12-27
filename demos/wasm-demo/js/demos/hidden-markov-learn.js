// Nobody tells the computer about the two dice. It finds them from the numbers alone.

import { View, colors, fade } from "../view.js";
import { Plot, label } from "../plot.js";
import { lineChart } from "../chart.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";

const ROUNDS = 200;
const LENGTHS = [300, 1000, 3000, 10000];
const percent = (x, places = 0) => `${(100 * x).toFixed(places)}%`;

export function mount(root, { CasinoLab }) {
  const view = new View(stage(root, "The chance of each number for both dice: the learned ones as bars, and the true ones as lines", "low"), { flat: true });
  legend(root, [["s1", "Learned die"], ["ink", "True die"]]);
  const say = caption(root);
  const steps = player(root, { label: "Round", interval: 0.05, onChange: () => show() });
  const row = controls(root);
  const length = row.slider("Throws to learn from", { min: 0, max: LENGTHS.length - 1, value: 2, format: (i) => LENGTHS[i].toLocaleString("en-US") }, () => change());
  row.button("New throws", () => {
    seed++;
    change();
  });
  const out = readouts(root, { cheat: "Learned chance to take the loaded die (true: 5%)", stop: "Learned chance to put it back (true: 10%)" });
  const chart = lineChart(root, { title: "How well the model explains the numbers", x: "Rounds", y: "Better than a fair die", height: 220 });

  let seed = 5;
  let models = [];
  let truth = [];

  /** The die with fewer sixes first, because a model does not know which one is the loaded one. */
  const sorted = (flat) => {
    const dice = [Array.from(flat.slice(0, 7)), Array.from(flat.slice(7, 14))];
    return dice.sort((a, b) => a[6] - b[6]);
  };

  function change() {
    const count = LENGTHS[length.value];
    const lab = new CasinoLab(0.05, 0.1, 0.5, count, seed);
    truth = sorted(lab.truth());
    lab.forget(seed);
    // How much more likely than with one fair die, as a logarithm for 100 throws.
    const score = (value) => (100 * (value + count * Math.log(6))) / count;
    const points = [];
    let goal = 0;
    models = [];
    for (let i = 0; i <= ROUNDS; i++) {
      models.push(sorted(lab.model()));
      const [now, real] = lab.logChances();
      points.push([i, score(now)]);
      goal = score(real);
      lab.learn(1);
    }
    lab.free();
    chart.update({ series: [{ name: "Learned", color: "s1", points }, { name: "The true dice", quiet: true, points: points.map(([i]) => [i, goal]) }] });
    steps.setMax(ROUNDS, Math.min(steps.step, ROUNDS));
    show();
  }

  function show() {
    view.dirty = true;
    if (!models.length) return;
    const [fair, loaded] = models[steps.step];
    out.set({ cheat: percent(fair[0], 1), stop: percent(loaded[0], 1) });
    chart.update({ marker: steps.step });
    if (steps.step === 0) say("The first guess is wrong: two dice that are both a bit uneven, and that change all the time.");
    else if (steps.step < 80) say("Each round asks which die was probably in use at each throw, and then counts the numbers of each die again with these chances.");
    else if (length.value === 0) say("300 throws are too few. The model explains them better than the true dice do, because it also learns their luck. Try new throws, and the dice look different.");
    else say("The model now has one die that is almost fair and one with many sixes, and a good idea of how often they change. Nobody told it that there was a loaded die.");
  }

  function draw() {
    view.clear();
    const middle = view.width / 2;
    models[steps.step].forEach((die, k) => {
      const box = k ? [middle + 34, 30, -10, -28] : [46, 30, middle - 12, -28];
      const plot = new Plot(view, { x: [0.5, 6.5], y: [0, 0.62], box });
      plot.axes({ xs: [1, 2, 3, 4, 5, 6], ys: [0, 0.2, 0.4, 0.6], formatY: percent });
      label(view.context, plot.left, 18, k ? "Die with more sixes" : "Die with fewer sixes");
      for (let n = 1; n <= 6; n++) {
        plot.bar(n - 0.36, n + 0.36, 0, die[n], fade(colors.s1, 0.75));
        plot.line([[n - 0.42, truth[k][n]], [n + 0.42, truth[k][n]]], colors.ink, 2.5);
      }
    });
    view.flush();
  }

  change();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
