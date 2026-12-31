// A layer of dry sand and one of mud on the same slope, made of material points, and the steepest slope for
// each thickness.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { kindOf } from "../mud.js";
import { clamp } from "../math.js";

const CELL = 0.025;
const [LONG, HIGH] = [1.6, 0.45];
/** The layer lies between these two places at the start. */
const [FROM, TO] = [0.1, 0.92];
const [THIN, THICK] = [0.05, 0.24];
/** Shear rates per second above this count as flowing. */
const FLOWS = 0.25;
const STEP = 1 / 60;

export function mount(root, { MpmLab, mudOfWater, mudSteepest, mudLayer }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const canvas = stage(left, "Two slopes from the side, with sand above and mud below", "tall");
  legend(left, [["s2", "Flows inside"], ["s1", "Speed for a long layer"]]);
  right.append(h("h3", {}, "How steep can it get?"));
  const chartCanvas = stage(right, "The steepest slope for each thickness, for sand and mud. Drag the point to change the slope and the thickness");
  const bar = controls(root);
  const angle = bar.slider("Slope", { min: 0, max: 45, value: 22, format: (v) => `${v}°` }, () => tilt());
  const thick = bar.slider("Thickness", { min: 100 * THIN, max: 100 * THICK, value: 16, format: (v) => `${v} cm` }, () => start());
  const water = bar.slider("Water in the mud", { min: 45, max: 72, value: 60, format: (v) => `${v} % · ${kindOf(v / 100)}` }, () => soak());
  iconButton(bar, "again", "Start again", () => start());
  const numbers = readouts(root, { sand: "Sand stays up to", mud: "Mud stays up to", plug: "Moves as one piece", speed: "Fastest mud" });
  const say = caption(root);

  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [0.9, 0.9] });
  const chart = new View(chartCanvas, { flat: true });
  const labs = [new MpmLab(LONG / CELL, HIGH / CELL, CELL), new MpmLab(LONG / CELL, HIGH / CELL, CELL)];
  const SAND = mudOfWater(0);
  labs[0].addMud(SAND);
  labs[1].addMud(mudOfWater(0.6));
  const heights = Array.from({ length: 50 }, (_, i) => 0.02 + (0.24 * i) / 49);
  const sandLimit = mudSteepest(SAND, new Float64Array([0.1]))[0];
  let mud, limits, dirty = true, debt = 0, time = 0;

  function soak() {
    mud = mudOfWater(water.value / 100);
    labs[1].setMud(0, mud);
    limits = mudSteepest(mud, new Float64Array(heights));
    time = 0;
    dirty = true;
  }

  function tilt() {
    const a = (angle.value * Math.PI) / 180;
    for (const lab of labs) lab.setWorld(9.81 * Math.sin(a), -9.81 * Math.cos(a), 0.6, true);
    time = 0;
    dirty = true;
  }

  function start() {
    for (const lab of labs) {
      lab.clear();
      lab.addBlock(0, FROM, 0, TO, thick.value / 100);
    }
    tilt();
  }

  const layer = () => mudLayer(mud, thick.value / 100, angle.value, 25);
  const steepest = () => mudSteepest(mud, new Float64Array([thick.value / 100]))[0];

  /** The point in the chart changes both sliders. */
  let plot;
  draggable(chart, () =>
    plot ? [plot.handle([thick.value, angle.value], (x, y) => {
      const [t, a] = [Math.round(clamp(x, 100 * THIN, 100 * THICK)), Math.round(clamp(y, 0, 45))];
      if (t !== thick.value) {
        thick.value = t;
        start();
      }
      if (a !== angle.value) {
        angle.value = a;
        tilt();
      }
    }, 500)] : [],
  );

  /** One slope with the lower end on the right. `top` and `bottom` are its limits in pixels. */
  function slope(k, top, bottom) {
    const { context: c, width } = view;
    const a = (angle.value * Math.PI) / 180;
    const [sin, cos] = [Math.sin(a), Math.cos(a)];
    // As large as the turned slope with its walls allows.
    const scale = Math.min((width - 24) / (LONG * cos + 0.3 * sin), (bottom - top - 34) / (LONG * sin + 0.27 * cos));
    const wide = (LONG * cos + 0.3 * sin) * scale;
    const [x0, y0] = [(width - wide) / 2, bottom - 10 - LONG * sin * scale];
    const at = (x, y) => [x0 + (x * cos + y * sin) * scale, y0 + (x * sin - y * cos) * scale];

    c.fillStyle = mix(colors.stage, colors.shape, 0.8);
    c.beginPath();
    c.moveTo(...at(0, 0));
    c.lineTo(...at(LONG, 0));
    c.lineTo(at(LONG, 0)[0], bottom);
    c.lineTo(at(0, 0)[0], bottom);
    c.closePath();
    c.fill();

    const [places, rates] = [labs[k].places(), labs[k].rates()];
    const base = k ? "#6b4a30" : "#d9b77e";
    const size = 0.5 * CELL * scale * 1.32;
    // First everything that rests, then what flows, in four shades.
    const shades = [0, 1, 2, 3].map((s) => mix(base, colors.s2, s / 3));
    const groups = [[], [], [], []];
    for (let i = 0; i < rates.length; i++) groups[Math.min(3, Math.floor((1.5 * rates[i]) / FLOWS))].push(i);
    for (const [s, group] of groups.entries()) {
      c.beginPath();
      for (const i of group) {
        const [x, y] = at(places[2 * i], places[2 * i + 1]);
        c.moveTo(x + size, y);
        c.arc(x, y, size, 0, 7);
      }
      c.fillStyle = shades[s];
      c.fill();
    }
    if (k) profile(at, scale);
    c.font = "600 14px system-ui, sans-serif";
    c.textAlign = "left";
    c.fillStyle = colors.ink;
    c.fillText(k ? kindOf(water.value / 100).replace(/^./, (l) => l.toUpperCase()) : "Dry sand", 12, top + 20);
  }

  /** The speed at each height for a layer without ends, as the formula says. */
  function profile(at) {
    const [plug, ...speeds] = layer();
    const most = speeds.at(-1);
    const { context: c } = view;
    const high = thick.value / 100;
    const from = 0.5 * (FROM + TO);
    c.lineWidth = 2;
    c.strokeStyle = fade("#ffffff", 0.75);
    c.beginPath();
    c.moveTo(...at(from, 0));
    c.lineTo(...at(from, high));
    c.stroke();
    if (most <= 0) return;
    c.strokeStyle = colors.s1;
    c.lineWidth = 3;
    c.beginPath();
    speeds.forEach((v, i) => c.lineTo(...at(from + (0.3 * v) / most, (high * i) / (speeds.length - 1))));
    c.stroke();
    if (plug < high) {
      c.setLineDash([5, 5]);
      c.lineWidth = 1.5;
      c.strokeStyle = fade("#ffffff", 0.75);
      c.beginPath();
      c.moveTo(...at(from - 0.2, high - plug));
      c.lineTo(...at(from + 0.38, high - plug));
      c.stroke();
      c.setLineDash([]);
    }
  }

  function draw() {
    view.clear();
    const half = view.height / 2;
    slope(0, 0, half - 4);
    slope(1, half + 4, view.height);

    chart.clear();
    plot = new Plot(chart, { x: [2, 26], y: [0, 50], box: [40, 26, -14, -44] });
    const mudLine = heights.map((t, i) => [100 * t, Math.min(90, limits[i])]);
    plot.clip(() => {
      plot.band(mudLine.map(([x, y]) => [x, 0, y]), fade("#8a5f3c", 0.22));
      plot.line(mudLine, mix("#8a5f3c", colors.ink, 0.15), 3);
      plot.line([[2, sandLimit], [26, sandLimit]], mix("#d9a958", colors.ink, 0.1), 3);
    });
    plot.axes({ x: "thickness in cm", y: "steepest slope in degrees" });
    plot.label(plot.px(25.6), plot.py(sandLimit) - 8, "sand", { align: "right" });
    const mark = mudLine.findIndex(([, y]) => y < 45);
    plot.label(plot.px(Math.max(3.2, mudLine[Math.max(0, mark)][0])) + 8, plot.py(Math.min(44, mudLine[Math.max(0, mark)][1])) + 4, "mud");
    plot.dot([thick.value, angle.value], 8, colors.s1);
  }

  function report() {
    const [plug] = layer();
    const limit = steepest();
    const [sandStays, mudStays] = [angle.value <= sandLimit, angle.value <= limit];
    const speeds = labs[1].speeds();
    let fast = 0;
    for (let i = 0; i < speeds.length; i += 2) fast = Math.max(fast, speeds[i]);
    numbers.set({
      sand: `${digits(sandLimit, 2)}°, for any thickness`,
      mud: `${digits(limit, 2)}° if it is ${thick.value} cm thick`,
      plug: mudStays ? "all of it, at rest" : `the upper ${digits(100 * plug, 2)} cm`,
      speed: fast < 0.004 ? "0 cm/s" : `${digits(100 * fast, 2)} cm/s`,
    });
    say(
      sandStays && mudStays ? "Both layers stay. Make the slope steeper, or the layers thicker."
      : sandStays ? "The mud flows and the sand stays. At the bottom of the mud, its weight pulls harder than its cohesion can hold. A thinner layer would stay."
      : mudStays ? "The sand slides and the mud stays, because the thin layer is not heavy enough. Make the layer thicker, and the mud flows too."
      : "Both flow. Sand has no plug: it is sheared everywhere, while the top of the mud rides along as one piece.",
    );
  }

  soak();
  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      // After a while, everything has come to rest or run out.
      if (time < 14) {
        debt = Math.min(debt + dt, 2 * STEP);
        while (debt >= STEP) {
          for (const lab of labs) lab.advance(STEP);
          debt -= STEP;
          time += STEP;
          dirty = true;
        }
      }
      if (!dirty && !view.dirty && !chart.dirty) return;
      draw();
      report();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
