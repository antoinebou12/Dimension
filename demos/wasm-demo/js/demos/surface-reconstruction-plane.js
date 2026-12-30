// One point of a scan under the microscope: its neighbors, and the plane that fits them best.

import { View, colors, fade } from "../view.js";
import { barChart } from "../chart.js";
import { SHAPES, clickable, picker, shapeOptions } from "../surface.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { split } from "../mesh.js";
import { dot, mulAdd, sub, vectors } from "../math.js";
import { MOST_PLACES, drawDots, scanFrom } from "../scan.js";

const POINTS = 3000;
/** Half of the width and height that the picture shows around the point. */
const CLOSE = [0.45, 0.32];
/** Where the first point is, on the screen from -1 to 1. */
const FIRST = { duck: [0.52, 0.55], knot: [0.2, -0.4], ring: [0.2, -0.5], ball: [0, 0.1] };

export function mount(root, wasm) {
  const { SurfaceCloud, pickSurface, surfaceShape } = wasm;
  const { left, right } = split(root);
  const view = new View(stage(left, "A point of a scan, its neighbors and the plane that fits them best"), { fit: CLOSE, yaw: 0.45, pitch: 0.3 });
  const pick = picker(view, pickSurface);
  legend(left, [["s2", "The point and its neighbors"], ["s1", "Best plane"], ["s3", "Normal"]]);
  const say = caption(left);
  const spreads = barChart(right, { title: "Spread of the neighbors along each axis, in % of the length", format: (v) => v.toFixed(2) });
  const bar = controls(right);
  const shape = bar.select("Shape", shapeOptions, "duck", () => load());
  const near = bar.slider("Neighbors", { min: 4, max: 80, value: 12 }, () => fit());
  const noise = bar.slider("Noise", { min: 0, max: 2, step: 0.1, value: 0.3, format: (v) => `${v.toFixed(1)} % of the length` }, () => measure());
  bar.button("Another point", () => choose(fromAfar(() => pick.anywhere(mesh))));
  const numbers = readouts(right, { angle: "Angle to the true normal" });

  let mesh = null;
  let points = null;
  let cloud = null;
  let chosen = 0;
  let plane = null;
  let normals = [];
  let group = new Set();

  /** Runs `find` with a view of the whole shape, so that it can use any place that faces the reader. */
  function fromAfar(find) {
    [view.target, view.fit] = [SHAPES[shape.value].target, [1.8, 1.3]];
    view.resize();
    const { place } = find();
    [view.target, view.fit] = [place, CLOSE];
    view.resize();
    return place;
  }

  function load() {
    mesh?.free();
    mesh = surfaceShape(shape.value, 0.05);
    fromAfar(() => pick.onScreen(mesh, ...FIRST[shape.value]) ?? pick.anywhere(mesh));
    measure();
  }

  /** Scans again, and stays at the same place. */
  function measure() {
    points = scanFrom(wasm, mesh, MOST_PLACES, POINTS, noise.value / 100);
    fit(view.target);
  }

  function choose(place) {
    chosen = cloud.closest(...place);
    view.target = at(chosen);
    fit();
  }

  const at = (i) => [points[3 * i], points[3 * i + 1], points[3 * i + 2]];

  function fit(place) {
    cloud?.free();
    cloud = new SurfaceCloud(points, near.value);
    if (place) {
      chosen = cloud.closest(...place);
      view.target = at(chosen);
    }
    normals = vectors(cloud.normals());
    const flat = cloud.plane(chosen);
    const triple = (i) => [...flat.subarray(3 * i, 3 * i + 3)];
    plane = { center: triple(0), axes: [triple(1), triple(2), triple(3)], spread: triple(4).map(Math.sqrt) };
    group = new Set(cloud.neighbors(chosen));
    const true_ = pick.beside(mesh, { place: at(chosen), normal: plane.axes[0] });
    const angle = true_ ? (180 / Math.PI) * Math.acos(Math.min(1, Math.abs(dot(true_.normal, plane.axes[0])))) : NaN;
    numbers.set({ angle: Number.isFinite(angle) ? `${angle.toFixed(1)}°` : "–" });
    const names = ["Normal", "In the plane", "In the plane"];
    spreads.update(plane.spread.map((v, k) => ({ name: names[k], value: (100 * v) / 2.4, active: k === 0 })));
    const ratio = plane.spread[0] / plane.spread[1];
    say(near.value < 7
      ? "With so few neighbors, a little noise already tilts the plane."
      : ratio > 0.45
        ? "These neighbors are almost as thick as they are wide, so the plane says little. Take more neighbors, or less noise."
        : near.value > 40 && angle > 12
          ? "So many neighbors reach around a bend, and the plane takes the mean of both sides."
          : "The neighbors form a thin disk. The direction in which they are spread the least is the normal. It has two ends, and nothing here says which one is outside.");
    view.dirty = true;
  }

  clickable(view, (event) => {
    const found = pick.under(mesh, event);
    if (found) choose(found.place);
  });

  function draw() {
    view.clear();
    const { center, axes, spread } = plane;
    const reach = Math.max(...[...group].map((i) => Math.hypot(...sub(at(i), center))));
    const ring = Array.from({ length: 48 }, (_, i) => {
      const a = (2 * Math.PI * i) / 48;
      return mulAdd(mulAdd(center, axes[1], reach * Math.cos(a)), axes[2], reach * Math.sin(a));
    });
    // Points on the other side of the shape would only confuse.
    const middle = view.toView(view.target);
    const faces = (i) => view.toView(mulAdd(view.target, normals[i], 1))[2] > middle[2];
    drawDots(view, points, colors["ink-2"], { radius: 3, wanted: (i) => !group.has(i) && faces(i), lift: -10 });
    view.polygon(ring, { fill: fade(colors.s1, 0.24), stroke: colors.s1, width: 2 });
    for (const [k, color] of [[1, colors.s1], [2, colors.s1]]) {
      const half = 1.6 * spread[k];
      view.line(mulAdd(center, axes[k], -half), mulAdd(center, axes[k], half), fade(color, 0.8), 1.6, { dash: [5, 5] });
    }
    for (const side of [1, -1]) view.arrow(center, axes[0].map((v) => side * 0.17 * v), colors.s3, 3, side * 0.05);
    for (const i of group) {
      const p = at(i);
      const foot = mulAdd(p, axes[0], -dot(sub(p, center), axes[0]));
      view.line(p, foot, colors.s2, 1.4);
      view.dot(p, i === chosen ? 7 : 4.5, colors.s2);
    }
    view.flush();
  }

  load();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
