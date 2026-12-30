// One step of Levenberg-Marquardt for every damping: from the jump of Gauss-Newton to a short step downhill.

import { colors } from "../../demos/js/view.js";
import { caption, choice, controls, digits, h, legend, readouts } from "../../demos/js/ui.js";
import { Fit, KINDS, kindOptions, readTries } from "./fit.js";

export function mount(root, lib) {
  const kind = choice(root, "Curve", kindOptions, "fading", () => {
    fit.show(kind.value);
    change();
  });
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "fit-pair" }, left, right));
  const fit = new Fit(left, right, lib, () => change());
  legend(left, [["s1", "Curve now"], ["s3", "Curve after the step"], ["bad", "Distance to a point"]]);
  legend(right, [["s1", "Height: logarithm of the sum"], ["s2", "Ends of the steps for every damping"], ["s3", "Step for this damping"]]);
  const row = controls(root);
  const damping = row.slider("Damping λ", { min: -3, max: 3, step: 0.05, value: -0.5, format: (v) => digits(10 ** v, 2) }, () => change());
  const say = caption(root);
  const out = readouts(root, { sum: "Sum of squares now", next: "After the step" });

  let one = null;

  function change() {
    [one] = readTries(fit.fit.tries(...fit.start, 10 ** damping.value, 1));
    fit.dirty = true;
    out.set({ sum: one ? digits(one.sum) : digits(fit.fit.sumOfSquares(...fit.start)), next: one ? digits(one.next) : "–" });
    if (!one) return say("The ground is flat here, so there is no step.");
    const [jump, now] = [fit.fit.stepsFor(...fit.start, new Float64Array([1e-6])), Math.hypot(...one.step)];
    const share = now / Math.hypot(jump[0], jump[1]);
    const what = share > 0.95 ? "Almost no damping. This is the jump of Gauss-Newton: it goes to the lowest place of the bowl that fits the ground here."
      : share < 0.12 ? "Strong damping. The step is short and goes almost straight downhill."
      : "The damping makes the step shorter, and turns it from the jump towards the steepest way down.";
    say(`${what} ${one.taken ? "The sum gets smaller, so the step is taken." : "The sum gets larger, so this step is not taken. More damping helps."}`);
  }

  function draw() {
    const { map, start } = fit;
    const curves = [[...start, colors.s1]];
    if (one) curves.push([start[0] + one.step[0], start[1] + one.step[1], one.taken ? colors.s3 : colors.bad, [6, 6]]);
    fit.drawCurves(curves, KINDS[kind.value].formula);
    fit.drawGround();
    if (one) {
      const [jump] = fit.drawSteps(start, colors.s2);
      if (fit.covers(jump)) {
        map.dot([...jump, 0], 4.5, colors.s2, { lift: 7 });
        map.text([...jump, 0], "Gauss-Newton", { dx: 9, dy: 17, color: colors.s2 });
      }
      fit.drawStep(one);
    }
    map.dot([...start, 0], 7, colors.ink, { lift: 9 });
    map.text([...start, 0], "Now", { dx: 10, dy: -9 });
    map.flush();
  }

  fit.show(kind.value);
  change();
  return {
    redraw: draw,
    frame() {
      if (fit.dirty) draw();
      fit.dirty = false;
    },
  };
}
