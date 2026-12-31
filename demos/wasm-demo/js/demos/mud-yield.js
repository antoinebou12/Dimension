// The yield surface of sand and mud: which stresses they bear, and how fast they flow beyond.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { box, stroke } from "../flat.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { clamp } from "../math.js";

const KINDS = { sand: ["Dry sand", 0], damp: ["Damp sand", 15], mud: ["Mud", 57], slurry: ["Slurry", 74] };
const NOTES = {
  sand: "Sand: a wedge with its tip at zero. Without pressure, it bears nothing, and twice the pressure bears twice the shear stress.",
  damp: "Damp sand: the same wedge, moved to the left. Water between the grains pulls them together, so it holds without any pressure.",
  mud: "Mud: a band. The water carries the pressure, so the grains do not press on each other, and pressure does not make it stronger.",
  slurry: "Slurry: the band is almost closed. Nearly any shear stress makes it flow, as in a liquid.",
};
/** Limits of the picture in kilopascals. */
const [LEFT, RIGHT, MOST] = [-2.4, 5, 3.2];

export function mount(root, { mudOfWater, mudStresses, mudRate }) {
  const kind = choice(root, "Material", Object.entries(KINDS).map(([id, [name]]) => [id, name]), "mud", (id) => {
    water.value = KINDS[id][1];
    change();
  });
  const split = h("div", { class: "main-side even" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  left.append(h("h3", {}, "What it bears"));
  const canvas = stage(left, "Pressure to the right and shear stress upward, with the area where the material stays solid. Drag the point");
  right.append(h("h3", {}, "How fast it flows"));
  const curveCanvas = stage(right, "The shear stress for each rate of shearing");
  const block = stage(root, "A block between two plates. The upper plate presses and pulls", "low");
  const bar = controls(root);
  const water = bar.slider("Water", { min: 0, max: 80, value: KINDS.mud[1], format: (v) => `${v} %` }, () => change());
  const index = bar.slider("Index n", { min: 0.3, max: 1, step: 0.05, value: 1, format: (v) => (v === 1 ? "1 (Bingham)" : `${v} (Herschel-Bulkley)`) }, () => change());
  const numbers = readouts(root, { pressure: "Pressure", stress: "Shear stress", limit: "Limit there", rate: "Rate of shearing" });
  const say = caption(root);

  const view = new View(canvas, { flat: true });
  const curve = new View(curveCanvas, { flat: true });
  const picture = new View(block, { flat: true });
  let mud, plot, rate, slope, dirty = true, way = 0;
  const point = [2, 1.1];

  function change() {
    mud = mudOfWater(water.value / 100);
    mud[4] = index.value;
    slope = Math.tan((mud[1] * Math.PI) / 180);
    const id = Object.keys(KINDS).findLast((k) => water.value >= [0, 4, 45, 68][Object.keys(KINDS).indexOf(k)]);
    kind.value = id;
    solve();
  }

  /** In kilopascals. Less than its cohesion below zero, it tears. */
  const limit = (p) => (p < -mud[2] / 1000 ? 0 : mud[2] / 1000 + Math.max(0, p) * slope);
  function solve() {
    const [p, s] = point;
    rate = torn() ? Infinity : mud[3] < 1e-3 && Math.abs(s) > limit(p) ? Infinity : mudRate(mud, 1000 * p, 1000 * Math.abs(s));
    dirty = true;
  }
  const torn = () => point[0] < -mud[2] / 1000 - 1e-6;

  draggable(view, () =>
    plot ? [plot.handle(point, (p, s) => {
      point[0] = clamp(p, LEFT + 0.1, RIGHT - 0.1);
      point[1] = clamp(s, -MOST + 0.1, MOST - 0.1);
      solve();
    }, 500)] : [],
  );

  function drawPlane() {
    view.clear();
    plot = new Plot(view, { x: [LEFT, RIGHT], y: [-MOST, MOST], box: [40, 26, -12, -44] });
    const tip = -mud[2] / 1000;
    const edge = [[tip, 0], [tip, limit(tip)], [0, limit(0)], [RIGHT, limit(RIGHT)]];
    plot.clip(() => {
      plot.band(edge.map(([p, s]) => [p, -s, s]), fade(colors.s3, 0.2));
      plot.axes({ x: "", ys: [], xs: [] });
      plot.line([[0, -MOST], [0, MOST]], colors.line, 1.5);
      plot.line([[LEFT, 0], [RIGHT, 0]], colors.line, 1.5);
      for (const sign of [1, -1]) plot.line(edge.map(([p, s]) => [p, sign * s]), colors.s3, 3);
    });
    plot.axes({ x: "pressure in kPa", y: "shear stress in kPa", grid: false });
    const [p, s] = point;
    const bears = limit(p);
    if (Math.abs(s) > bears && !torn()) {
      plot.stroke([[plot.px(p), plot.py(s)], [plot.px(p), plot.py(Math.sign(s) * bears)]], colors.s2, 2.5, [5, 5]);
      plot.dot([p, Math.sign(s) * bears], 5, colors.s3);
    }
    plot.label(plot.px(RIGHT) - 8, plot.py(0) - 6, "solid", { align: "right", color: colors.s3 });
    plot.label(plot.px(RIGHT) - 8, plot.py(MOST) + 20, "flows", { align: "right", color: colors.s2 });
    plot.label(plot.px(LEFT) + 8, plot.py(0) - 6, "tears");
    plot.dot(point, 9, Number.isFinite(rate) && rate === 0 ? colors.s3 : colors.s2);
  }

  function drawCurve() {
    curve.clear();
    const [p, s] = [point[0], Math.abs(point[1])];
    const most = Number.isFinite(rate) ? Math.max(10, 1.3 * rate) : 10;
    const rates = Array.from({ length: 80 }, (_, i) => (most * i) / 79);
    const stresses = Array.from(mudStresses(mud, 1000 * Math.max(0, p), new Float64Array(rates)), (v) => v / 1000);
    const peak = Math.max(stresses.at(-1), s, 0.02) * 1.15;
    const chart = new Plot(curve, { x: [0, most], y: [0, peak], box: [50, 26, -14, -44] });
    chart.axes({ x: "rate of shearing per second", y: "shear stress in kPa" });
    const bears = torn() ? 0 : limit(p);
    chart.clip(() => {
      chart.line([[0, (mud[3] * 0) / 1000], [most, (mud[3] * most) / 1000]], fade(colors.muted, 0.8), 1.5, [5, 5]);
      chart.line([[0, 0], [0, bears]], colors.s3, 6);
      chart.line(rates.map((r, i) => [r, stresses[i]]), colors.s1, 3);
    });
    if (mud[3] * most > 200 * peak) chart.label(chart.px(0.62 * most), chart.py((mud[3] * 0.62 * most) / 1000) + 20, "a liquid", { color: colors.muted, light: true });
    chart.label(chart.px(0) + 10, chart.py(bears) - 10, "limit", { color: colors.s3 });
    if (Number.isFinite(rate)) chart.dot([rate, s], 7, rate ? colors.s2 : colors.s3);
    else {
      const y = clamp(chart.py(s), chart.top + 8, chart.bottom);
      chart.stroke([[chart.right - 60, y], [chart.right - 6, y]], colors.s2, 3);
      chart.stroke([[chart.right - 14, y - 6], [chart.right - 6, y], [chart.right - 14, y + 6]], colors.s2, 3);
    }
  }

  /** A block that is pressed and sheared, with a line that was straight at the start. */
  function drawBlock() {
    picture.clear();
    const { context: c, width, height } = picture;
    const [p, s] = point;
    const long = Math.min(300, 0.5 * width);
    const [x0, x1, y0, y1] = [(width - long) / 2, (width + long) / 2, height - 26, 48 + (torn() ? -14 : 0)];
    const color = mix("#d9b77e", "#6b4a30", Math.min(1, water.value / 45));
    box(c, x0, 48, long, y0 - 48, { fill: color, radius: 0 });
    if (torn()) {
      c.fillStyle = colors.stage;
      c.beginPath();
      const middle = (48 + y0) / 2;
      for (let i = 0; i <= 12; i++) c.lineTo(x0 + (long * i) / 12, middle + (i % 2 ? 5 : -2));
      for (let i = 12; i >= 0; i--) c.lineTo(x0 + (long * i) / 12, middle + (i % 2 ? 16 : 9));
      c.fill();
    }
    c.save();
    c.beginPath();
    c.rect(x0, 48, long, y0 - 48);
    c.clip();
    const gap = 44;
    const bend = Math.sign(s) * Math.min(6, 4 * Math.abs(s)) + way;
    c.strokeStyle = fade("#ffffff", 0.6);
    c.lineWidth = 2;
    for (let k = -Math.ceil(long / gap) - 12; k < long / gap + 12; k++) {
      c.beginPath();
      c.moveTo(x0 + (k + 0.5) * gap, y0);
      c.lineTo(x0 + (k + 0.5) * gap + bend, 48);
      c.stroke();
    }
    c.restore();
    box(c, x0 - 10, y0, long + 20, 10, { fill: colors.shape, radius: 2 });
    box(c, x0 - 10, y1 - 10, long + 20, 10, { fill: colors.shape, radius: 2 });
    const size = clamp(Math.abs(p) * 9, 0, 32);
    if (size > 3) for (const part of [0.2, 0.5, 0.8]) stroke(c, p > 0 ? [[x0 + part * long, y1 - 13 - size], [x0 + part * long, y1 - 13]] : [[x0 + part * long, y1 - 13], [x0 + part * long, y1 - 13 - size]], colors.muted, 2.5, { arrow: true });
    const pull = 40 * s;
    if (Math.abs(pull) > 5) stroke(c, [[pull > 0 ? x1 + 14 : x0 - 14, y1 - 5], [(pull > 0 ? x1 + 14 : x0 - 14) + pull, y1 - 5]], colors.s2, 4, { arrow: true });
  }

  function report() {
    const [p, s] = point;
    numbers.set({
      pressure: `${digits(p, 2)} kPa`,
      stress: `${digits(Math.abs(s), 2)} kPa`,
      limit: torn() ? "none, it tears" : `${digits(limit(p), 2)} kPa`,
      rate: rate === 0 ? "0, it is solid" : Number.isFinite(rate) ? `${digits(rate, 2)} per second` : "as fast as it is pushed",
    });
    say(torn() ? "Pulled apart harder than it holds together, it tears." : NOTES[kind.value]);
  }

  change();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      const moves = rate > 0 && !torn();
      if (moves) {
        // Fast rates would only flicker, so the picture has a highest speed.
        way += Math.sign(point[1]) * dt * Math.min(90, 14 * rate);
        if (Math.abs(way) > 4 * 44) way -= Math.sign(way) * 4 * 44;
      }
      if (dirty || view.dirty || curve.dirty) {
        drawPlane();
        drawCurve();
        report();
      }
      if (dirty || moves || picture.dirty) drawBlock();
      dirty = view.dirty = curve.dirty = picture.dirty = false;
    },
  };
}
