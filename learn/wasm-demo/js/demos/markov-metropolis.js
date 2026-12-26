// Metropolis sampling: a walk that visits each place as often as it is high.

import { View, colors, fade, mix, rgb } from "../view.js";
import { Plot, label } from "../plot.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const SIDE = 120;
const SHAPES = [["banana", "Bent valley"], ["hills", "Two hills"]];
const MOST = 60_000;
const BINS = 40;

export function mount(root, { MetropolisWalk, metropolisLandscape }) {
  const shape = choice(root, "Shape", SHAPES, "banana", () => restart());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const map = new View(stage(left, "A map of the heights, with the path of the walk and its samples"), { flat: true, fit: [3, 3] });
  const chart = new View(stage(right, "A histogram of the horizontal position of all samples, next to the exact curve", "low"), { flat: true });
  const numbers = readouts(right, { steps: "Steps", accepted: "Went there", error: "Error of the histogram" });
  legend(root, [["s1", "Samples"], ["s3", "Last step: accepted"], ["s2", "Last step: rejected"]]);
  const say = caption(root);
  const bar = controls(root);
  const reach = bar.slider("Length of a step", { min: 0.05, max: 4, step: 0.05, value: 0.8, format: (v) => v.toFixed(2) }, () => restart());
  const run = bar.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  bar.button("One step", () => {
    running = false;
    run.textContent = "Go on";
    advance(1);
  });
  bar.button("Start again", () => restart());

  let walk = null;
  let image = null;
  let exact = [];
  let bins = [];
  let trail = [];
  let points = [];
  let [steps, accepted, wait] = [0, 0, 0];
  let running = true;
  let dirty = true;
  let heights = [];

  function restart() {
    walk?.free();
    walk = new MetropolisWalk(shape.value);
    heights = metropolisLandscape(shape.value, SIDE);
    paint();
    // The exact curve: the sum of each column of the map.
    const sums = Array.from({ length: BINS }, () => 0);
    heights.forEach((v, i) => (sums[Math.floor(((i % SIDE) * BINS) / SIDE)] += v));
    const all = sums.reduce((a, b) => a + b, 0);
    exact = sums.map((v) => v / all);
    bins = exact.map(() => 0);
    [trail, points] = [[], []];
    [steps, accepted, wait] = [0, 0, 0];
    running = true;
    run.textContent = "Pause";
    dirty = true;
  }

  function paint() {
    const highest = Math.max(...heights);
    const table = Array.from({ length: 256 }, (_, i) => rgb(mix(colors.stage, colors.shape, Math.sqrt(i / 255))));
    image = new Pixels(SIDE, SIDE).paint((i) => table[Math.round((255 * heights[i]) / highest)]);
  }

  function advance(count) {
    const flat = walk.walk(count, reach.value);
    for (let i = 0; i < flat.length; i += 7) {
      const [x, y, toX, toY, ratio, went] = flat.subarray(i, i + 7);
      const at = went ? [toX, toY] : [x, y];
      steps += 1;
      accepted += went;
      const bin = Math.floor(((at[0] + 3) / 6) * BINS);
      if (bin >= 0 && bin < BINS) bins[bin] += 1;
      points.push(at);
      trail.push({ from: [x, y], to: [toX, toY], ratio, went });
    }
    if (points.length > 4000) points = points.slice(-4000);
    trail = trail.slice(-14);
    dirty = true;
  }

  function draw() {
    map.clear();
    const c = map.context;
    const [x0, y0] = map.project([-3, 3, 0]);
    const wide = 6 * map.scale;
    image.draw(c, x0, y0, wide, wide, { smooth: true });
    c.save();
    c.beginPath();
    c.rect(x0, y0, wide, wide);
    c.clip();
    const pixel = ([x, y]) => map.project([x, y, 0]);
    c.fillStyle = fade(colors.s1, 0.55);
    for (const p of points) {
      const [x, y] = pixel(p);
      c.fillRect(x - 1, y - 1, 2, 2);
    }
    trail.forEach(({ from, to, went }, i) => {
      if (!went && i < trail.length - 1) return;
      const last = i === trail.length - 1;
      const [p, q] = [pixel(from), pixel(to)];
      c.beginPath();
      c.moveTo(p[0], p[1]);
      c.lineTo(q[0], q[1]);
      c.strokeStyle = last ? (went ? colors.s3 : colors.s2) : fade(colors.ink, (0.6 * i) / trail.length);
      c.lineWidth = last ? 2.5 : 1.5;
      c.setLineDash(last && !went ? [4, 5] : []);
      c.stroke();
      c.setLineDash([]);
      if (!last) return;
      for (const [at, color, r] of [[q, went ? colors.s3 : colors.s2, 6], [p, colors.ink, 4]]) {
        c.beginPath();
        c.arc(at[0], at[1], r, 0, 7);
        c.fillStyle = color;
        c.fill();
      }
    });
    c.restore();

    chart.clear();
    const highest = 1.25 * Math.max(...exact);
    const plot = new Plot(chart, { x: [-3, 3], y: [0, highest], box: [14, 26, -14, -36] });
    plot.clip(() => bins.forEach((n, i) => n && plot.bar(-3 + (6 * i) / BINS, -3 + (6 * (i + 0.9)) / BINS, 0, n / steps, fade(colors.s1, 0.75))));
    plot.line(exact.map((v, i) => [-3 + (6 * (i + 0.5)) / BINS, v]), colors.ink, 2);
    plot.axes({ ys: [], x: "Horizontal position" });
    label(chart.context, 14, 18, "How often the walk is there, and the exact curve", { light: true, color: colors.muted });

    const last = trail.at(-1);
    if (last) {
      const ratio = last.ratio >= 100 ? "more than 100" : last.ratio.toFixed(2);
      if (last.ratio >= 1) say(`The new place is higher: ${ratio} times. The walk always goes there.`);
      else if (last.went) say(`The new place has ${ratio} of the height. The walk goes there with this chance, and this time it went.`);
      else say(`The new place has ${ratio} of the height. The walk goes there with this chance, and this time it stayed.`);
    }
    // Half of the sum of all differences: the share of samples that lie in the wrong bin.
    const wrong = bins.reduce((sum, n, i) => sum + Math.abs(n / Math.max(1, steps) - exact[i]), 0) / 2;
    numbers.set({
      steps: steps.toLocaleString("en-US"),
      accepted: steps ? `${Math.round((100 * accepted) / steps)}%` : "–",
      error: steps ? `${(100 * wrong).toFixed(1)}%` : "–",
    });
  }

  restart();
  return {
    redraw() {
      paint();
      dirty = true;
    },
    frame(dt) {
      if (running && steps < MOST) {
        wait += dt;
        // Slow at first, to read what happens, and then faster and faster.
        if (steps >= 12 || wait > 0.6) {
          advance(Math.min(MOST - steps, steps < 12 ? 1 : Math.ceil(steps / 80)));
          wait = 0;
        }
      }
      if (dirty || map.dirty || chart.dirty) draw();
      dirty = map.dirty = chart.dirty = false;
    },
  };
}
