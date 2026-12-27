// A strip of cloth that is pulled at its ends, cut at any angle to the threads.

import { View, colors, mix } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const PARTICLES = 420;
/** Degrees between two points of the curve. */
const EVERY = 15;
const GRID = 0.01;
/** Stiffness of the two families of threads in newtons per meter, as in the code. */
const [WARP, WEFT] = [1000, 600];
const SHEARS = [5, 15, 40, 100, 200, 400];

export function mount(root, { GarmentStrip }) {
  const [WIDTH, LENGTH] = GarmentStrip.size();
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A strip of cloth between two clamps. Lines show the threads.", "tall");
  legend(left, [["s1", "Warp"], ["s3", "Weft"], ["muted", "Clamp"]]);
  const say = caption(left);
  const bar = controls(right);
  const grain = bar.slider("Angle of the threads", { min: 0, max: 90, step: 5, value: 45, format: (v) => `${v}°` }, () => cut());
  const pull = bar.slider("Stretch", { min: 0, max: 15, step: 1, value: 8, format: (v) => `${v} %` }, () => move());
  const shear = bar.slider("Shear stiffness", { min: 0, max: 5, value: 1, format: (v) => `${SHEARS[v]} N/m` }, () => curve());
  const numbers = readouts(right, { force: "Force at the clamps", weight: "As much as a mass of", narrow: "Narrowest place", turn: "Turn between the threads" });
  right.append(h("h3", {}, "Stiffness at each angle"));
  const chart = new View(stage(right, "Stiffness of the strip against the angle of the threads, measured and from the formula", "low"), { flat: true });
  legend(right, [["s1", "This strip"], ["muted", "Formula for a long strip"], ["s2", "Angle now"]]);
  const view = new View(canvas, { flat: true, target: [0, 0.137, 0], fit: [0.09, 0.158] });
  let strip = null;
  let points = [];
  let segments = [];

  const angle = (degrees) => (degrees * Math.PI) / 180;

  function cut() {
    strip?.free();
    strip = new GarmentStrip(angle(grain.value), SHEARS[shear.value], PARTICLES);
    segments = threads(strip.triangles(), strip.flat(), angle(grain.value));
    move();
  }

  function move() {
    strip.pull(pull.value / 100);
    view.dirty = chart.dirty = true;
  }

  /** Measures the stiffness at some angles, with a stretch of 1 %. */
  function curve() {
    points = [];
    for (let a = 0; a <= 90; a += EVERY) {
      const one = new GarmentStrip(angle(a), SHEARS[shear.value], 160);
      one.pull(0.01);
      points.push([a, one.force() / WIDTH / 0.01]);
      one.free();
    }
    cut();
  }

  function draw() {
    const positions = strip.positions();
    const triangles = strip.triangles();
    const at = (i) => [positions[3 * i], positions[3 * i + 1], 0];
    const force = strip.force();
    const turn = strip.strain()[2];
    view.clear();
    const { context: c } = view;
    const cloth = mix(colors.s1, colors.stage, 0.75);
    c.beginPath();
    for (let i = 0; i < triangles.length; i += 3) {
      const corners = [0, 1, 2].map((k) => view.project(at(triangles[i + k])));
      corners.forEach(([x, y], k) => (k ? c.lineTo(x, y) : c.moveTo(x, y)));
      c.closePath();
    }
    c.fillStyle = c.strokeStyle = cloth;
    c.lineWidth = 1;
    c.fill();
    c.stroke();
    for (const [family, color] of [[1, colors.s1], [0, colors.s3]]) {
      c.beginPath();
      for (const [which, a, b, s, d, e, t] of segments) {
        if (which !== family) continue;
        const mixAt = (p, q, w) => view.project([0, 1, 2].map((k) => at(p)[k] + w * (at(q)[k] - at(p)[k])));
        c.moveTo(...mixAt(a, b, s).slice(0, 2));
        c.lineTo(...mixAt(d, e, t).slice(0, 2));
      }
      c.strokeStyle = color;
      c.lineWidth = 1.4;
      c.stroke();
    }
    const top = LENGTH * (1 + pull.value / 100);
    const wide = 0.5 * WIDTH + 0.008;
    for (const [low, high] of [[-0.012, 0.002], [top - 0.002, top + 0.012]]) {
      view.polygon([[-wide, low, 0], [wide, low, 0], [wide, high, 0], [-wide, high, 0]], { fill: colors.muted });
    }
    view.flush();
    // The narrowest of the strips between two heights in the middle half.
    let narrow = Infinity;
    for (let k = 0; k < 8; k++) {
      const [low, high] = [0.3 + 0.05 * k, 0.35 + 0.05 * k].map((t) => t * top);
      let [min, max] = [0, 0];
      for (let i = 0; i < positions.length; i += 3) {
        if (positions[i + 1] < low || positions[i + 1] > high) continue;
        min = Math.min(min, positions[i]);
        max = Math.max(max, positions[i]);
      }
      narrow = Math.min(narrow, max - min);
    }
    const flatWidth = 100 * WIDTH;
    numbers.set({
      force: `${digits(force, 2)} N`,
      weight: `${digits((1000 * force) / 9.81, 2)} g`,
      narrow: `${digits(100 * narrow, 2)} of ${digits(flatWidth)} cm`,
      turn: `${digits((180 * turn) / Math.PI, 2)}°`,
    });
    say(grain.value % 90 === 0
      ? "The force pulls along one kind of threads. They hardly give way, so this takes a lot of force. Now turn the threads to 45°."
      : "The force pulls between the threads. They turn towards it, like the bars of a gate that sags, and the strip gets narrow in the middle.");
  }

  function drawChart() {
    chart.clear();
    const plot = new Plot(chart, { x: [0, 90], y: [0, 1100], box: [48, 24, -14, -38] });
    plot.axes({ x: "Angle between the pull and the warp (degrees)", y: "Stiffness (N/m)", xs: [0, 15, 30, 45, 60, 75, 90], ys: [0, 500, 1000] });
    const formula = [];
    for (let a = 0; a <= 90; a += 1.5) {
      const [s, k] = [Math.sin(angle(a)) ** 2, Math.cos(angle(a)) ** 2];
      formula.push([a, 1 / ((k * k) / WARP + (s * s) / WEFT + (s * k) / SHEARS[shear.value])]);
    }
    plot.line(formula, colors.muted, 1.5, [6, 4]);
    for (const p of points) plot.dot(p, 5, colors.s1);
    plot.stroke([[plot.px(grain.value), plot.top], [plot.px(grain.value), plot.bottom]], colors.s2, 1.5, [4, 4]);
  }

  curve();
  return {
    redraw: () => (view.dirty = chart.dirty = true),
    frame() {
      if (view.dirty) draw();
      if (chart.dirty) drawChart();
      view.dirty = chart.dirty = false;
    },
  };
}

/** Where lines along the warp and the weft cross the triangles: family, then twice two particles and a share. */
function threads(triangles, flat, grain) {
  const [sin, cos] = [Math.sin(grain), Math.cos(grain)];
  const out = [];
  [[-sin, cos], [cos, sin]].forEach(([x, y], family) => {
    const at = (i) => (x * flat[2 * i] + y * flat[2 * i + 1]) / GRID + 0.5;
    for (let i = 0; i < triangles.length; i += 3) {
      const corners = [triangles[i], triangles[i + 1], triangles[i + 2]];
      const values = corners.map(at);
      for (let line = Math.ceil(Math.min(...values)); line <= Math.max(...values); line++) {
        const found = [];
        for (let k = 0; k < 3; k++) {
          const [a, b] = [values[k], values[(k + 1) % 3]];
          if (a <= line !== b <= line) found.push(corners[k], corners[(k + 1) % 3], (line - a) / (b - a));
        }
        if (found.length === 6) out.push([family, ...found]);
      }
    }
  });
  return out;
}
