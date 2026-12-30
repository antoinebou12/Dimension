// Mohr's circle for a pull and a shear at the same time, and the direction in which a block cracks.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";

/** Half of the width of the picture for the circle, in MPa, and the middle and half size of the block in the same unit. */
const [WIDE, BLOCK, HALF] = [250, 158, 46];

export function mount(root, { fractureCriterion }) {
  const canvas = stage(root, "Mohr's circle on the left, and a block with its crack on the right", "wide");
  const bar = controls(root);
  const format = (v) => `${v} MPa`;
  const sigma = bar.slider("Pull σ", { min: -80, max: 120, value: 40, format }, () => draw());
  const tau = bar.slider("Shear τ", { min: 0, max: 90, value: 45, format }, () => draw());
  const limit = bar.slider("Limit", { min: 40, max: 140, value: 85, format }, () => draw());
  bar.button("Only pull", () => put(95, 0));
  bar.button("Only shear", () => put(0, 60));
  const numbers = readouts(root, { s1: "Strongest pull", s2: "Weakest pull", vm: "Stress of von Mises", angle: "Angle of the crack", status: "The block" });
  const say = caption(root);
  const view = new View(canvas, { flat: true, target: [10, 0, 0], fit: [WIDE, 112] });

  function put(pull, shear) {
    [sigma.value, tau.value] = [pull, shear];
    draw();
  }

  function draw() {
    view.dirty = false;
    const [s1, s2, vm, radius, angle, breaks] = fractureCriterion(sigma.value, tau.value, limit.value);
    const tilt = Math.abs(angle);
    numbers.set({
      s1: `${digits(s1)} MPa`,
      s2: `${digits(s2)} MPa`,
      vm: `${digits(vm)} MPa`,
      angle: `${digits(tilt)}°`,
      status: breaks ? "breaks" : "holds",
    });
    say(breaks
      ? `The block breaks: ${digits(vm)} MPa are above the limit of ${limit.value} MPa. The crack runs at a right angle to the strongest pull.`
      : `The block holds: ${digits(vm)} MPa are below the limit of ${limit.value} MPa. The dashed line shows where it would crack.`);
    const line = breaks ? colors.s2 : colors.s1;

    view.clear();
    // The circle, with σ to the right and τ upwards. Its middle is at half of the pull.
    const left = -105;
    const at = (x, y) => [left + 0.8 * x, 0.8 * y, 0];
    view.arrow(at(-125, 0), [0.8 * 270, 0, 0], colors.muted, 1.5, -5);
    view.arrow(at(0, -115), [0, 0.8 * 235, 0], colors.muted, 1.5, -5);
    view.text(at(145, 0), "σ", { dx: 2, dy: 18, color: colors["ink-2"] });
    view.text(at(0, 120), "τ", { dx: 10, dy: 10, color: colors["ink-2"] });
    const ring = Array.from({ length: 73 }, (_, i) => {
      const a = (i * Math.PI) / 36;
      return at(sigma.value / 2 + radius * Math.cos(a), radius * Math.sin(a));
    });
    view.polygon(ring, { fill: fade(line, 0.12), stroke: line, width: 2.5 });
    view.line(at(sigma.value / 2, 0), at(sigma.value, tau.value), line, 1.5, { lift: 1 });
    view.dot(at(s1, 0), 5, line, { lift: 2 });
    view.text(at(s1, 0), "σ₁", { dx: 7, dy: -8 });
    view.dot(at(sigma.value, tau.value), 6, colors.s3, { lift: 2 });
    view.text(at(sigma.value, tau.value), "σ, τ", { dx: 8, dy: -8 });

    // The block, with the pull at its sides and the shear along them.
    const corner = (x, y) => [BLOCK + x * HALF, y * HALF, 0];
    view.polygon([corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)], { fill: mix(colors.shape, colors.stage, 0.25), stroke: colors.muted, width: 1.5, lift: -3 });
    const pull = 0.32 * sigma.value;
    const shear = 0.4 * tau.value;
    for (const side of [-1, 1]) {
      if (Math.abs(pull) > 1) view.arrow(corner(side * (pull > 0 ? 1.08 : 1.12) - (pull < 0 ? (side * pull) / HALF : 0), 0), [side * pull, 0, 0], colors.s3, 3);
      if (shear > 1) {
        view.arrow([BLOCK + side * (HALF - 7), (-side * shear) / 2, 0], [0, side * shear, 0], colors.s3, 3);
        view.arrow([BLOCK - (side * shear) / 2, side * (HALF - 7), 0], [side * shear, 0, 0], colors.s3, 3);
      }
    }
    const [x, y] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
    const long = 1 / Math.max(Math.abs(x), Math.abs(y));
    view.line(corner(-long * x, -long * y), corner(long * x, long * y), breaks ? colors.ink : colors["ink-2"], breaks ? 4 : 2, { lift: 3, dash: breaks ? undefined : [6, 5] });
    view.flush();
  }

  draw();
  return { redraw: draw, frame: () => view.dirty && draw() };
}
