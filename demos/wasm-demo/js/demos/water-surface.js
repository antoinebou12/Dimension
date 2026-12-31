// From balls to water: each step of a renderer for particles, in real time.

import { lineChart } from "../chart.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { View, colors } from "../view.js";

const STEPS = {
  0: ["Particles", "This is all that the simulation knows: where each particle is. Drawn as balls, it looks like a box of marbles."],
  1: ["Distance", "For each pixel, keep only the distance to the nearest ball. Bright is near."],
  2: ["Smooth distance", "Each pixel takes a mean of its neighbors. The bumps melt into one surface, but drops in front of it must not melt into the water behind them."],
  3: ["Slopes", "Neighbors with different distances form a slope. Its direction, here as a color, says where light goes."],
  4: ["Thickness", "The ways of a ray through all balls add up, and a simple blur takes the stains away. Where the water is deep, less light comes through."],
  5: ["Water", "The slope bends the view of the tiles and reflects the sky, and the thickness gives the color."],
};
const FILTERS = [["2", "Narrow range"], ["1", "Bilateral"], ["0", "Simple blur"]];

export function mount(root, { Splash }) {
  const step = choice(root, "Step", Object.entries(STEPS).map(([id, [name]]) => [id, name]), "5", () => change());
  const canvas = stage(root, "Water with waves and a jet that falls into it. An orange line marks the row of the chart.");
  canvas.tabIndex = 0;
  canvas.style.cursor = "ns-resize";
  const say = caption(root);
  const row = controls(root);
  const pause = row.button("Pause", () => {
    moving = !moving;
    pause.textContent = moving ? "Pause" : "Play";
  });
  const filter = row.select("Filter", FILTERS, "2", () => change());
  const reach = row.slider("Reach of the filter", { min: 0, max: 36, value: 18, format: (v) => `${v} pixels` }, () => change());
  const spacing = row.slider("Distance of the particles", { min: 6, max: 18, value: 10, format: (v) => `${v} pixels` }, () => start());
  const out = readouts(root, { count: "Particles", time: "Time for a picture" });
  const chart = lineChart(root, { title: "Distance along the orange line", x: "Place", y: "Distance", height: 170 });
  const view = new View(canvas, { flat: true });
  const [WIDTH, HEIGHT] = [Splash.width(), Splash.height()];
  const image = new Pixels(WIDTH, HEIGHT);
  let splash = null;
  let moving = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let time = 1.3;
  let cut = 0.47;
  let dirty = true;
  let cost = 0;
  let shown = 0;
  let box = { x: 0, y: 0, scale: 1 };
  pause.textContent = moving ? "Pause" : "Play";

  function start() {
    splash?.free();
    splash = new Splash(spacing.value);
    change();
  }

  function change() {
    dirty = true;
    shown = 0;
    say(STEPS[step.value][1]);
  }

  /** Runs of pixels with water, so that the chart does not draw a line across a gap. */
  function runs(values) {
    const parts = [[]];
    values.forEach((v, x) => (v < 0 ? parts.at(-1).length && parts.push([]) : parts.at(-1).push([x, v])));
    return parts.reduce((a, b) => (b.length > a.length ? b : a), []);
  }

  function draw() {
    const before = performance.now();
    splash.moveTo(time);
    splash.smooth(Number(filter.value), reach.value);
    image.rgba(splash.picture(Number(step.value)));
    cost += 0.1 * (performance.now() - before - cost);
    view.clear();
    box = image.fit(view, { smooth: true });
    const c = view.context;
    const y = box.y + cut * HEIGHT * box.scale;
    c.beginPath();
    c.moveTo(box.x, y);
    c.lineTo(box.x + WIDTH * box.scale, y);
    c.strokeStyle = colors.s2;
    c.lineWidth = 2;
    c.stroke();
    // The chart is slower than the picture.
    if (performance.now() - shown > 250) {
      shown = performance.now();
      const values = splash.row(Math.round(cut * HEIGHT));
      chart.update({
        series: [
          { name: "Balls", color: "muted", points: runs(Array.from(values.subarray(0, WIDTH))) },
          { name: "After the filter", color: "s2", points: runs(Array.from(values.subarray(WIDTH))) },
        ],
      });
      out.set({ count: splash.count, time: `${cost.toFixed(1)} ms` });
    }
  }

  const moveCut = (part) => {
    cut = Math.max(0.05, Math.min(0.95, part));
    dirty = true;
    shown = 0;
  };
  const follow = (e) => {
    const { top } = canvas.getBoundingClientRect();
    moveCut((e.clientY - top - box.y) / (HEIGHT * box.scale));
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    follow(e);
  });
  canvas.addEventListener("pointermove", (e) => canvas.hasPointerCapture(e.pointerId) && follow(e));
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowUp: -0.03, ArrowDown: 0.03 }[e.key];
    if (!by) return;
    e.preventDefault();
    moveCut(cut + by);
  });

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (moving) time += dt;
      if (!moving && !dirty && !view.dirty) return;
      dirty = view.dirty = false;
      draw();
    },
  };
}
