// A dam breaks in a straight channel. The cells follow the exact answer, which is known here.

import { View, colors, mix } from "../view.js";
import { choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const LENGTH = 100;
const HIGH = 2;
/** Seconds until the water comes close to the end. */
const END = 5;
const SLOW = 0.6;

export function mount(root, { ShallowLab, damBreak }) {
  const what = choice(root, "What the picture shows", [["depth", "Depth"], ["speed", "Speed"]], "depth", () => (view.dirty = true));
  const canvas = stage(root, "A channel from the side. A dam in the middle broke, and the water runs to the right.");
  legend(root, [["s1", "The cells"], ["s2", "The exact answer"]]);
  const bar = controls(root);
  const right = bar.slider("Water behind the dam", { min: 0, max: 1.6, step: 0.1, value: 0, format: (v) => (v ? `${v} m` : "none") }, () => start());
  const cells = bar.slider("Cells", { min: 1, max: 6, value: 3, format: (v) => String(count(v)) }, () => start());
  const sharp = bar.toggle("Tilted lines in the cells", true, () => start());
  bar.button("Break the dam", () => start());
  const numbers = readouts(root, { time: "Time", front: "Speed of the front", middle: "Depth at the dam", exact: "Exact depth there", error: "Mean error of the depth" });
  const view = new View(canvas, { flat: true });
  let lab = null;
  let clock = 0;
  let front = 0;

  function count(v) {
    return [20, 50, 100, 200, 400, 800][v - 1];
  }

  function start() {
    lab?.free();
    const n = count(cells.value);
    lab = new ShallowLab(new Float64Array(n), n, LENGTH / n);
    lab.set(0, sharp.checked, true);
    lab.setWater(Float64Array.from({ length: n }, (_, i) => (i < n / 2 ? HIGH : right.value)), new Float64Array(n));
    clock = 0;
    front = damBreak(HIGH, right.value, new Float64Array())[2];
    view.dirty = true;
  }

  /** Exact depth and speed at some places, in meters from the start of the channel. */
  function exact(places) {
    const time = Math.max(clock, 1e-3);
    const flat = damBreak(HIGH, right.value, Float64Array.from(places, (x) => (x - LENGTH / 2) / time)).subarray(3);
    return places.map((x, i) => [x, flat[2 * i], flat[2 * i + 1]]);
  }

  function draw() {
    view.clear();
    const depths = lab.depths();
    const n = depths.length;
    const size = LENGTH / n;
    const speed = what.value === "speed";
    const values = speed ? lab.speeds() : depths;
    const plot = new Plot(view, { x: [0, LENGTH], y: [0, speed ? 10 : 2.3], box: [44, 26, -14, -40] });
    plot.axes({ x: "Meters", y: speed ? "Meters per second" : "Meters" });
    plot.clip(() => {
      for (let i = 0; i < n; i++) {
        plot.bar(i * size, (i + 1) * size - (n <= 100 ? 0.08 * size : 0), 0, values[i], mix(colors.stage, colors.s1, speed ? 0.55 : 0.75));
      }
      const places = Array.from({ length: 401 }, (_, i) => (i * LENGTH) / 400);
      // Two points at the front, so that it is upright.
      const at = LENGTH / 2 + front * clock;
      places.push(at - 1e-6, at + 1e-6);
      places.sort((a, b) => a - b);
      plot.line(exact(places).map(([x, h, u]) => [x, speed ? u : h]), colors.s2, 2.5);
      plot.line([[LENGTH / 2, 0], [LENGTH / 2, 20]], colors.muted, 1, [4, 4]);
    });
    plot.label(plot.px(LENGTH / 2) + 6, plot.top + 14, "Here was the dam", { color: colors.muted, light: true });
    const truth = exact(Array.from(depths, (_, i) => (i + 0.5) * size));
    const error = truth.reduce((sum, [, h], i) => sum + Math.abs(h - depths[i]), 0) / n;
    const k = Math.floor(n / 2);
    numbers.set({
      time: `${clock.toFixed(1)} s`, front: `${digits(front)} m/s`,
      middle: clock ? `${((depths[k - 1] + depths[k]) / 2).toFixed(2)} m` : "–", exact: clock ? `${exact([LENGTH / 2])[0][1].toFixed(2)} m` : "–",
      error: `${digits(1000 * error, 2)} mm`,
    });
  }

  start();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (clock < END) {
        clock += lab.advance(Math.min(SLOW * dt, END - clock), 200);
        if (END - clock < 1e-6) clock = END;
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
