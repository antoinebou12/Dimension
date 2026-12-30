// The whole walk of Levenberg-Marquardt, with the tries that it throws away.

import { colors } from "../../demos/js/view.js";
import { lineChart } from "../../demos/js/chart.js";
import { algorithm, caption, choice, controls, digits, h, legend, player, readouts } from "../../demos/js/ui.js";
import { Fit, KINDS, kindOptions, readTries } from "./fit.js";

const MOST = 60;
const LINES = [
  [0, "find the step for the damping λ"],
  [0, "*if* the sum of squares gets smaller:"],
  [1, "take the step, λ = λ / 10", "Closer to Gauss-Newton"],
  [0, "*else*:"],
  [1, "stay, λ = λ · 10", "Shorter, and more downhill"],
];

export function mount(root, lib) {
  const kind = choice(root, "Curve", kindOptions, "fading", () => {
    fit.show(kind.value);
    steps.restart();
    change();
  });
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "fit-pair" }, left, right));
  const fit = new Fit(left, right, lib, () => change());
  legend(left, [["s1", "Curve now"], ["s3", "Curve that it tries"], ["bad", "Distance to a point"]]);
  legend(right, [["s1", "Height: logarithm of the sum"], ["ink", "Way so far"], ["s3", "Step that is taken"], ["bad", "Step that is thrown away"]]);
  const say = caption(root);
  const steps = player(root, { label: "Try", interval: 1.1, onChange: () => explain() });
  const row = controls(root);
  const first = row.slider("Damping λ at the start", { min: -4, max: 2, step: 0.5, value: -3, format: (v) => digits(10 ** v, 2) }, () => change());
  const [bottom, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, bottom, side));
  const chart = lineChart(bottom, { title: "Sum of squares before each try", x: "Tries", y: "Sum of squares", log: true, height: 220 });
  const mark = algorithm(side, LINES);
  const out = readouts(side, { sum: "Sum of squares", damping: "Damping λ" });

  let tries = [];
  let end = [0, 0];
  let endSum = 0;

  function change() {
    tries = readTries(fit.fit.tries(...fit.start, 10 ** first.value, MOST));
    // The ground is flat at the end, and tries that change nothing are only rounding.
    while (tries.length && !tries.at(-1).taken && Math.hypot(...tries.at(-1).step) < 1e-6) tries.pop();
    const last = tries.at(-1);
    end = !last ? fit.start : last.taken ? last.at.map((v, i) => v + last.step[i]) : last.at;
    endSum = fit.fit.sumOfSquares(...end);
    steps.setMax(tries.length);
    explain();
  }

  function explain() {
    fit.dirty = true;
    if (!fit.fit) return;
    const now = Math.min(steps.step, tries.length);
    const one = tries[now];
    const sum = one?.sum ?? endSum;
    LINES.forEach((line, i) => (line[3] = !!one && [true, one.taken, one.taken, !one.taken, !one.taken][i]));
    mark(true);
    out.set({ sum: digits(sum), damping: one ? digits(one.damping, 2) : "–" });
    chart.update({ marker: now, series: [{ name: "Sum", color: "s1", points: [...tries.map((t, i) => [i, t.sum]), [tries.length, endSum]] }] });
    if (!one) {
      const thrown = tries.filter((t) => !t.taken).length;
      const tail = kind.value === "wave" ? " It may be only the lowest place of this valley, so try other starts." : "";
      return say(`Done after ${tries.length} tries, and ${thrown} of them ${thrown === 1 ? "was" : "were"} thrown away. The ground is flat here.${tail}`);
    }
    if (!one.taken) return say("This step ends at a place that is higher, or not on the picture at all. It is thrown away, and ten times more damping makes the next one shorter.");
    return say(one.damping < 1e-3 ? "The step goes down. The damping is so small that this is almost a pure step of Gauss-Newton." : "The step goes down, so it is taken. The damping gets ten times smaller, and the next step may be longer.");
  }

  function draw() {
    const { map } = fit;
    const now = Math.min(steps.step, tries.length);
    const one = tries[now];
    const place = one?.at ?? end;
    const curves = [[...place, colors.s1]];
    if (one) curves.push([one.at[0] + one.step[0], one.at[1] + one.step[1], one.taken ? colors.s3 : colors.bad, [6, 6]]);
    fit.drawCurves(curves, KINDS[kind.value].formula);
    fit.drawGround();
    fit.way([...tries.map((t) => t.at), end], now);
    if (one) {
      fit.drawSteps(place, colors.s2);
      fit.drawStep(one);
    }
    map.dot([...place, 0], 7, colors.ink, { lift: 9 });
    map.text([...fit.start, 0], "Start", { dx: 10, dy: -9 });
    map.flush();
  }

  fit.show(kind.value);
  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (fit.dirty) draw();
      fit.dirty = false;
    },
  };
}
