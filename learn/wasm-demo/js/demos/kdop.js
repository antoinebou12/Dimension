// Bounding volumes of a turning airplane: how much empty space does each one wrap?

import { View, colors, fade } from "../view.js";
import { barChart } from "../chart.js";
import { controls, digits, legend, readouts, stage } from "../ui.js";
import { add, axisAngle, length, multiply, rotate, sub } from "../math.js";

// Center and half size of each part, in the frame of the airplane.
const PARTS = [
  [[0, 0, 0], [1.3, 0.17, 0.17]],
  [[0.1, 0.02, 0], [0.27, 0.035, 1.25]],
  [[-1.12, 0.05, 0], [0.16, 0.03, 0.45]],
  [[-1.14, 0.32, 0], [0.16, 0.25, 0.03]],
];
const KINDS = [
  ["sphere", "Ball"], ["6", "Box (6-DOP)"], ["14", "14-DOP"], ["18", "18-DOP"], ["26", "26-DOP"], ["oriented", "Box that turns along"],
];

const corners = ([c, h]) => Array.from({ length: 8 }, (_, i) => [0, 1, 2].map((k) => c[k] + (i & (1 << k) ? h[k] : -h[k])));
const LOCAL = PARTS.flatMap(corners);
const LOW = [0, 1, 2].map((k) => Math.min(...LOCAL.map((p) => p[k])));
const HIGH = [0, 1, 2].map((k) => Math.max(...LOCAL.map((p) => p[k])));
const MIDDLE = LOW.map((c, k) => (c + HIGH[k]) / 2);
const HALF = LOW.map((c, k) => (HIGH[k] - c) / 2);
const RADIUS = Math.max(...LOCAL.map((p) => length(sub(p, MIDDLE))));

export function mount(root, { Dop, Shape }) {
  const layout = document.createElement("div");
  layout.className = "main-side";
  root.append(layout);
  const left = document.createElement("div");
  const right = document.createElement("div");
  right.className = "panel";
  layout.append(left, right);
  const view = new View(stage(left, "Two airplanes and the bounding volumes around them"), { fit: [3.3, 2], yaw: 0.35, pitch: 0.4 });
  legend(left, [["s1", "First airplane"], ["s2", "Second airplane"]]);
  let kind = "14";
  const bars = barChart(right, {
    title: "Volume around one airplane",
    format: (v) => `${digits(v)} m³`,
    onSelect: (i) => ((kind = KINDS[i][0]), (dirty = true)),
  });
  const bar = controls(right);
  const angle = bar.slider("Turn", { min: 0, max: 360, value: 40, format: (v) => `${v}°` }, (v) => ((exact = v), (dirty = true)));
  const gap = bar.slider("Distance", { min: 0, max: 3, step: 0.05, value: 1.1, format: (v) => `${v.toFixed(2)} m` }, () => (dirty = true));
  const spin = bar.toggle("Keep turning", true);
  const numbers = readouts(right, { bounds: "Bounds overlap", shapes: "Airplanes touch", verdict: "Result" });
  let dirty = true;
  let exact = 40; // the slider only holds whole degrees

  const placed = (center, q) => LOCAL.map((p) => add(center, rotate(q, p)));

  function parts(center, q) {
    return PARTS.map(([c, h]) => Shape.box(add(center, rotate(q, c)), h, q));
  }

  function drawPlane(center, q, color) {
    for (const [c, h] of PARTS) view.box(add(center, rotate(q, c)), h, q, color);
  }

  function outline(center, q, points, color) {
    if (kind === "sphere") {
      view.ball(add(center, rotate(q, MIDDLE)), RADIUS, color, { alpha: 0.16 });
      return;
    }
    if (kind === "oriented") {
      view.box(add(center, rotate(q, MIDDLE)), HALF, q, color, { alpha: 0.1, outline: color });
      return;
    }
    const dop = new Dop(points.flat(), Number(kind));
    const flat = dop.faces();
    dop.free();
    for (let i = 0; i < flat.length; ) {
      const n = flat[i];
      const face = Array.from({ length: n }, (_, j) => [...flat.subarray(i + 1 + 3 * j, i + 4 + 3 * j)]);
      view.polygon(face, { fill: fade(color, 0.08), stroke: fade(color, 0.85), width: 1.5 });
      i += 1 + 3 * n;
    }
  }

  function boundsOverlap(a, b) {
    if (kind === "sphere") return length(sub(add(a.at, rotate(a.q, MIDDLE)), add(b.at, rotate(b.q, MIDDLE)))) < 2 * RADIUS;
    if (kind === "oriented") {
      const [x, y] = [a, b].map((o) => Shape.box(add(o.at, rotate(o.q, MIDDLE)), HALF, o.q));
      const axes = x.satAxes(y);
      x.free();
      y.free();
      return !axes.some((v, i) => i % 4 === 3 && v > 0);
    }
    const [x, y] = [a, b].map((o) => new Dop(o.points.flat(), Number(kind)));
    const hit = x.intersects(y);
    x.free();
    y.free();
    return hit;
  }

  function draw() {
    const t = (exact * Math.PI) / 180;
    const planes = [
      { at: [0, 0, -gap.value / 2], q: multiply(axisAngle([0, 1, 0], t), axisAngle([1, 0, 0.4], 0.5)) },
      { at: [0, 0, gap.value / 2], q: multiply(axisAngle([0, 1, 0], t + 0.5), axisAngle([1, 0, -0.3], -0.35)) },
    ];
    for (const plane of planes) plane.points = placed(plane.at, plane.q);
    view.clear();
    planes.forEach((plane, i) => {
      const color = i ? colors.s2 : colors.s1;
      drawPlane(plane.at, plane.q, color);
      outline(plane.at, plane.q, plane.points, color);
    });
    view.flush();

    const volume = (k) => {
      if (k === "sphere") return (4 / 3) * Math.PI * RADIUS ** 3;
      if (k === "oriented") return 8 * HALF[0] * HALF[1] * HALF[2];
      const dop = new Dop(planes[0].points.flat(), Number(k));
      const v = dop.volume;
      dop.free();
      return v;
    };
    bars.update(KINDS.map(([k, name]) => ({ name, value: volume(k), active: k === kind })));

    const bounds = boundsOverlap(...planes);
    const [a, b] = planes.map((p) => parts(p.at, p.q));
    const touch = a.some((x) => b.some((y) => x.contact(y, 0).length > 0));
    [...a, ...b].forEach((s) => s.free());
    numbers.set({
      bounds: bounds ? "yes" : "no",
      shapes: touch ? "yes" : "no",
      verdict: bounds ? (touch ? "real contact" : "false alarm") : "ruled out",
    });
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (spin.checked) {
        exact = (exact + 14 * dt) % 360;
        angle.value = Math.round(exact);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
