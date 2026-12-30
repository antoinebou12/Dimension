// The same ball on a stiff spring in space, with three methods and the same long steps.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { vectors } from "../math.js";
import { Plot } from "../plot.js";
import { iconButton } from "../icons.js";

/** In the order of `SwingLab`. */
const WAYS = [["bdf1", "BDF1", "s2"], ["bdf2", "BDF2", "s1"], ["rk4", "Runge-Kutta 4", "bad"], ["exact", "Tiny steps", "muted"]];
/** Seconds of the trails and of the plot, and the radius of the balls. */
const [TRAIL, PAST, RADIUS] = [1.6, 20, 0.05];
/** Farther away than this, a ball has exploded. */
const GONE = 3;

export function mount(root, { SwingLab }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "Balls on stiff springs that swing in space. Drag to look from another side.", "tall"), { target: [0, -0.55, 0], fit: [1.15, 0.8], yaw: 0.6, pitch: 0.35 });
  legend(left, WAYS.map(([, name, color]) => [color, name]));
  const say = caption(left);
  const bar = controls(right);
  const often = bar.slider("The spring swings", { min: 1, max: 40, value: 20, format: (v) => `${v} times a second` }, () => restart());
  const length = bar.slider("Length of a step", { min: 2, max: 60, value: 30, format: (v) => `${v} ms` }, () => restart());
  iconButton(bar, "again", "Start again", () => restart());
  const numbers = readouts(right, Object.fromEntries(WAYS.map(([key, name]) => [key, `Energy: ${name}`])));
  const plotView = new View(stage(right, "The energy of each ball over the time", "low"), { flat: true });
  let [lab, time, wait, trails, history] = [null, 0, 0, [], []];

  function restart() {
    lab?.free();
    lab = new SwingLab(often.value);
    [time, wait, trails, history] = [0, 0, WAYS.map(() => []), []];
    keep();
  }

  function keep() {
    const places = vectors(lab.places());
    trails.forEach((trail, i) => {
      const gone = !(Math.hypot(...places[i]) < GONE) || trail.gone;
      if (gone) trail.gone = true;
      else trail.push([time, places[i]]);
      while (trail.length && time - trail[0][0] > TRAIL) trail.shift();
    });
    history.push([time, ...lab.energies()]);
    while (time - history[0][0] > PAST) history.shift();
  }

  function draw() {
    view.clear();
    view.floor(1.2, 0.4, -1.35);
    view.box([0, 0.03, 0], [0.12, 0.03, 0.12], [1, 0, 0, 0], colors.shape);
    WAYS.forEach(([key, , color], i) => {
      const trail = trails[i];
      if (trail.gone || !trail.length) return;
      const place = trail.at(-1)[1];
      view.path(trail.map((t) => t[1]), fade(colors[color], 0.6), key === "exact" ? 5 : 2.5);
      view.path(spring(place), colors[color], 1.8);
      view.ball(place, key === "exact" ? 0.8 * RADIUS : RADIUS, colors[color]);
    });
    view.flush();

    plotView.clear();
    const start = Math.max(0, time - PAST);
    const plot = new Plot(plotView, { x: [start, start + PAST], y: [0, 1.25], box: [48, 14, -12, -36] });
    plot.axes({ x: "Seconds", formatY: percent, ys: [0, 0.5, 1] });
    plot.clip(() => {
      for (const i of [3, 2, 0, 1]) plot.line(history.filter((h) => h[i + 1] < 5).map((h) => [h[0], h[i + 1]]), colors[WAYS[i][2]], i === 3 ? 5 : 2.5);
    });
    plotView.flush();
  }

  /** A coil from the hook to a ball. */
  function spring(to) {
    const far = Math.hypot(...to);
    const [x, y, z] = to.map((v) => v / far);
    // Two directions across the spring.
    const flat = Math.hypot(x, z) || 1;
    const [a, b] = [[z / flat, 0, -x / flat], [(-y * x) / flat, flat, (-y * z) / flat]];
    return Array.from({ length: 161 }, (_, i) => {
      const t = i / 160;
      const size = 0.028 * Math.min(1, 12 * t, 12 * (1 - t));
      const [c, s] = [Math.cos(t * 100) * size, Math.sin(t * 100) * size];
      return [0, 1, 2].map((k) => t * to[k] + c * a[k] + s * b[k]);
    });
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      const step = length.value / 1000;
      wait += Math.min(dt, 0.1);
      while (wait >= step) {
        lab.step(step);
        time += step;
        wait -= step;
        keep();
      }
      const now = history.at(-1);
      numbers.set(Object.fromEntries(WAYS.map(([key], i) => [key, trails[i].gone || !(now[i + 1] < 5) ? "explodes" : percent(now[i + 1])])));
      say(trails[2].gone
        ? "Runge-Kutta 4 could not follow the quick spring, and its ball is gone. BDF1 is calm, but it brakes the swing as if the air were honey. BDF2 brakes much less."
        : "With such short steps, even Runge-Kutta 4 works. Still, BDF1 loses energy. Make the steps longer, or the spring stiffer.");
      draw();
    },
  };
}
