// How long should a step be? Both conditions of Wolfe on a curve, and what BFGS learns from the step.

import { View, colors, draggable, fade } from "../view.js";
import { groups } from "../fields.js";
import { Plot } from "../plot.js";
import { Ellipses } from "../ellipses.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";

/** A line across the landscape with three dips. */
const LINE = ["hills", -2.3, -1.4, 0.55];
const FAR = 4.6;
const HEIGHTS = [-1.75, 0.85];
const SAMPLES = 460;

export function mount(root, { WolfeLine }) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new View(stage(left, "Height of the ground along the direction of a step, and the lengths that fulfill both conditions", "tall"), { flat: true });
  legend(left, [["s2", "1: the end must be below this line"], ["s1", "2: slope at the end"], ["s3", "Lengths that fulfill both"], ["muted", "What the line search tries, starting with your length"]]);
  const say = caption(left);
  const shapes = new Ellipses(new View(stage(side, "The curvature that BFGS believed in before the step, and the one that it learns from it", "low"), { flat: true, fit: [1.3, 1] }));
  legend(side, [["muted", "Curvature before the step"], ["s1", "Learned from this step"]]);
  const out = readouts(side, { fall: "1: low enough", flat: "2: flat enough", along: "Change of the slope along the step" });
  const row = controls(root);
  const length = row.slider("Length of the step", { min: 0.05, max: FAR, step: 0.05, value: 0.5, format: (v) => v.toFixed(2) }, () => change());
  const fall = row.slider("Condition 1, part of the promise", { min: 0, max: 0.6, step: 0.05, value: 0.1, format: (v) => digits(Math.max(v, 1e-4)) }, () => change());
  const flatten = row.slider("Condition 2, part of the slope", { min: 0.1, max: 0.95, step: 0.05, value: 0.5, format: (v) => digits(v) }, () => change());

  const line = new WolfeLine(...LINE);
  let samples = [];
  let end = null;
  let tried = [];

  const part = () => Math.max(1e-4, fall.value);
  /** What is at the end of a step of this length. */
  const at = (t) => {
    // Three places from 0 to twice the length, and the second one is the end.
    const [, height, slope, falls, flattens] = line.line(2 * t, 3, part(), flatten.value).subarray(5, 10);
    return { height, slope, falls: falls === 1, flattens: flattens === 1 };
  };

  function change() {
    samples = groups(line.line(FAR, SAMPLES, part(), flatten.value), 5);
    end = at(length.value);
    tried = Array.from(line.search(length.value, part(), flatten.value));
    const [a, b, c, along] = line.learn(length.value);
    const way = [Math.cos(LINE[3]), Math.sin(LINE[3])];
    shapes.show({ before: { curvature: [1, 0, 1], color: "muted", dash: [5, 5] }, learned: { curvature: along > 0 ? [a, b, c] : [NaN, NaN, NaN], color: "s1" } }, { along: way });
    const yes = (good) => (good ? "yes" : "no");
    out.set({ fall: yes(end.falls), flat: yes(end.flattens), along: digits(along, 2).replace("-", "−") });
    if (along <= 0) say("Condition 2 fails: at the end, the ground goes down even more steeply than at the start. That is a hilltop shape, and no ellipse can explain it. BFGS learns nothing from such a step.");
    else if (!end.flattens) say(end.slope < 0 ? "Condition 2 fails: the ground still goes down steeply at the end, so a longer step would be better." : "Condition 2 fails: the ground goes up steeply at the end, so the step went too far.");
    else if (!end.falls) say("Condition 1 fails: the end is not low enough for such a long step.");
    else say("Both conditions hold. The slope at the end is flatter than at the start, so the ground bends up along the step, and BFGS learns how much.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [0, FAR], y: HEIGHTS, box: [46, 28, -14, -42] });
    plot.axes({ x: "Length of the step", y: "Height" });
    // Pieces of the axis where both conditions hold.
    const good = samples.map(([, , , a, b]) => a === 1 && b === 1);
    plot.clip(() => {
      for (let i = 0; i < samples.length; i++) {
        if (!good[i]) continue;
        let k = i;
        while (good[k + 1]) k++;
        plot.bar(samples[i][0], samples[k][0], HEIGHTS[0], HEIGHTS[1], fade(colors.s3, 0.18));
        plot.stroke([[plot.px(samples[i][0]), plot.bottom - 3], [plot.px(samples[k][0]), plot.bottom - 3]], colors.s3, 6);
        i = k;
      }
      const [, height, slope] = samples[0];
      plot.line([[0, height], [FAR, height + part() * slope * FAR]], colors.s2, 2, [7, 6]);
      plot.line(samples.map(([t, v]) => [t, v]), colors.ink, 3);
      const t = length.value;
      const reach = 0.42 / Math.hypot(1, end.slope);
      plot.line([[t - reach, end.height - reach * end.slope], [t + reach, end.height + reach * end.slope]], colors.s1, 4);
    });
    plot.dot([0, samples[0][1]], 5, colors.ink);
    plot.label(plot.px(0) + 9, plot.py(samples[0][1]) - 8, "Start");
    tried.slice(1).forEach((t, i) => {
      const last = i === tried.length - 2;
      const color = last ? colors.s3 : colors.muted;
      const { height, slope } = at(t);
      const side = slope > 0 ? 1 : -1; // Below the curve.
      plot.dot([t, height], last ? 6 : 4.5, color);
      plot.label(plot.px(t) + 9 * side, plot.py(height) + 18, last ? `${i + 2}, taken` : String(i + 2), { align: side > 0 ? "left" : "right", color });
    });
    plot.dot([length.value, end.height], 7, colors.s1);
    plot.label(plot.px(length.value), plot.py(end.height) - 14, tried.length > 1 ? "1" : "1, taken", { align: "center", color: colors.s1 });
  }

  draggable(view, () => {
    const plot = new Plot(view, { x: [0, FAR], y: HEIGHTS, box: [46, 28, -14, -42] });
    return [plot.handle([length.value, end.height], (t) => {
      length.value = Math.max(0.05, Math.min(FAR, t));
      change();
    }, 1e9)];
  });
  change();
  return {
    redraw() {
      draw();
      shapes.draw();
    },
    frame(dt) {
      shapes.tick(dt);
      if (view.dirty) draw();
      if (shapes.view.dirty) shapes.draw();
      view.dirty = shapes.view.dirty = false;
    },
  };
}
