// A shaken box with a few large grains below many small ones.

import { View, colors, fade, mix, sequential } from "../view.js";
import { controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot, ticks } from "../plot.js";
import { Pacer, drawGrains, drawWalls } from "../grains.js";

const SMALL = 0.006;
/** The small grains get one color for each layer that they started in. */
const LAYERS = 4;
const LEVEL = 0.2;

export function mount(root, { GrainShaker }) {
  const [WIDTH, HEIGHT] = GrainShaker.size();
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A shaken box. A few large grains start at the bottom, below many small ones.", "tall");
  legend(left, [["s2", "Large grain"], ["seq-0", "Small grain from the bottom"], ["seq-1", "Small grain from the top"]]);
  const bar = controls(right);
  const ratio = bar.slider("Size of the large grains", { min: 1, max: 3, step: 0.25, value: 3, format: (v) => `${digits(v)} times` }, () => restart());
  const shaking = bar.slider("Strongest push of the box", { min: 0, max: 4, step: 0.25, value: 3, format: (v) => `${digits(v)} g` }, (v) => box.setShaking(v));
  const wall = bar.slider("Friction of the walls", { min: 0, max: 0.8, step: 0.1, value: 0.5 }, (v) => box.setWallFriction(v));
  const buttons = controls(right);
  buttons.button("Start again", () => restart());
  const numbers = readouts(right, { climb: "Small grains below a large one", clock: "Time", speed: "Speed of the simulation" });
  right.append(h("h3", {}, "How high are the large grains?"));
  const small = new View(stage(right, "Part of the small grains that lie below a large one, over time", "low"), { flat: true });
  const view = new View(canvas, { flat: true, target: [0, 0.165, 0], fit: [0.15, 0.185] });
  let pacer = new Pacer(1 / 240, 7);
  let box = null;
  let starts = [];
  let history = [];

  function restart() {
    box?.free();
    box = new GrainShaker(SMALL, ratio.value, 1);
    box.setShaking(shaking.value);
    box.setWallFriction(wall.value);
    starts = box.starts();
    history = [[0, box.climb]];
    pacer = new Pacer(1 / 240, 7);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const { context: c, scale } = view;
    c.save();
    c.translate(0, -box.shift * scale);
    const layers = Array.from({ length: LAYERS }, (_, i) => sequential(0.12 + (0.7 * i) / (LAYERS - 1)));
    const large = box.large;
    const paint = (i) => (i < large ? colors.s2 : layers[Math.min(LAYERS - 1, Math.floor((LAYERS * starts[i]) / LEVEL))]);
    drawGrains(view, box.grains(), paint);
    const w = 0.5 * WIDTH;
    drawWalls(view, [[[-w, HEIGHT - 0.03], [-w, 0]], [[-w, 0], [w, 0]], [[w, 0], [w, HEIGHT - 0.03]]]);
    c.restore();
  }

  function drawCurve() {
    small.clear();
    const end = Math.max(20, history.at(-1)[0]);
    const plot = new Plot(small, { x: [0, end], y: [0, 1], box: [48, 14, -14, -38] });
    plot.axes({ x: "Seconds", xs: ticks(0, end, 4), ys: [0, 0.5, 1], formatY: (v) => ["bottom", "middle", "top"][2 * v] });
    plot.band(history.map(([t, climb]) => [t, 0, climb]), fade(colors.s2, 0.18));
    plot.line(history, mix(colors.s2, colors.ink, 0.1), 2.5);
  }

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      const done = pacer.run(dt, (time) => box.advance(time));
      if (done) {
        const clock = box.clock;
        if (clock - history.at(-1)[0] >= 0.1) history.push([clock, box.climb]);
        numbers.set({ climb: `${Math.round(100 * box.climb)} %`, clock: `${digits(clock, 3)} s`, speed: `${Math.round(100 * pacer.speed)} % of real time` });
      }
      if (done || view.dirty || small.dirty) {
        draw();
        drawCurve();
      }
      view.dirty = small.dirty = false;
    },
  };
}
