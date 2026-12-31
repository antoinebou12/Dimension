// Four strips of the same wood: what makes a fire fast?

import { View, colors, mix } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const [COLUMNS, ROWS, CELL] = [120, 9, 5];
const LANES = [
  { id: "calm", name: "Flat, no wind", wind: 0, slope: 0 },
  { id: "wind", name: "Wind of 5 m/s", wind: 5, slope: 0 },
  { id: "up", name: "20° uphill", wind: 0, slope: 20 },
  { id: "both", name: "Both", wind: 5, slope: 20 },
];
/** Seconds of the fire in one second, and in one step. */
const [FASTER, STEP] = [60, 2];
const WINDS = [0, 2.5, 5, 7.5, 10, 12.5, 15];
const SLOPES = [0, 5, 10, 15, 20, 25, 30];
const LABEL = 26;

export function mount(root, { FireStripLab, wildfireSpeed }) {
  const canvas = stage(root, "Four strips of wood from above. The fire starts at the left end of each, and runs to the right.", "");
  const say = caption(root);
  const bar = controls(root);
  const water = bar.slider("Water in the trees", { min: 20, max: 140, step: 20, value: 60, format: (v) => `${v} %` }, () => restart());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, Object.fromEntries(LANES.map(({ id, name }) => [id, name])));
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [one, other] = ["Faster with the wind", "Faster uphill"].map((title) => h("div", {}, h("h3", {}, title)));
  pair.append(one, other);
  const byWind = new View(stage(one, "Speed of the fire for different winds, compared with a tenth of the wind", ""), { flat: true });
  const bySlope = new View(stage(other, "Speed of the fire for different slopes, compared with the rule that it doubles every ten degrees", ""), { flat: true });
  legend(root, [["s1", "This program"], ["muted", "Rules of thumb: a tenth of the wind, and twice as fast for every 10°"]]);
  const view = new View(canvas, { flat: true });
  let labs, clock, wait, arrived, found;

  function restart() {
    labs?.forEach((lab) => lab.free());
    labs = LANES.map(({ wind, slope }) => new FireStripLab(COLUMNS, ROWS, wind, slope, water.value / 100));
    [clock, wait, arrived, found] = [0, 0, LANES.map(() => 0), { wind: [], slope: [] }];
  }

  /** One more point of the plots, so that no frame takes long. */
  function measure() {
    const wet = water.value / 100;
    const { wind, slope } = found;
    if (wind.length < WINDS.length) wind.push([WINDS[wind.length], wildfireSpeed(WINDS[wind.length], 0, wet)]);
    else if (slope.length < SLOPES.length) slope.push([SLOPES[slope.length], wildfireSpeed(0, SLOPES[slope.length], wet)]);
  }

  const color = (state) => {
    if (state >= 4) return "#2b2726";
    if (state >= 2) return mix("#ffd35c", "#c43a14", state - 2);
    return mix("#3f7a45", "#a5803f", state);
  };

  function drawStrips() {
    const { context: c, width, height } = view;
    view.clear();
    const lane = height / LANES.length;
    const size = Math.min(width / COLUMNS, (lane - LABEL) / ROWS);
    const left = (width - size * COLUMNS) / 2;
    LANES.forEach(({ name }, k) => {
      const top = k * lane + LABEL - 2;
      labs[k].states().forEach((state, i) => {
        const [x, y] = [left + (i % COLUMNS) * size, top + Math.floor(i / COLUMNS) * size];
        c.fillStyle = color(state);
        c.beginPath();
        c.arc(x + size / 2, y + size / 2, size * (state >= 4 ? 0.22 : 0.46), 0, 7);
        c.fill();
      });
      c.font = "600 13px system-ui, sans-serif";
      c.fillStyle = colors.ink;
      c.textAlign = "left";
      c.fillText(name, left, top - 7);
      c.textAlign = "right";
      const words = arrived[k] ? `${Math.round(arrived[k] / 60)} min` : labs[k].burns() ? `${labs[k].front()} m` : "went out";
      c.fillStyle = colors.muted;
      c.fillText(words, left + size * COLUMNS, top - 7);
    });
  }

  function drawPlot(target, points, x, rule, label) {
    target.clear();
    const most = Math.max(0.4, ...points.map((p) => p[1]), ...x.map(rule).slice(0, 5));
    const plot = new Plot(target, { x: [0, x.at(-1)], y: [0, 1.12 * most], box: [54, 12, -12, -36] });
    plot.axes({ x: label, formatY: (v) => `${v} m/s` });
    plot.clip(() => {
      const steps = Array.from({ length: 31 }, (_, i) => (i / 30) * x.at(-1));
      plot.line(steps.map((v) => [v, rule(v)]), colors.muted, 2, [6, 5]);
      plot.line(points, colors.s1, 2.5);
    });
    plot.clip(() => points.forEach((p) => plot.dot(p, 4, colors.s1)));
  }

  function draw() {
    drawStrips();
    drawPlot(byWind, found.wind, WINDS, (v) => v / 10, "Speed of the wind in m/s");
    const flat = found.wind[0]?.[1] ?? 0;
    drawPlot(bySlope, found.slope, SLOPES, (v) => flat * 2 ** (v / 10), "Slope in degrees");
    const pace = (k) => (arrived[k] ? `${((COLUMNS * CELL) / arrived[k]).toFixed(2)} m/s` : labs[k].burns() ? "running" : "0 m/s");
    numbers.set(Object.fromEntries(LANES.map(({ id }, k) => [id, pace(k)])));
    const done = arrived[3] || !labs[3].burns();
    say(done ? (labs[0].burns() || arrived[0] ? "Wind and slope do the same thing: they lean the flames toward trees that do not burn yet. If both push the same way, the fire is faster than each of them alone." : "Without wind and slope, this wood is too wet to burn. With them, more heat lands ahead, and it burns after all.")
      : "All four strips have the same trees and started at the same time.");
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      wait += Math.min(dt, 0.05) * FASTER;
      for (; wait >= STEP; wait -= STEP) {
        clock += STEP;
        labs.forEach((lab, k) => {
          lab.step(STEP);
          if (!arrived[k] && lab.front() >= COLUMNS * CELL) arrived[k] = clock;
        });
      }
      measure();
      draw();
    },
  };
}
