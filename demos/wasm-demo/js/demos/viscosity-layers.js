// Layers of a liquid between two walls: how fast each one moves, and how hard they pull.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { box, letters, stroke } from "../flat.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";

const WIDTH = 0.01;
const LAYERS = 60;
/** Density, yield stress, thickness and power. */
const LIQUIDS = {
  honey: ["Honey", [1400, 0, 10, 1], "The stress grows in step with the rate. The slope of the line is the viscosity, and it is the same everywhere."],
  ketchup: ["Ketchup", [1100, 20, 15, 0.35], "Ketchup gets thinner the faster it is sheared. Close to the walls it is thin, in the middle it is thick, and so the middle moves nearly as one piece."],
  toothpaste: ["Toothpaste", [1300, 200, 10, 1], "Where the stress is below the limit, nothing shears. The middle moves as one solid plug and only slides at the walls. With little push, nothing moves at all."],
  starch: ["Starch in water", [1200, 0, 1.2, 1.8], "A thick mix of starch and water gets thicker the faster it is sheared. Slow stirring is easy, and a quick hit feels like a solid."],
};

export function mount(root, { ChannelLab }) {
  const kind = choice(root, "Liquid", Object.entries(LIQUIDS).map(([id, [name]]) => [id, name]), "honey", () => change());
  const canvas = stage(root, "Left: layers between two walls with their speeds. Right: the stress for each rate of shearing.");
  const view = new View(canvas, { flat: true });
  const say = caption(root);
  const numbers = readouts(root, { fastest: "Fastest layer", rate: "Rate at the lower wall", stress: "Stress there", feels: "Viscosity there" });
  const bar = controls(root);
  const drive = bar.select("What moves it", [["push", "Pressure from the left"], ["plate", "The upper wall"]], "push", () => change());
  const push = bar.slider("Pressure drop", { min: 0, max: 200, step: 5, value: 90, format: (v) => `${v} kPa per m` }, () => change());
  const plate = bar.slider("Speed of the upper wall", { min: 0, max: 50, value: 20, format: (v) => `${v} cm/s` }, () => change());
  const lab = new ChannelLab(WIDTH, LAYERS);
  const dots = Array.from({ length: 150 }, (_, i) => [(i * 0.618034) % 1, ((i * 0.7548777) % 1) * 0.98 + 0.01]);
  let [dirty, speeds, exact, curve, scale] = [true, [], [], [], 1];

  function change() {
    const [, flow, text] = LIQUIDS[kind.value];
    lab.setFlow(...flow);
    lab.drive(drive.value === "push" ? 1000 * push.value : 0, drive.value === "plate" ? plate.value / 100 : 0);
    push.input.disabled = drive.value !== "push";
    plate.input.disabled = drive.value !== "plate";
    lab.settle();
    [speeds, exact] = [lab.speeds(), drive.value === "push" ? lab.exact() : []];
    scale = Math.max(1e-9, ...speeds, drive.value === "plate" ? plate.value / 100 : 0);
    say(text);
    dirty = true;
  }

  /** Rate and stress at the lower wall, which is half a layer away from the first layer. */
  const wall = () => {
    const rate = speeds[0] / (WIDTH / LAYERS / 2);
    return [rate, rate * lab.viscosity(rate)];
  };

  function speedAt(y) {
    const at = Math.max(0, Math.min(LAYERS - 1, y * LAYERS - 0.5));
    const i = Math.min(LAYERS - 2, Math.floor(at));
    return speeds[i] + (speeds[i + 1] - speeds[i]) * (at - i);
  }

  function draw() {
    view.clear();
    const { context: c } = view;
    const wide = view.width > 620;
    const [left, top] = [10, 26];
    const right = wide ? 0.52 * view.width : view.width - 10;
    const bottom = wide ? view.height - 30 : 0.46 * view.height;
    const high = bottom - top;
    const y = (part) => bottom - part * high;
    box(c, left, top, right - left, high, { fill: fade(colors.s1, 0.12), radius: 0 });
    c.fillStyle = colors.shape;
    c.fillRect(left, top - 10, right - left, 10);
    c.fillRect(left, bottom, right - left, 10);
    c.fillStyle = fade(colors.s1, 0.8);
    for (const [x, part] of dots) {
      c.beginPath();
      c.arc(left + 3 + x * (right - left - 6), y(part), 2.2, 0, 7);
      c.fill();
    }
    // Speeds as arrows from one line.
    const from = left + 0.12 * (right - left);
    const long = 0.6 * (right - left);
    stroke(c, [[from, top], [from, bottom]], colors.muted, 1);
    for (let i = 0; i < 9; i++) {
      const part = (i + 0.5) / 9;
      const size = (long * speedAt(part)) / scale;
      if (size > 3) stroke(c, [[from, y(part)], [from + size, y(part)]], colors.ink, 1.5, { arrow: true });
    }
    const line = (values) => Array.from(values, (v, i) => [from + (long * v) / scale, y((i + 0.5) / LAYERS)]);
    stroke(c, line(speeds), colors.s1, 3);
    if (exact.length) stroke(c, line(exact), colors.s2, 1.5, { dash: [6, 5] });
    if (drive.value === "plate" && plate.value) stroke(c, [[from, top - 5], [from + 60, top - 5]], colors.ink, 2, { arrow: true });
    letters(c, exact.length ? "solid: computed, dashed: exact" : "speed of the layers", left, bottom + 21, { align: "left", color: colors.muted, size: 12, weight: 400 });

    const [rate, stress] = wall();
    const most = Math.max(20, rate) * 1.25;
    const rates = Array.from({ length: 80 }, (_, i) => (most * i) / 79);
    curve = lab.stresses(new Float64Array(rates));
    const peak = Math.max(...curve, stress) * 1.1;
    const plot = new Plot(view, { x: [0, most], y: [0, peak], box: wide ? [right + 62, 26, -14, -44] : [54, bottom + 50, -14, -44] });
    plot.axes({ x: "rate of shearing in 1/s", y: "stress in Pa" });
    plot.line(rates.map((r, i) => [r, curve[i]]), colors.s1, 2.5);
    plot.dot([rate, stress], 6, colors.s2);
    numbers.set({
      fastest: `${digits(100 * Math.max(...speeds), 3)} cm/s`,
      rate: `${digits(rate, 3)} per s`,
      stress: `${digits(stress, 3)} Pa`,
      feels: rate > 0.05 ? `${digits(stress / rate, 3)} Pa·s` : "does not flow",
    });
  }

  change();
  return {
    redraw: draw,
    frame(dt) {
      // The fastest dot needs three seconds for the way.
      const moving = scale > 1e-7;
      if (moving) for (const dot of dots) dot[0] = (dot[0] + (Math.min(dt, 0.05) / 3) * (speedAt(dot[1]) / scale)) % 1;
      if (moving || dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
