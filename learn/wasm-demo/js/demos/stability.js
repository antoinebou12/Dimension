// One spring, one time step, and one point in the complex plane. The region says if it explodes.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { METHODS, paintRegion } from "../stability.js";
import { clamp } from "../math.js";

/** Left, right, bottom and top of the part of the plane that is on the picture. */
const WINDOW = [-4, 1.2, -3.4, 3.4];
const [COLUMNS, ROWS] = [312, 408];
/** Seconds of motion on the picture. */
const SECONDS = 4;
/** The largest place on the picture. */
const FAR = 2.4;

const signed = (v, n = 2) => (Math.abs(v) < 0.5 * 10 ** -n ? 0 : v).toFixed(n).replace("-", "−");

export function mount(root, { stabilityRegion, stabilitySpring, stabilityMotion, stabilityExact }) {
  const method = choice(root, "Method", METHODS, "euler", () => {
    picture = null;
    change();
  });
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const plane = stage(pair, "The complex plane with the stability region of the method, and the points of the spring");
  const motion = stage(pair, "A mass on a spring, and its place over time next to the exact motion");
  legend(root, [["s1", "Calm: a step makes the swing smaller"], ["s2", "Explodes: a step makes it larger"], ["muted", "Exact motion"]]);
  const say = caption(root);
  const bar = controls(root);
  const step = bar.slider("Time step h", { min: 10, max: 400, step: 1, value: 100, format: (v) => `${v} ms` }, () => change());
  const stiffness = bar.slider("Stiffness k", { min: 5, max: 1200, step: 1, value: 100, format: (v) => `${v} N/m` }, () => change());
  const damping = bar.slider("Damping c", { min: 0, max: 80, step: 0.1, value: 12, format: (v) => `${v.toFixed(1)} N·s/m` }, () => change());
  const mass = bar.slider("Mass m", { min: 0.5, max: 4, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)} kg` }, () => change());
  bar.button("Go to the border", () => {
    const longest = state.longest;
    if (longest > 0 && longest < 0.4) step.value = Math.round(1000 * longest);
    change();
  });
  const numbers = readouts(root, { z: "z = h λ", growth: "One step multiplies by", longest: "Longest safe step", result: "The spring" });

  const view = new View(plane, { flat: true });
  const chart = new View(motion, { flat: true });
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let picture = null;
  let state = { points: [] };
  let places = [];
  let exact = [];
  let time = 0;
  let dirty = true;

  function change() {
    const seconds = step.value / 1000;
    const spring = [mass.value, stiffness.value, damping.value];
    const [re1, im1, re2, im2, growth, longest] = stabilitySpring(method.value, ...spring, seconds);
    state = { points: [[re1, im1], [re2, im2]].map((p) => p.map((v) => v * seconds)), growth, longest };
    places = stabilityMotion(method.value, ...spring, seconds, Math.ceil(SECONDS / seconds));
    exact = stabilityExact(...spring, SECONDS, 400);
    const [[a, b], [c]] = state.points;
    const onBorder = Math.abs(growth - 1) < 0.004;
    numbers.set({
      z: b ? `${signed(a)} ± ${b.toFixed(2)} i` : `${signed(a)} and ${signed(c)}`,
      growth: growth > 1e4 ? "over 10000" : growth.toFixed(3),
      longest: longest === Infinity ? "any" : longest ? `${digits(1000 * longest)} ms` : "none",
      result: onBorder ? "keeps swinging" : growth < 1 ? "calms down" : "explodes",
    });
    const off = Math.max(...Array.from(places, (v, i) => Math.abs(v - exact[Math.min(399, Math.round((i * seconds * 399) / SECONDS))])));
    say(onBorder ? "The points are on the border. The swing does not get smaller and not larger, whatever the real spring does."
      : growth > 1 ? "At least one point is outside, so each step makes the swing larger. The real spring does nothing like that."
      : off > 0.25 ? "Both points are inside, so the spring calms down. But the steps are long, and the motion is not very exact. Stable does not mean correct."
      : "Both points are inside, so the spring calms down, and it stays close to the exact motion.");
    dirty = true;
  }

  const planePlot = () => {
    // One unit has the same length in both directions, so that circles stay round.
    const [left, right, bottom, top] = WINDOW;
    const scale = Math.min((view.width - 52) / (right - left), (view.height - 62) / (top - bottom));
    const [w, tall] = [scale * (right - left), scale * (top - bottom)];
    const from = (view.width - w + 28) / 2;
    return new Plot(view, { x: [left, right], y: [bottom, top], box: [from, 24, from + w, 24 + tall] });
  };

  draggable(view, () => {
    const plot = planePlot();
    return state.points.map((point) => plot.handle(point, (re, im) => {
      // A spring has the values λ and its mirror image. Its damping never pushes, so Re λ ≤ 0.
      const seconds = step.value / 1000;
      const real = Math.min(re, 0) / seconds;
      const other = Math.abs(im) < 0.06 ? 0 : im / seconds;
      stiffness.value = mass.value * (real * real + other * other);
      // Never more than what still swings, or one point would jump far to the left.
      damping.value = Math.min(-2 * mass.value * real, 2 * Math.sqrt(stiffness.value * mass.value));
      change();
    }, 60));
  });

  function drawPlane() {
    picture ??= paintRegion(stabilityRegion(method.value, COLUMNS, ROWS, new Float64Array(WINDOW)), COLUMNS, ROWS);
    view.clear();
    const plot = planePlot();
    picture.draw(view.context, plot.left, plot.top, plot.right - plot.left, plot.bottom - plot.top, { smooth: true });
    plot.axes({ x: "Real part: damping", y: "Imaginary part: swinging", grid: false, xs: [-4, -3, -2, -1, 0, 1], ys: [-3, -2, -1, 0, 1, 2, 3], formatX: (v) => signed(v, 0), formatY: (v) => signed(v, 0) });
    plot.clip(() => {
      const [left, right, bottom, top] = WINDOW;
      plot.line([[left, 0], [right, 0]], fade(colors.muted, 0.6), 1);
      plot.line([[0, bottom], [0, top]], fade(colors.muted, 0.6), 1);
    });
    for (const [re, im] of state.points) {
      // A point beyond the picture waits at its edge.
      const seen = [clamp(re, WINDOW[0], WINDOW[1]), clamp(im, WINDOW[2], WINDOW[3])];
      plot.dot(seen, 7, state.growth > 1.004 ? colors.s2 : colors.s1);
    }
  }

  function drawMotion() {
    chart.clear();
    const seconds = step.value / 1000;
    const { context: c, width, height } = chart;
    const row = 0.3 * height;
    const at = Math.min(places.length - 1, Math.floor(time / seconds));
    const x = (v) => 0.52 * width + clamp(v, -1.15 * FAR, 1.15 * FAR) * 0.17 * width;
    const color = state.growth > 1.004 ? colors.s2 : colors.s1;

    // The wall, the spring, and the mass. A pale mass shows where the real one is.
    const size = 13 + 3 * mass.value;
    c.fillStyle = colors.muted;
    c.fillRect(10, row - 34, 5, 60);
    c.fillStyle = fade(colors.muted, 0.35);
    c.fillRect(x(exact[Math.min(399, Math.round((at * seconds * 399) / SECONDS))]) - size, row - size - 4, 2 * size, 2 * size);
    const end = x(places[at]) - size;
    c.beginPath();
    for (let i = 0; i <= 160; i++) {
      const t = i / 160;
      const px = 15 + t * (end - 15);
      const py = row - 4 + (t > 0.05 && t < 0.95 ? 9 * Math.sin(2 * Math.PI * 9 * t) : 0);
      if (i) c.lineTo(px, py);
      else c.moveTo(px, py);
    }
    c.strokeStyle = colors.muted;
    c.lineWidth = 2;
    c.stroke();
    c.fillStyle = mix(color, colors.stage, 0.1);
    c.fillRect(end, row - size - 4, 2 * size, 2 * size);

    const plot = new Plot(chart, { x: [0, SECONDS], y: [-FAR, FAR], box: [40, row + 44, -14, -38] });
    plot.axes({ x: "Seconds", y: "Place" });
    plot.clip(() => {
      plot.line(Array.from(exact, (v, i) => [(i * SECONDS) / 399, v]), colors.muted, 2, [5, 4]);
      const points = Array.from(places, (v, i) => [i * seconds, clamp(v, -50, 50)]);
      plot.line(points, color, 2);
      if (seconds > 0.03) for (const p of points) plot.dot(p, 3, color, { ring: false });
      plot.dot([at * seconds, clamp(places[at], -FAR, FAR)], 6, color);
    });
  }

  change();
  if (still) time = SECONDS / 2;
  return {
    redraw() {
      picture = null;
      dirty = true;
    },
    frame(dt) {
      if (!still) {
        const before = Math.floor(time / (step.value / 1000));
        time = (time + dt) % (SECONDS + 0.5);
        if (Math.floor(time / (step.value / 1000)) !== before) dirty = true;
      }
      if (dirty || view.dirty) drawPlane();
      if (dirty || chart.dirty) drawMotion();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
