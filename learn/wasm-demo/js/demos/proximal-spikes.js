// A few spikes that a camera blurred, and the search that finds them again.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";

const PLACES = 120;
const STEPS = 300;
/** Below this difference, a line of the chart ends. */
const DONE = 1e-8;
const SHORT = { fast: "Fast", plain: "Plain", walk: "Over kinks" };
const WAYS = { fast: ["Fast", "s3"], plain: ["Plain", "s1"], walk: ["Walk over the kinks", "s2"] };

export function mount(root, { SpikeLab }) {
  const way = choice(root, "Way", Object.entries(WAYS).map(([id, [name]]) => [id, name]), "fast", () => show());
  const view = new View(stage(root, "The blurred measurement, the real spikes, and the spikes that the search found"), { flat: true });
  legend(root, [["muted", "What the camera saw, and rings for the real spikes"], ["s3", "The answer so far"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.03, onChange: () => show() });
  const row = controls(root);
  const price = row.slider("Price of a spike", { min: 0, max: 30, step: 0.5, value: 5, format: (v) => `${v}%` }, () => change());
  const blur = row.slider("Blur", { min: 0.5, max: 4, step: 0.25, value: 2, format: (v) => `${v} places` }, () => change());
  const noise = row.slider("Noise", { min: 0, max: 3, step: 0.25, value: 0.5, format: (v) => `${v}%` }, () => change());
  row.button("New spikes", () => {
    seed++;
    change();
  });
  const out = readouts(root, { used: "Places that are not 0", real: "Real spikes", miss: "Largest error of a place" });
  const chart = lineChart(root, { title: "How far the value is above the lowest one", x: "Steps", y: "Difference", log: true, height: 230 });

  let seed = 5;
  let truth = [];
  let blurred = [];
  let answers = {};

  function change() {
    const lab = new SpikeLab(PLACES, 6, blur.value, noise.value / 100, seed);
    lab.restart(price.value / 100);
    truth = Array.from(lab.truth());
    blurred = Array.from(lab.blurred());
    const lowest = lab.lowest();
    answers = { fast: [], plain: [], walk: [] };
    const values = [];
    for (let i = 0; i <= STEPS; i++) {
      for (const id of Object.keys(answers)) answers[id].push(lab.answer(id));
      values.push(lab.values());
      lab.step(1);
    }
    lab.free();
    const gap = (i, k) => values[i][k] - lowest;
    const points = (k) => values.map((_, i) => [i, Math.max(gap(i, k), DONE)]).filter(([i]) => i === 0 || gap(i - 1, k) > DONE);
    chart.update({
      series: ["plain", "fast", "walk"].map((id, k) => ({ name: SHORT[id], color: WAYS[id][1], points: points(k) })),
    });
    out.set({ real: truth.filter((v) => v !== 0).length });
    steps.setMax(STEPS, Math.min(steps.step, STEPS));
    show();
  }

  function show() {
    view.dirty = true;
    if (!truth.length) return;
    const answer = answers[way.value][steps.step];
    const used = answer.filter((v) => v !== 0).length;
    out.set({ used: `${used} of ${PLACES}`, miss: digits(Math.max(...answer.map((v, i) => Math.abs(v - truth[i]))), 2) });
    chart.update({ marker: steps.step });
    if (steps.step === 0) say("The search only sees the gray line. It starts with 0 everywhere.");
    else if (way.value === "walk") say("Without the second half of the step, the numbers jump around 0 and never rest there, so every place is used a little.");
    else if (price.value === 0) say("Spikes are free now. The answer fits the noise too, with small numbers almost everywhere.");
    else if (price.value > 20) say("This price is so high that the small spikes disappear and the others are too short.");
    else if (used > 25) say("Many places are still in use. Step by step, the price pushes them to exactly 0.");
    else say("Only a few places are left, and they sit on the real spikes. All others are exactly 0. The price makes each spike a bit too short.");
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [-1, PLACES], y: [-1.15, 1.15], box: [40, 14, -14, -36] });
    plot.axes({ x: "Place", ys: [-1, -0.5, 0, 0.5, 1] });
    plot.line(blurred.map((v, i) => [i, v]), colors.muted, 2);
    const answer = answers[way.value][steps.step];
    const color = colors[WAYS[way.value][1]];
    answer.forEach((v, i) => {
      if (v !== 0) plot.stroke([[plot.px(i), plot.py(0)], [plot.px(i), plot.py(v)]], color, 3);
    });
    const { context: c } = view;
    truth.forEach((v, i) => {
      if (v === 0) return;
      c.beginPath();
      c.arc(plot.px(i), plot.py(v), 6, 0, 7);
      c.strokeStyle = fade(colors.ink, 0.8);
      c.lineWidth = 1.8;
      c.stroke();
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
