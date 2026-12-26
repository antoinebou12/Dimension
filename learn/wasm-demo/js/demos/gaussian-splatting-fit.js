// Blobs that learn to look like a picture.

import { Pixels } from "../pixels.js";
import { lineChart } from "../chart.js";
import { View, colors, fade } from "../view.js";
import { Stopwatch, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { fixed } from "../language.js";

const [WIDTH, HEIGHT] = [128, 80];
const [STEPS, BUDGET, EVERY] = [1500, 8, 20];
const NUMBERS = 9;

export function mount(root, { SplatFit }) {
  const refresh = () => (dirty = true);
  const kind = choice(root, "What to show", [["blobs", "Soft blobs"], ["shapes", "The shape of each blob"]], "blobs", refresh);
  const row = h("div", { class: "pair" });
  root.append(row);
  const goal = new View(stage(row, "The picture to learn: a lighthouse at the sea", "photo"), { orbit: false });
  const view = new View(stage(row, "The picture out of blobs", "photo"), { orbit: false });
  const bar = controls(root);
  const play = bar.button("Pause", () => run(!playing));
  play.classList.add("play");
  bar.button("One step", () => {
    run(false);
    learn(1);
  });
  bar.button("Start again", () => restart());
  const count = bar.slider("Number of blobs", { min: 10, max: 600, step: 10, value: 300 }, () => restart());
  const grow = bar.toggle("Start with fewer and add more", true, () => restart());
  const numbers = readouts(root, { steps: "Steps", count: "Blobs now", error: "Typical difference", time: "Time for a step" });
  const chart = lineChart(root, { title: "How far the picture is off, from 0 to 255", x: "Step", y: "Difference", format: (v) => digits(v, 2), height: 220 });

  const [target, picture] = [new Pixels(WIDTH, HEIGHT), new Pixels(WIDTH, HEIGHT)];
  const watch = new Stopwatch();
  let fit = null;
  let playing = false;
  let points = [];
  let before = [];
  let dirty = true;

  function run(on) {
    playing = on;
    play.textContent = on ? "Pause" : "Play";
    if (on && fit.steps() >= STEPS) restart();
  }

  function restart() {
    // The last run stays in the chart, so that you can compare.
    if (points.length > 5) before = points;
    points = [];
    fit?.free();
    fit = new SplatFit(WIDTH, HEIGHT, grow.checked ? Math.ceil(count.value / 4) : count.value, count.value);
    target.rgb(fit.target());
    watch.value = 0;
    refresh();
    run(true);
  }

  function learn(steps) {
    const at = fit.steps();
    const [error] = watch.run(() => fit.learn(steps));
    if (at % EVERY === 0) points.push([at, error]);
    numbers.set({ error: fixed(error, 1) });
    refresh();
  }

  function shapes() {
    const { context: c } = view;
    const scale = view.width / WIDTH;
    const blobs = fit.blobs();
    // The first blob is in front, so it comes last.
    for (let i = blobs.length - NUMBERS; i >= 0; i -= NUMBERS) {
      const [x, y, a, b, angle, ...rest] = blobs.subarray(i, i + NUMBERS);
      const tone = rest.slice(0, 3).map((v) => Math.round(255 * Math.max(0, Math.min(1, v))));
      c.beginPath();
      c.ellipse(x * scale, y * scale, 0.8 * a * scale, 0.8 * b * scale, angle, 0, 7);
      c.fillStyle = `rgba(${tone}, ${0.25 + 0.75 * rest[3]})`;
      c.fill();
      c.strokeStyle = fade(colors.ink, 0.35);
      c.lineWidth = 0.75;
      c.stroke();
    }
  }

  function draw() {
    goal.clear();
    target.draw(goal.context, 0, 0, goal.width, goal.height, { smooth: true });
    view.clear();
    if (kind.value === "blobs") picture.rgba(fit.picture()).draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    else shapes();
    numbers.set({ steps: `${fit.steps()} of ${STEPS}`, count: fit.blobs().length / NUMBERS, time: watch.value ? `${digits(watch.value, 2)} ms` : "–" });
    chart.update({ series: [
      ...(before.length ? [{ name: "The run before", points: before, quiet: true }] : []),
      { name: "This run", color: "s1", points: points.length ? points : [[0, NaN]] },
    ] });
  }

  restart();
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) run(false);
  return {
    redraw: refresh,
    frame() {
      const start = performance.now();
      while (playing && performance.now() - start < BUDGET) {
        learn(1);
        if (fit.steps() >= STEPS) run(false);
      }
      if (dirty || goal.dirty || view.dirty) draw();
      dirty = goal.dirty = view.dirty = false;
    },
  };
}
