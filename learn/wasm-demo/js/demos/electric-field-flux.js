// A sphere that you can drag through the field of three charges, and the flux out of it.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { barChart } from "../chart.js";
import { lines, strokePath } from "../fields.js";

const HALF = [16, 11];
const RADIUS = 0.8;
/** 100 rings with 200 patches each. */
const RINGS = 100;
const AROUND = 72;

export function mount(root, { PointCharges }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A cut through a sphere and three charges. Arrows show the field that goes out of the sphere or into it");
  const side = h("div");
  split.append(side);
  const numbers = readouts(side, { counted: "Added up over 20,000 patches", inside: "Charge inside", gauss: "Charge inside / ε₀" });
  const bars = barChart(side, { title: "Flux of each charge alone, in V·m", format: (v) => digits(v).replace("-", "−") });
  legend(root, [["low", "Field goes out"], ["high", "Field goes in"], ["ink", "The sphere, cut through its middle"]]);
  const say = caption(root);
  const bar = controls(root);
  const radius = bar.slider("Radius of the sphere", { min: 1.5, max: 10, step: 0.5, value: 5, format: (r) => `${r} cm` }, () => compute());
  const across = bar.slider("Place of the sphere", { min: -11, max: 11, step: 0.5, value: -5, format: (x) => `${x} cm` }, (x) => {
    center[0] = x;
    compute();
  });

  const charges = [[-6, 1, 2], [4, 4, -1], [6, -4, 1.5]];
  const center = [-5, 0];
  const view = new View(canvas, { flat: true, fit: HALF });
  let picture = { lines: [], outward: [] };
  let dirty = true;

  function compute() {
    const field = new PointCharges(new Float64Array(charges.flat()));
    picture = { lines: lines(field.fieldLines(16, RADIUS, 40)), outward: [...field.outward(...center, radius.value, AROUND)] };
    const flux = [...field.flux(...center, radius.value, RINGS)];
    const gauss = field.fluxByGauss(...center, radius.value);
    field.free();
    const isInside = charges.map((c) => Math.hypot(c[0] - center[0], c[1] - center[1]) < radius.value);
    const sum = charges.reduce((s, c, i) => s + (isInside[i] ? c[2] : 0), 0);
    numbers.set({
      counted: `${flux.at(-1).toFixed(1).replace("-", "−").replace("−0.0", "0.0")} V·m`,
      inside: `${digits(sum)} nC`.replace("-", "−"),
      gauss: `${gauss.toFixed(1).replace("-", "−")} V·m`,
    });
    bars.update(charges.map((c, i) => ({
      name: `${c[2] > 0 ? "+" : "−"}${Math.abs(c[2])} nC ${isInside[i] ? "in" : "out"}`, value: Math.abs(flux[i]) < 0.05 ? 0 : flux[i], color: flux[i] < 0 ? "high" : "low", active: isInside[i],
    })));
    const count = isInside.filter(Boolean).length;
    const touching = charges.some((c) => Math.abs(Math.hypot(c[0] - center[0], c[1] - center[1]) - radius.value) < 0.05 * radius.value);
    say(touching
      ? "A charge is almost on the surface. The field changes a lot within one patch there, so the sum over the patches is not exact."
      : count === 0
      ? "No charge is inside. The field goes into the sphere on one side and out on the other, and the sum is zero."
      : `${count === 1 ? "One charge is" : `${count} charges are`} inside. Move the sphere a little: the arrows change, but the sum stays the same until its surface crosses a charge.`);
    dirty = true;
  }

  const clamp = (v, limit) => Math.max(-limit, Math.min(limit, v));
  draggable(view, () => [
    ...charges.map((c) => ({ at: [c[0], c[1], 0], reach: 22, move: ([x, y]) => {
      [c[0], c[1]] = [clamp(x, HALF[0] - 1), clamp(y, HALF[1] - 1)];
      compute();
    } })),
    { at: [...center, 0], reach: Math.max(30, radius.value * view.scale), move: ([x, y]) => {
      [center[0], center[1]] = [clamp(x, 11), clamp(y, 7)];
      across.value = center[0];
      compute();
    } },
  ]);

  function draw() {
    view.clear();
    for (const line of picture.lines) strokePath(view, line, fade(colors.muted, 0.45), 1.2, { lift: -4 });
    const r = radius.value;
    const around = Array.from({ length: 121 }, (_, i) => {
      const angle = (i * Math.PI) / 60;
      return [center[0] + r * Math.cos(angle), center[1] + r * Math.sin(angle), 0];
    });
    view.polygon(around, { fill: fade(colors.shape, 0.22), stroke: colors.ink, width: 2, lift: -3 });
    picture.outward.forEach((e, i) => {
      const angle = (2 * Math.PI * i) / AROUND;
      const [x, y] = [Math.cos(angle), Math.sin(angle)];
      const long = (3.2 * Math.abs(e)) / (Math.abs(e) + 4000);
      if (long < 0.12) return;
      const color = e > 0 ? colors.low : colors.high;
      // Arrows that go in end on the surface, and arrows that go out start there.
      const from = e > 0 ? r : r + long;
      view.arrow([center[0] + from * x, center[1] + from * y, 0], [Math.sign(e) * long * x, Math.sign(e) * long * y, 0], color, 2, 1);
    });
    for (const [x, y, q] of charges) {
      view.dot([x, y, 0], RADIUS * view.scale, q > 0 ? colors.low : colors.high, { lift: 3 });
      view.text([x, y, 0], `${q > 0 ? "+" : "−"}${Math.abs(q)}`, { dx: 0, dy: -RADIUS * view.scale - 5, align: "center", lift: 4 });
    }
    view.flush();
  }

  compute();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
