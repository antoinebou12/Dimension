// A net, a jelly or a chain of springs that the pointer can pull, with the method as a choice.

import { View, colors, diverging, draggable, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const SHAPES = {
  net: { columns: 17, rows: 11, spacing: 0.1, pins: (c) => [0, c - 1], middle: [0.8, -0.62], fit: [1.15, 0.86] },
  jelly: { columns: 15, rows: 6, spacing: 0.11, pins: (c, r) => Array.from({ length: r }, (_, i) => i * c), middle: [0.77, -0.45], fit: [1.0, 0.75] },
  chain: { columns: 25, rows: 1, spacing: 0.06, pins: () => [0], middle: [0.35, -0.7], fit: [1.2, 0.9] },
};
const MASS = 0.02;
const FRAME = 1 / 60;

export function mount(root, { SpringLab }) {
  const method = choice(root, "Method", [["explicit", "Explicit Euler"], ["symplectic", "Symplectic Euler"], ["implicit", "Implicit Euler"], ["xpbd", "XPBD"]], "symplectic", () => restart());
  const canvas = stage(root, "A net of masses and springs. You can pull it with the pointer.");
  legend(root, [["low", "Pressed together"], ["shape", "At rest"], ["high", "Stretched"]]);
  const say = caption(root);
  const bar = controls(root);
  const shape = bar.select("Shape", [["net", "Net"], ["jelly", "Jelly"], ["chain", "Chain"]], "net", () => restart());
  const stiffness = bar.slider("Stiffness", { min: 1.5, max: 4, step: 0.1, value: 2.3, format: (v) => `${digits(10 ** v, 2)} N/m` }, () => restart());
  const steps = bar.slider("Steps in each picture", { min: 1, max: 40, value: 5 }, () => restart());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { state: "The net", step: "Time step", limit: "Limit for symplectic Euler", passes: "Rounds over all springs in a picture", time: "Computing time for a picture" });
  const view = new View(canvas, { flat: true, target: [0.8, -0.6, 0], fit: SHAPES.net.fit });
  const watch = new Stopwatch();
  let lab = null;
  let springs = null;
  let positions = null;
  let exploded = false;
  let held = null;
  /** Seconds for which the net is pulled by itself after a start, so that it has something to do. */
  let pull = 0;

  function restart() {
    lab?.free();
    const { columns, rows, spacing, pins, middle, fit } = SHAPES[shape.value];
    lab = new SpringLab(columns, rows, 1, spacing, MASS, 10 ** stiffness.value, 0.02);
    pins(columns, rows).forEach((i) => lab.pin(i));
    springs = lab.springs();
    positions = lab.positions();
    exploded = false;
    held = null;
    pull = 0.5;
    watch.value = 0;
    view.target = [...middle, 0];
    view.fit = fit;
    view.resize();
    const limit = lab.stepLimit();
    numbers.set({ limit: `${digits(1000 * limit, 2)} ms`, step: `${digits((1000 * FRAME) / steps.value, 2)} ms` });
    const long = FRAME / steps.value > limit;
    say({
      explicit: "Explicit Euler adds energy in every step, so the net explodes sooner or later. More steps only delay it.",
      symplectic: long
        ? "The time step is longer than the limit, so the net explodes. Take more steps in each picture, or softer springs."
        : "The time step is shorter than the limit. Pull the net: it swings and stays in one piece.",
      implicit: "Implicit Euler is calm with any time step, even with one step in each picture. But each step has to solve a system of equations, which takes several rounds over all springs.",
      xpbd: "XPBD corrects one spring after the other, once forward and once back in each step. It is also calm with any time step. With few steps, the net looks softer than it should.",
    }[method.value]);
  }

  draggable(view, () => {
    if (exploded) return [];
    return Array.from({ length: positions.length / 3 }, (_, i) => ({
      at: [positions[3 * i], positions[3 * i + 1], 0],
      move: ([x, y]) => {
        pull = 0;
        held = [i, x, y];
        lab.grab(i, x, y, 0);
      },
    }));
  });
  const letGo = () => {
    if (held) lab.release();
    held = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    const { context: c } = view;
    view.clear();
    const at = (i) => view.project([positions[3 * i], positions[3 * i + 1], 0]);
    const points = Array.from({ length: positions.length / 3 }, (_, i) => at(i));
    const stretch = lab.stretch();
    c.lineWidth = shape.value === "chain" ? 2.5 : 1.6;
    c.lineCap = "round";
    for (let i = 0; i < stretch.length; i++) {
      const [p, q] = [points[springs[2 * i]], points[springs[2 * i + 1]]];
      const t = Math.max(-1, Math.min(1, 8 * stretch[i]));
      c.strokeStyle = mix(colors.shape, diverging(t < 0 ? -1 : 1), Math.abs(t));
      c.beginPath();
      c.moveTo(p[0], p[1]);
      c.lineTo(q[0], q[1]);
      c.stroke();
    }
    const { columns, rows, pins } = SHAPES[shape.value];
    c.fillStyle = colors.ink;
    for (const i of pins(columns, rows)) {
      c.beginPath();
      c.arc(points[i][0], points[i][1], 5, 0, 7);
      c.fill();
    }
    if (held) {
      c.fillStyle = colors.s2;
      c.beginPath();
      c.arc(points[held[0]][0], points[held[0]][1], 7, 0, 7);
      c.fill();
    }
    if (exploded) view.text([view.target[0], view.target[1], 0], "Exploded. Press “Start again”.", { align: "center", dx: 0, dy: 0, color: colors.bad });
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      if (!exploded) {
        if (pull > 0) {
          pull -= FRAME;
          const last = positions.length / 3 - 1;
          const [x, y] = [positions[3 * last], positions[3 * last + 1]];
          if (pull > 0) lab.grab(last, x + 0.012, y + 0.004, 0);
          else lab.release();
        }
        const passes = watch.run(() => lab.step(method.value, FRAME, steps.value));
        exploded = lab.exploded;
        numbers.set({ state: exploded ? "exploded" : "in one piece", passes, time: `${digits(watch.value, 2)} ms` });
        // An exploded net has no place on the screen, so the picture before stays.
        if (!exploded) positions = lab.positions();
        draw();
      } else if (view.dirty) {
        draw();
      }
      view.dirty = false;
    },
  };
}
