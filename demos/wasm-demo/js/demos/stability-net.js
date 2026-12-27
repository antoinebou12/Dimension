// Many springs in a row, or a rod with heat. The stiffest part decides about the step of all.

import { View, colors, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { clamp } from "../math.js";

const MASSES = 14;
/** Seconds that a broken simulation stays on the picture. */
const PAUSE = 1.8;

export function mount(root, { StabilityNet }) {
  const kind = choice(root, "Example", [["springs", "Masses and springs"], ["heat", "Heat in a rod"]], "springs", (id) => {
    const springs = id === "springs";
    factor.input.parentElement.hidden = !springs;
    pieces.input.parentElement.hidden = springs;
    step.value = springs ? 80 : 100;
    start();
  });
  const canvas = stage(root, "The masses, or the temperature of each piece of the rod", "low");
  const line = stage(root, "All values of h times lambda on one line, with the border of the stability region", "small");
  line.style.marginTop = "0.75rem";
  legend(root, [["s1", "Calm"], ["s2", "Outside of the region"], ["muted", "Border"]]);
  const say = caption(root);
  const bar = controls(root);
  const step = bar.slider("Time step", { min: 2, max: 200, step: 1, value: 80, format: (v) => `${v} ms` }, () => read());
  const factor = bar.slider("Spring in the middle", { min: 1, max: 20, step: 0.5, value: 1, format: (v) => `${digits(v)} times as stiff` }, () => start());
  const pieces = bar.slider("Pieces of the rod", { min: 6, max: 50, step: 1, value: 20 }, () => start());
  bar.button("Start again", () => start());
  const numbers = readouts(root, { longest: "Longest safe step", quick: "Quick estimate", largest: "Largest h λ", result: "The simulation" });
  pieces.input.parentElement.hidden = true;

  const view = new View(canvas, { flat: true });
  const axis = new View(line, { flat: true });
  let net = null;
  let values = [];
  let rates = [];
  let late = 0;
  let broken = 0;
  let dirty = true;

  function start() {
    net?.free();
    net = kind.value === "springs" ? StabilityNet.springs(MASSES, factor.value) : StabilityNet.rod(pieces.value);
    [values, rates] = [net.values(), net.rates()];
    [late, broken] = [0, 0];
    read();
  }

  function read() {
    const seconds = step.value / 1000;
    const [longest, quick] = net.longest();
    const largest = seconds * rates.at(-1);
    const outside = Array.from(rates).filter((r) => r * seconds > 2).length;
    numbers.set({
      longest: `${digits(1000 * longest)} ms`,
      quick: `${digits(1000 * quick)} ms`,
      largest: digits(largest),
      result: outside ? "explodes" : "stays calm",
    });
    const some = outside === 1 ? "One value is" : `${outside} values are`;
    say(kind.value === "springs"
      ? outside
        ? `${some} beyond 2, and that is enough. Neighbors swing against each other, more with each step, until all of the row is gone.`
        : "All values are below 2, so nothing grows. Make the spring in the middle stiffer, and one value moves away from the others."
      : outside
        ? `${some} beyond 2. The heat of each piece jumps past the heat of its neighbors, and the zigzag grows.`
        : "All values are below 2, and the heat spreads calmly. Cut the rod into more pieces, and the same step is too long.");
    dirty = true;
  }

  function drawSprings() {
    const { context: c, width, height } = view;
    const x = (i) => 24 + (i * (width - 48)) / (MASSES + 1);
    const y = (v) => 0.6 * height - clamp(v, -3, 3) * 0.42 * height;
    for (let i = 0; i <= MASSES; i++) {
      const stiff = i === Math.floor(MASSES / 2) && factor.value > 1;
      c.beginPath();
      for (let k = 0; k <= 40; k++) {
        const t = k / 40;
        const wave = t > 0.15 && t < 0.85 ? 4 * Math.sin(2 * Math.PI * 5 * t) : 0;
        c.lineTo(x(i + t), y(values[i] + t * (values[i + 1] - values[i])) + wave);
      }
      c.strokeStyle = stiff ? colors.ink : colors.muted;
      c.lineWidth = stiff ? 2 + 0.12 * factor.value : 1.3;
      c.stroke();
    }
    for (let i = 0; i < values.length; i++) {
      const wall = i === 0 || i > MASSES;
      c.beginPath();
      if (wall) c.rect(x(i) - 4, y(0) - 26, 8, 52);
      else c.arc(x(i), y(values[i]), 8, 0, 7);
      c.fillStyle = wall ? colors.muted : Math.abs(values[i]) > 1.3 ? colors.s2 : colors.s1;
      c.fill();
    }
  }

  function drawHeat() {
    const plot = new Plot(view, { x: [0, 1], y: [-0.5, 1.5], box: [44, 24, -14, -20] });
    plot.axes({ y: "Temperature", xs: [], ys: [-0.5, 0, 0.5, 1, 1.5] });
    plot.clip(() => {
      const wide = 1 / (values.length - 1);
      for (let i = 1; i + 1 < values.length; i++) {
        const v = clamp(values[i], -5, 5);
        const good = v >= -0.02 && v <= 1.02;
        plot.bar((i - 0.46) * wide, (i + 0.46) * wide, Math.min(0, v), Math.max(0, v), good ? mix(colors.high, colors.low, clamp(v, 0, 1)) : colors.s2);
      }
      plot.line([[0, 0], [1, 0]], colors.muted, 1);
    });
  }

  function drawAxis() {
    axis.clear();
    const seconds = step.value / 1000;
    const heat = kind.value === "heat";
    const end = Math.max(3, 1.08 * seconds * rates.at(-1));
    // Heat lives on the negative real axis, so its numbers run to the left.
    const plot = new Plot(axis, { x: heat ? [-end, 0.1] : [0, end], y: [0, 1], box: [24, 26, -24, -42] });
    const middle = 0.4;
    plot.axes({ x: heat ? "z = h λ on the real axis" : "z = h λ = h ω on the imaginary axis", ys: [], formatX: (v) => digits(v).replace("-", "−") });
    plot.bar(heat ? -2 : 0, heat ? 0 : 2, 0, 1, fade(colors.s1, 0.14));
    plot.line([[heat ? -2 : 2, 0], [heat ? -2 : 2, 1]], colors.muted, 2);
    plot.label(plot.px(heat ? -2 : 2), plot.top - 8, "border", { align: "center", light: true, color: colors.muted });
    for (const rate of rates) {
      const z = seconds * rate;
      plot.dot([heat ? -z : z, middle], 5.5, z > 2 ? colors.s2 : colors.s1);
    }
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (broken) {
        broken += dt;
        if (broken > PAUSE) start();
      } else {
        // Only whole steps, so a long step looks as it is.
        late = Math.min(late + dt, 0.25);
        const seconds = step.value / 1000;
        const steps = Math.floor(late / seconds);
        if (steps) {
          late -= steps * seconds;
          if (net.advance(seconds, steps)) broken = dt;
          values = net.values();
          dirty = true;
        }
      }
      if (dirty || view.dirty) {
        view.clear();
        if (kind.value === "springs") drawSprings();
        else drawHeat();
      }
      if (dirty || axis.dirty) drawAxis();
      dirty = view.dirty = axis.dirty = false;
    },
  };
}
