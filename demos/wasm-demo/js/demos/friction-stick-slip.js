// A spring pulls a block at a constant speed. The block sticks, jumps, and sticks again.

import { View, colors, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const MASS = 1;
/** Seconds in the chart. */
const WINDOW = 8;
/** Samples per second in the chart. */
const RATE = 60;
const BLOCK = [0.09, 0.07, 0.07];

export function mount(root, { FrictionStickSlip }) {
  const canvas = stage(root, "A block on the floor, and a spring whose other end moves on at a constant speed, in 3D", "low");
  const chart = stage(root, "Force of the spring and speed of the block over the last seconds, with bands where the block slips");
  chart.style.marginTop = "0.75rem";
  legend(root, [["s1", "Force of the spring"], ["s3", "Speed of the block"], ["s2", "The block slips"], ["muted", "Static and kinetic friction"]]);
  const say = caption(root);
  const bar = controls(root);
  const stiffness = bar.slider("Stiffness of the spring", { min: 4, max: 60, step: 2, value: 16, format: (v) => `${v} N/m` }, () => change());
  const speed = bar.slider("Speed of the pull", { min: 0.05, max: 0.6, step: 0.05, value: 0.2, format: (v) => `${v.toFixed(2)} m/s` }, () => change());
  const still = bar.slider("Static friction", { min: 1, max: 10, step: 0.5, value: 5, format: (v) => `${v.toFixed(1)} N` }, () => change());
  const sliding = bar.slider("Kinetic friction", { min: 0, max: 10, step: 0.5, value: 2.5, format: (v) => `${v.toFixed(1)} N` }, () => change());
  const pause = bar.toggle("Pause", matchMedia("(prefers-reduced-motion: reduce)").matches, () => {});
  const numbers = readouts(root, { state: "The block", stick: "It sticks for", stickFormula: "Formula", slip: "It slips for", slipFormula: "Formula" });

  const view = new View(canvas, { target: [0, 0.05, 0], fit: [0.95, 0.24], yaw: 0.3, pitch: 0.3 });
  const plot = new View(chart, { flat: true });
  let scene = new FrictionStickSlip(MASS, stiffness.value, speed.value, still.value, sliding.value);
  /** Time, force of the spring and speed of the block. */
  let samples = [];
  let time = 0;
  let state = [];
  let dirty = true;

  function advance(seconds) {
    scene.advance(seconds);
    time += seconds;
    state = scene.state();
    samples.push([time, state[3], state[1]]);
    while (samples[0][0] < time - WINDOW) samples.shift();
  }

  function change() {
    if (sliding.value > still.value) sliding.value = still.value;
    scene.set(stiffness.value, speed.value, still.value, sliding.value);
    const [stick, slip, stickFormula, slipFormula] = scene.times();
    const same = still.value === sliding.value;
    const seconds = (v) => (v === undefined || same ? "n/a" : `${v.toFixed(2)} s`);
    numbers.set({ stick: seconds(stick), stickFormula: seconds(stickFormula), slip: seconds(slip), slipFormula: seconds(slipFormula) });
    say(same
      ? "Static and kinetic friction are equal, so the block has no reason to jump. Its speed still swings, because nothing else slows down the swing of the spring."
      : `The spring gets longer until it pulls with ${digits(still.value)} N. Then the block lets go, and friction drops to ${digits(sliding.value)} N. The spring wins, until it is short again.`);
    dirty = true;
  }

  function drawRig() {
    view.clear();
    const [place, velocity, end] = state;
    // The picture moves with the pulled end, so the floor runs to the left.
    const from = end - 0.32;
    const x = (at) => at - from;
    const edge = 1.7;
    view.polygon([[-edge, 0, -0.3], [-edge, 0, 0.3], [edge, 0, 0.3], [edge, 0, -0.3]], { fill: fade(colors.shape, 0.16), lift: -9 });
    for (let i = Math.ceil((from - edge) / 0.1); i * 0.1 < from + edge; i++) {
      view.line([x(i * 0.1), 0, -0.3], [x(i * 0.1), 0, 0.3], colors.line, i % 5 ? 1 : 2.5, { lift: -8 });
    }
    const slips = velocity !== 0;
    view.box([x(place), BLOCK[1], 0], BLOCK, [1, 0, 0, 0], slips ? colors.s2 : mix(colors.shape, colors.s1, 0.35), { outline: colors.muted });
    const [start, stop] = [x(place) + BLOCK[0], x(end) + 0.3];
    const coils = 9;
    const spring = Array.from({ length: coils * 16 + 1 }, (_, i) => {
      const t = i / (coils * 16);
      return [start + t * (stop - start), BLOCK[1] + 0.028 * Math.sin(2 * Math.PI * coils * t), 0.028 * Math.cos(2 * Math.PI * coils * t)];
    });
    view.path(spring, colors.s1, 2.5);
    view.dot([stop, BLOCK[1], 0], 6, colors.ink);
    view.arrow([stop, BLOCK[1], 0], [0.2, 0, 0], colors.ink, 2.5, 1);
    view.text([x(place), 2 * BLOCK[1], 0], slips ? "slips" : "sticks", { align: "center", dx: 0, dy: -10 });
    view.flush();
  }

  function drawChart() {
    plot.clear();
    const forces = samples.map((s) => s[1]);
    const top = 1.25 * Math.max(still.value, ...forces);
    const low = Math.min(0, 1.15 * Math.min(...forces));
    const axes = new Plot(plot, { x: [time - WINDOW, time], y: [low, top], box: [46, 26, -16, -38] });
    // Times count backward from now, so that the numbers under the chart stand still.
    axes.axes({ x: "Seconds", y: "Newtons", xs: [-8, -6, -4, -2, 0].map((v) => time + v), formatX: (v) => String(Math.round(v - time)).replace("-", "−") });
    axes.clip(() => {
      let begin = null;
      samples.forEach(([at, , velocity], i) => {
        const slips = velocity !== 0;
        if (slips && begin === null) begin = at;
        if (begin !== null && (!slips || i === samples.length - 1)) {
          axes.bar(begin, at, low, top, fade(colors.s2, 0.16));
          begin = null;
        }
      });
      for (const [v, dash] of [[still.value, [6, 5]], [sliding.value, [2, 5]]]) axes.line([[time - WINDOW, v], [time, v]], colors.muted, 1.5, dash);
      // The speed has its own scale, so that both curves fit into one chart.
      const fast = Math.max(0.1, ...samples.map((s) => s[2]));
      axes.line(samples.map(([at, , v]) => [at, (0.5 * top * v) / fast]), colors.s3, 2);
      axes.line(samples.map(([at, force]) => [at, force]), colors.s1, 2.5);
    });
    axes.label(axes.left + 6, axes.py(still.value) - 6, "static", { light: true, color: colors.muted });
    axes.label(axes.left + 6, axes.py(sliding.value) + 15, "kinetic", { light: true, color: colors.muted });
  }

  change();
  // The chart starts full.
  for (let i = 0; i < 9 * RATE; i++) advance(1 / RATE);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!pause.checked) {
        advance(dt);
        dirty = true;
      }
      if (dirty || view.dirty || plot.dirty) {
        numbers.set({ state: state[1] !== 0 ? "slips" : "sticks" });
        drawRig();
        drawChart();
      }
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
