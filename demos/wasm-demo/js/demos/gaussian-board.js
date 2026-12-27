// Balls fall through a board of pins, and the bins where they land form a bell.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { controls, legend, readouts, stage } from "../ui.js";

const MOST = 20_000;
/** Seconds from one row of pins to the next. */
const ROW_TIME = 0.14;

export function mount(root, { GaussianBoard }) {
  const canvas = stage(root, "Balls fall through rows of pins into bins. A bell curve lies over the bins.", "tall");
  legend(root, [["s2", "Falling balls"], ["s1", "Balls in each bin"], ["s3", "The Gaussian of the theory"]]);
  const bar = controls(root);
  const rows = bar.slider("Rows of pins", { min: 1, max: 16, value: 12 }, () => restart());
  const right = bar.slider("Chance to go right", { min: 0.1, max: 0.9, step: 0.05, value: 0.5, format: (v) => `${Math.round(100 * v)}%` }, () => restart());
  const run = bar.button("Pause", () => go(!running));
  bar.button("One ball", () => {
    go(false);
    release(1);
  });
  bar.button("1000 at once", () => {
    for (const path of board.drop(Math.min(1000, MOST - count()))) land(path);
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, {
    balls: "Balls", mean: "Their mean", "mean-theory": "Theory: n · p", spread: "Their σ", "spread-theory": "Theory: √(n · p · (1 − p))",
  });

  const view = new View(canvas, { flat: true });
  let board = null;
  // The balls that have landed. The others of the board are still falling.
  let bins = [];
  let falling = [];
  let running = true;
  let wait = 0;
  let dirty = true;

  const count = () => board.summary()[0];

  function go(on) {
    running = on;
    run.textContent = on ? "Pause" : "Go on";
  }

  function restart() {
    board?.free();
    board = new GaussianBoard(rows.value, right.value);
    bins = new Array(rows.value + 1).fill(0);
    falling = [];
    wait = 1;
    go(true);
    dirty = true;
  }

  /** How often the ball went to the right in its first rows. */
  function rights(path, row) {
    let sum = 0;
    for (let i = 0; i < row; i++) sum += (path >> i) & 1;
    return sum;
  }

  function release(balls) {
    for (const path of board.drop(Math.min(balls, MOST - count()))) falling.push({ path, time: 0 });
    dirty = true;
  }

  function land(path) {
    bins[rights(path, rows.value)] += 1;
    dirty = true;
  }

  function draw() {
    const n = rows.value;
    const c = view.context;
    view.clear();
    const middle = Math.round(0.5 * view.height);
    const landed = bins.reduce((a, b) => a + b, 0);
    const [balls, counted, spread, mean, deviation] = board.summary();
    const xs = Float64Array.from({ length: 141 }, (_, i) => -0.75 + ((n + 1.5) * i) / 140);
    const curve = board.heights(xs);
    const tallest = Math.max(10, 1.12 * Math.max(...bins), 1.12 * landed * Math.max(...curve));
    const plot = new Plot(view, { x: [-0.75, n + 0.75], y: [0, tallest], box: [44, middle + 16, -14, -40] });
    bins.forEach((balls, i) => {
      plot.bar(i - 0.42, i + 0.42, 0, tallest, fade(colors.shape, 0.16));
      if (balls) plot.bar(i - 0.42, i + 0.42, 0, balls, fade(colors.s1, 0.85));
    });
    if (landed) plot.clip(() => plot.line(Array.from(xs, (x, i) => [x, landed * curve[i]]), colors.s3, 2.5));
    plot.axes({ xs: bins.map((_, i) => i), x: "How often a ball went to the right" });

    // At a pin, a ball moves by half a bin to one side. So it starts above the middle of all bins.
    const top = 26;
    const step = (middle - 8 - top) / n;
    const size = Math.max(1.8, Math.min(4, 0.1 * step + 1));
    const radius = Math.max(3, Math.min(7, 0.3 * (plot.px(1) - plot.px(0)), 0.35 * step));
    const pin = (row, went) => [plot.px(went + (n - row) / 2), top + row * step];
    c.fillStyle = colors.muted;
    for (let row = 0; row < n; row++) {
      for (let went = 0; went <= row; went++) {
        c.beginPath();
        c.arc(...pin(row, went), size, 0, 7);
        c.fill();
      }
    }
    c.fillStyle = colors.s2;
    for (const { path, time } of falling) {
      const row = Math.min(n, Math.floor(time / ROW_TIME));
      const t = time / ROW_TIME - row;
      let [x, y] = pin(row, rights(path, row));
      y -= radius + size;
      if (row < n) {
        // A small jump at the pin, and then a fall to the next one.
        const [next, below] = pin(row + 1, rights(path, row + 1));
        x += (next - x) * t;
        y += (below - radius - size - y) * (1.7 * t * t - 0.7 * t);
      } else {
        y += (plot.py(bins[rights(path, n)]) - radius - y) * t * t;
      }
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
      c.fill();
    }

    numbers.set({
      balls: balls.toLocaleString("en-US"),
      mean: balls ? counted.toFixed(2) : "–",
      "mean-theory": mean.toFixed(2),
      spread: balls > 1 ? spread.toFixed(2) : "–",
      "spread-theory": deviation.toFixed(2),
    });
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      const end = (rows.value + 1) * ROW_TIME;
      if (falling.length) {
        for (const ball of falling) {
          ball.time += dt;
          if (ball.time >= end) land(ball.path);
        }
        falling = falling.filter((ball) => ball.time < end);
        dirty = true;
      }
      wait += dt;
      // Slow at first, so that you can follow single balls, and then more and more.
      const balls = count();
      if (running && balls < MOST && wait > (balls < 4 ? 0.5 : Math.max(0.03, 1.2 / balls))) {
        release(Math.ceil(balls / 300) || 1);
        wait = 0;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
