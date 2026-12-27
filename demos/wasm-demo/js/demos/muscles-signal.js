// The nerve switches on and off, and the muscle follows more slowly.

import { View, colors, fade } from "../view.js";
import { controls, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

/** Seconds that the picture shows, and seconds between two points of the curve. */
const SHOWN = 2;
const STEP = 0.002;
/** One second here takes this many real ones. */
const SLOW = 2.5;
const percent = (v) => `${Math.round(100 * v)} %`;

export function mount(root, { exciteMuscle }) {
  const canvas = stage(root, "The signal of the nerve and the activation of the muscle over the last two seconds. Press to send a signal yourself.");
  legend(root, [["s2", "Signal of the nerve"], ["s1", "Activation of the muscle"]]);
  const bar = controls(root);
  const rate = bar.slider("On and off", { min: 1, max: 20, value: 2, format: (v) => (v === 1 ? "once per second" : `${v} times per second`) });
  const strength = bar.slider("Signal", { min: 10, max: 100, step: 10, value: 100, format: (v) => `${v} %` });
  const running = bar.toggle("Switch by itself", true);
  const numbers = readouts(root, { signal: "Signal now", active: "Activation now", most: "Most in the last second", least: "Least in the last second" });
  const view = new View(canvas, { flat: true });

  const count = Math.round(SHOWN / STEP);
  /** Signal and activation for each point, the newest one last. */
  let points = Array.from({ length: count }, () => [0, 0]);
  let phase = 0;
  let pressed = false;
  let spare = 0;

  canvas.addEventListener("pointerdown", (event) => {
    pressed = true;
    running.checked = false;
    canvas.setPointerCapture(event.pointerId);
  });
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (pressed = false));

  function advance() {
    phase = (phase + STEP * rate.value) % 1;
    const on = running.checked ? phase < 0.5 : pressed;
    const signal = on ? strength.value / 100 : 0;
    points.push([signal, exciteMuscle(points.at(-1)[1], signal, STEP)]);
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [-SHOWN, 0], y: [0, 1.08], box: [48, 14, -14, -40] });
    plot.axes({ x: "Seconds before now", ys: [0, 0.25, 0.5, 0.75, 1], formatX: (v) => String(Math.abs(v)), formatY: percent });
    const at = (i) => (i - points.length + 1) * STEP;
    plot.clip(() => {
      plot.band(points.map(([signal], i) => [at(i), 0, signal]), fade(colors.s2, 0.22));
      plot.line(points.map(([signal], i) => [at(i), signal]), colors.s2, 1.5);
      plot.line(points.map(([, active], i) => [at(i), active]), colors.s1, 3);
    });
    plot.dot([0, points.at(-1)[1]], 6, colors.s1);
    const last = points.slice(-Math.round(1 / STEP)).map(([, active]) => active);
    numbers.set({ signal: percent(points.at(-1)[0]), active: percent(points.at(-1)[1]), most: percent(Math.max(...last)), least: percent(Math.min(...last)) });
  }

  for (let i = 0; i < count; i++) advance();
  points = points.slice(-count);
  return {
    redraw: draw,
    frame(dt) {
      spare += dt / SLOW;
      for (; spare >= STEP; spare -= STEP) advance();
      points.splice(0, points.length - count);
      draw();
    },
  };
}
