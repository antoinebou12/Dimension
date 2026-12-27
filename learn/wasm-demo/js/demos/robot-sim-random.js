// Choose a stiffness by practice in a simulator: on one perfect model, or on many random arms.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { barChart } from "../chart.js";
import { groups } from "../fields.js";
import { caption, controls, legend, stage } from "../ui.js";

const DEG = 180 / Math.PI;
const CHOICES = Array.from({ length: 12 }, (_, i) => Math.round(8 * (450 / 8) ** (i / 11)));
/** Arms for the test after the practice. Nobody has seen them before. */
const FRESH = 30;

export function mount(root, { ArmPractice }) {
  const view = new View(stage(root, "The error of each arm for each stiffness", ""), { flat: true });
  legend(root, [["muted", "One random arm for each line"], ["s1", "Average of the random arms"], ["s2", "The arm of the file"]]);
  const say = caption(root);
  const bar = controls(root);
  const spread = bar.slider("How different the arms are", { min: 0, max: 100, step: 5, value: 100, format: (v) => `${v}%` }, () => start());
  const count = bar.slider("Number of arms", { min: 1, max: 40, value: 20 }, () => start());
  bar.button("Practice with other arms", () => {
    seed++;
    start();
  });
  const chart = barChart(root, { title: `Typical error on ${FRESH} new arms, for the stiffness that each practice has chosen`, format: (v) => `${v.toFixed(1)}°` });

  const practice = new ArmPractice();
  const fresh = groups(practice.arms(FRESH, 1, 1000), 3);
  /** Results that are known already, because the same arm comes back often. */
  const known = new Map();
  let seed = 1;
  let arms = [];
  let work = [];
  let dirty = true;

  const key = (stiffness, arm) => `${stiffness} ${arm.join(" ")}`;
  const miss = (stiffness, arm) => known.get(key(stiffness, arm));
  const FILE = [0, 1, 0];

  function start() {
    arms = groups(practice.arms(count.value, spread.value / 100, seed), 3);
    if (known.size > 20000) known.clear();
    // All stiffnesses of one arm after the other, so that whole lines appear.
    work = [FILE, ...arms].flatMap((arm) => CHOICES.map((k) => [k, arm])).filter(([k, arm]) => !known.has(key(k, arm)));
    dirty = true;
  }

  const average = (stiffness, list) => list.reduce((sum, arm) => sum + miss(stiffness, arm), 0) / list.length;
  const best = (list) => CHOICES.reduce((a, b) => (average(b, list) < average(a, list) ? b : a));
  const ready = (list) => list.every((arm) => CHOICES.every((k) => known.has(key(k, arm))));

  /** Computes for a few milliseconds. Returns whether something new is known. */
  function practiceMore(milliseconds) {
    if (!work.length) return false;
    const end = performance.now() + milliseconds;
    while (work.length && performance.now() < end) {
      const [k, arm] = work.shift();
      if (!known.has(key(k, arm))) known.set(key(k, arm), DEG * practice.miss(k, ...arm));
      // After the practice comes the test of both choices.
      if (!work.length && ready(arms)) {
        for (const chosen of [best([FILE]), best(arms)]) for (const other of fresh) if (!known.has(key(chosen, other))) work.push([chosen, other]);
      }
    }
    return true;
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [CHOICES[0], CHOICES.at(-1)], y: [0, 28], box: [44, 28, -16, -40], log: true });
    plot.axes({ x: "Stiffness of the controller in N·m/rad", y: "Typical error in degrees", xs: [10, 20, 50, 100, 200, 400] });
    const line = (list) => CHOICES.map((k) => [k, average(k, list)]);
    plot.clip(() => {
      for (const arm of arms) if (ready([arm])) plot.line(line([arm]), fade(colors.muted, 0.45), 1.2);
      if (ready([FILE])) plot.line(line([FILE]), colors.s2, 3);
      if (ready(arms)) plot.line(line(arms), colors.s1, 3.5);
    });
    const mark = (list, color, up) => {
      const k = best(list);
      plot.dot([k, average(k, list)], 7, color);
      plot.label(Math.min(plot.px(k), plot.right - 45), plot.py(average(k, list)) + (up ? -16 : 24), `best: ${k}`, { align: "center", color });
    };
    if (ready([FILE])) mark([FILE], colors.s2, true);
    if (ready(arms)) mark(arms, colors.s1, false);

    const done = ready(arms) && ready([FILE]);
    if (!done) {
      say("The simulator tries each stiffness on each arm.");
      return;
    }
    const [alone, many] = [best([FILE]), best(arms)];
    const tested = [alone, many].every((k) => fresh.every((arm) => known.has(key(k, arm))));
    chart.update([[`One model: ${alone}`, alone, "s2"], [`Random arms: ${many}`, many, "s1"]].map(([name, k, color]) => ({ name, color, value: tested ? average(k, fresh) : NaN })));
    if (alone === many) say("All arms are nearly the same here, so both practices choose the same stiffness.");
    else say(`On the arm of the file, a stiffer controller is always better, so practice there chooses ${alone}. On the random arms, stiff controllers start to shake when there is a delay. The best average is at ${many}.`);
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (practiceMore(4) || dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
