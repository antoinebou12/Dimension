// The ground under a wheel: its springs push back less on the way up, so the push of the ground is in
// front of the middle.

import { head, sheet, stroke } from "../flat.js";
import { Plot, label } from "../plot.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

/** Half of the width of the picture in meters, and its lower and upper end. */
const WIDE = 0.15;
const [LOW, HIGH] = [-0.125, 0.125];
/** Meters on the picture for a pressure of 1 N/m². */
const PUSH = 2e-7;
/** Distance between two springs, and the speed of the wheel in the picture. */
const APART = 0.0125;
const SPEED = 0.05;
const POINTS = 120;

export function mount(root, { RollingMat }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const view = new View(stage(left, "A wheel on a soft mat, cut open, with the pressure on each spring"), { target: [0, (LOW + HIGH) / 2, 0], fit: [WIDE, (HIGH - LOW) / 2], flat: true });
  const chart = sheet(right, "Pressure of one spring over its depth, on the way down and on the way up");
  legend(root, [["s3", "Pressure of the mat, and its sum"], ["s1", "Weight on the wheel"], ["s2", "One spring of the mat"]]);
  const say = caption(root);

  const row = controls(root);
  const load = row.slider("Load", { min: 100, max: 1000, step: 50, value: 500, format: (v) => `${v} N` }, () => change());
  const radius = row.slider("Radius of the wheel", { min: 0.1, max: 0.4, step: 0.05, value: 0.2, format: (v) => `${v.toFixed(2)} m` }, () => change());
  const loss = row.slider("Work that the mat keeps", { min: 0, max: 90, step: 5, value: 60, format: (v) => `${v} %` }, () => change());
  let running = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  const pause = row.button(running ? "Pause" : "Resume", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Resume";
  });

  const out = readouts(root, {
    shift: "Shift b",
    coefficient: "Rolling coefficient b/R",
    moment: "Moment b · N",
    force: "Force that holds it back",
  });

  let place = 0.31;
  let print = {};
  let pressure = [];
  let dirty = true;

  function change() {
    const mat = new RollingMat(load.value, radius.value, loss.value / 100);
    const [half, depth, shift, highest] = mat.footprint();
    print = { half, depth, shift, highest, lost: mat.lostPerMeter() };
    pressure = Array.from(mat.pressure(POINTS));
    mat.free();
    dirty = true;
  }

  /** Pressure at a place, and how deep the mat is there. */
  const at = (x) => {
    const t = x / print.half;
    if (Math.abs(t) >= 1) return [0, 0];
    const i = ((t + 1) / 2) * POINTS;
    const k = Math.min(POINTS - 1, Math.floor(i));
    return [pressure[k] + (pressure[k + 1] - pressure[k]) * (i - k), print.depth * (1 - t * t)];
  };

  /** Where the marked spring is. It comes back in front of the wheel. */
  const marked = () => {
    const long = 2.6 * print.half;
    return print.half * 1.3 - (((place % long) + long) % long);
  };

  function drawWheel(c) {
    const [x, y, , k] = view.project([0, radius.value - print.depth, 0]);
    const r = radius.value * k;
    c.beginPath();
    c.arc(x, y, r, 0, 7);
    c.fillStyle = mix(colors.shape, colors.stage, 0.55);
    c.fill();
    c.strokeStyle = colors.muted;
    c.lineWidth = 2;
    c.stroke();
    // Marks on the rim show how it turns. The wheel turns as far as the mat moves.
    const turned = place / radius.value;
    const apart = APART / radius.value;
    const count = Math.round((2 * Math.PI) / apart);
    for (let i = 0; i < count; i++) {
      const a = Math.PI / 2 + turned + (2 * Math.PI * i) / count;
      const long = (i % 4 ? 0.006 : 0.013) * k;
      stroke(c, [r, r - long].map((s) => [x + s * Math.cos(a), y + s * Math.sin(a)]), colors.muted, 1.5);
    }
  }

  function drawScene() {
    view.clear();
    const c = view.context;
    const px = (x, y) => view.project([x, y, 0]).slice(0, 2);
    c.save();
    c.beginPath();
    c.rect(0, 0, view.width, view.height);
    c.clip();
    drawWheel(c);
    // The mat, and its springs as thin lines that get shorter.
    const ends = view.width / 2 / view.scale;
    const top = Array.from({ length: 121 }, (_, i) => -ends + (i * ends) / 60).map((x) => [x, -at(x)[1]]);
    c.beginPath();
    c.moveTo(...px(-ends, LOW - 1));
    for (const p of top) c.lineTo(...px(...p));
    c.lineTo(...px(ends, LOW - 1));
    c.closePath();
    c.fillStyle = mix(colors.s1, colors.stage, 0.86);
    c.fill();
    stroke(c, top.map((p) => px(...p)), mix(colors.s1, colors.stage, 0.4), 2);
    const phase = ((place % APART) + APART) % APART;
    const most = print.highest * PUSH;
    for (let x = Math.ceil(ends / APART) * APART - phase; x > -ends; x -= APART) {
      stroke(c, [px(x, LOW - 1), px(x, -at(x)[1])], mix(colors.s1, colors.stage, 0.72), 1);
    }
    // The pressure as an area below the mat, with arrows in it.
    const shape = pressure.map((p, i) => {
      const x = print.half * ((2 * i) / POINTS - 1);
      return [x, -at(x)[1], p * PUSH];
    });
    c.beginPath();
    shape.forEach(([x, y], i) => c[i ? "lineTo" : "moveTo"](...px(x, y)));
    for (const [x, y, p] of [...shape].reverse()) c.lineTo(...px(x, y - p));
    c.closePath();
    c.fillStyle = fade(colors.s3, 0.22);
    c.fill();
    for (let i = 6; i < POINTS; i += 6) {
      const [x, y, p] = shape[i];
      if (p * view.scale > 7) stroke(c, [px(x, y - p), px(x, y)], colors.s3, 1.5, { arrow: true });
    }
    // One spring in another color, which the chart follows.
    const spot = marked();
    const [pushes, deep] = at(spot);
    stroke(c, [px(spot, LOW - 1), px(spot, -deep)], colors.s2, 3);
    c.beginPath();
    c.arc(...px(spot, -deep), 5, 0, 7);
    c.fillStyle = colors.s2;
    c.fill();

    // Weight and push are equal, but not on the same line. That is the moment.
    const { shift } = print;
    const [bottom, high] = [-print.depth, 0.075];
    const force = (from, to, color, width) => {
      const back = to[1] > from[1] ? -10 : 10;
      stroke(c, [from, [to[0], to[1] + back]], color, width);
      head(c, from, to, color, 14);
    };
    force(px(0, high), px(0, bottom + 0.002), colors.s1, 5);
    force(px(shift, bottom + 0.002), px(shift, high), colors.s3, 3);
    label(c, px(0, 0)[0] - 10, px(0, high)[1] + 14, "weight", { align: "right", color: colors.s1 });
    label(c, px(shift, 0)[0] + 10, px(0, high)[1] + 14, "push of the mat", { color: colors.s3 });
    const above = high + 0.012;
    for (const x of [0, shift]) stroke(c, [px(x, above - 0.005), px(x, above + 0.005)], colors.ink, 1.5);
    stroke(c, [px(0, above), px(shift, above)], colors.ink, 1.5);
    label(c, px(shift / 2, 0)[0], px(0, above)[1] - 10, `b = ${digits(1000 * shift, 2)} mm`, { align: "center" });
    const [hx, hy] = px(-ends, HIGH);
    stroke(c, [[hx + 16, hy + 20], [hx + 62, hy + 20]], colors.muted, 2, { arrow: true });
    label(c, hx + 16, hy + 40, "rolls", { light: true, color: colors.muted });
    label(c, px(0, 0)[0], px(0, bottom - most)[1] + 20, `up to ${digits(print.highest / 1000, 2)} kPa`, { align: "center", light: true });
    c.restore();
    return [pushes, deep, spot];
  }

  function drawChart([force, deep, spot]) {
    chart.clear();
    const plot = new Plot(chart, { x: [0, 1100 * print.depth], y: [0, (1.15 * print.highest) / 1000], box: [48, 26, -14, -38] });
    plot.axes({ x: "Depth in mm", y: "Pressure in kPa" });
    const point = (p, i) => [1000 * print.depth * (1 - ((2 * i) / POINTS - 1) ** 2), p / 1000];
    const [up, down] = [pressure.slice(0, POINTS / 2 + 1).map(point), pressure.slice(POINTS / 2).map((p, i) => point(p, i + POINTS / 2)).reverse()];
    plot.band(up.map(([x, low]) => [x, low, (x / (1000 * print.depth)) * (print.highest / 1000)]), fade(colors.s2, 0.25));
    plot.line(down, colors.ink, 2);
    plot.line(up, colors.ink, 2);
    if (Math.abs(spot) < print.half) plot.dot([1000 * deep, force / 1000], 6, colors.s2);
    const middle = (k, list) => list[Math.floor(k * list.length)];
    const [a, b] = [middle(0.45, down), middle(0.75, up)];
    plot.label(plot.px(a[0]) - 8, plot.py(a[1]) - 8, "down", { align: "right", light: true });
    if (loss.value >= 10) {
      plot.label(plot.px(b[0]) + 10, plot.py(b[1]) + 14, "up", { light: true });
      const x = 0.62 * print.depth;
      if (loss.value >= 40) plot.label(plot.px(1000 * x), plot.py((0.46 * print.highest) / 1000), "heat", { align: "center", color: colors.s2 });
    }
  }

  function draw() {
    drawChart(drawScene());
    const { shift, lost } = print;
    const moment = shift * load.value;
    out.set({
      shift: `${digits(1000 * shift, 3)} mm`,
      coefficient: digits(shift / radius.value, 2),
      moment: `${digits(moment, 3)} N·m`,
      force: `${digits(moment / radius.value, 3)} N`,
    });
    say(loss.value === 0
      ? "The mat gives back all of the work. The pressure is the same in front and behind, so nothing holds the wheel back."
      : `On each meter, the springs turn ${digits(lost, 3)} J into heat. The force that holds the wheel back does the same work on this meter.`);
    dirty = false;
  }

  change();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) place += SPEED * dt;
      if (running || dirty || view.dirty || chart.dirty) {
        view.dirty = chart.dirty = false;
        draw();
      }
    },
  };
}
