// The points lie on a bowl, and the triangles are a folded sheet above it. Each flip pushes the sheet down.

import { Ground, bowlShape } from "../ground.js";
import { table } from "../fields.js";
import { draggableByTouch } from "../mover.js";
import { plural, threes } from "../points.js";
import { clickable } from "../surface.js";
import { lineChart } from "../chart.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { colors, fade, mix } from "../view.js";

/** The bowl ends at this distance from the middle, and the points stay a bit away from its rim. */
const [RIM, REACH] = [1, 0.93];

export function mount(root, { DelaunayFlips, delaunayCircles, delaunayPoints }) {
  const view = new Ground(root, "Points on a bowl, with a sheet of triangles between them", { className: "tall", fit: [1.08, 1.08], tall: 0.8, yaw: 0.45, pitch: 0.95 });
  view.setShape("bowl", () => bowlShape([-RIM, -RIM, RIM, RIM], [0, 0], (x, y) => x * x + y * y));
  legend(root, [["s2", "Folds the wrong way"], ["s3", "The plane through one triangle, and where it cuts the bowl"]]);
  const say = caption(root);
  const steps = player(root, { label: "Flip", interval: 0.9, onChange: () => mark() });
  const row = controls(root);
  const count = row.slider("Number of points", { min: 4, max: 30, value: 12 }, () => load());
  row.button("Next triangle", () => {
    picked++;
    steps.go(flips.count);
    view.dirty = true;
  });
  const out = readouts(root, { wrong: "Sides that fold the wrong way", below: "Points below the plane", gap: "Volume between sheet and bowl" });
  const chart = lineChart(root, { title: "Volume between the sheet and the bowl", x: "Flips", y: "Volume", height: 180, format: (v) => String(Number(v.toFixed(3))) });

  let places = [];
  let picked = 0;
  let flips = null;
  let flat = null;
  let gaps = [];

  const inside = ([x, y]) => {
    const far = Math.max(1, Math.hypot(x, y) / REACH);
    return [x / far, y / far];
  };

  function load() {
    const all = delaunayPoints("spread", 60, 31);
    places = Array.from({ length: 60 }, (_, i) => [all[2 * i], all[2 * i + 1]]).filter((p) => Math.hypot(...p) < REACH).slice(0, count.value);
    change();
    steps.go(0);
  }

  function change() {
    flips?.free();
    flat = new Float64Array(places.flat());
    flips = new DelaunayFlips(flat);
    gaps = [...flips.gaps()];
    chart.update({ series: [{ name: "Volume", color: "s1", points: gaps.map((gap, i) => [i, gap]) }] });
    steps.setMax(flips.count);
    view.dirty = true;
  }

  function mark() {
    chart.update({ marker: steps.step });
    view.dirty = true;
  }

  const spot = (i) => [...places[i], 0];

  /** A flat triangle or a straight side between points on the bowl. */
  function piece(corners, { fill, stroke, width = 1.2, lift }) {
    const seen = corners.map((i) => view.project(spot(i)));
    view.push(lift, (c) => {
      c.beginPath();
      seen.forEach(([x, y]) => c.lineTo(x, y));
      if (corners.length > 2) c.closePath();
      if (fill) {
        c.fillStyle = fill;
        c.fill();
      }
      c.strokeStyle = stroke;
      c.lineWidth = width;
      c.lineJoin = c.lineCap = "round";
      c.stroke();
    });
  }

  /** The more a triangle faces the light, the lighter it is. */
  function shade(corners) {
    const [a, b, c] = corners.map((i) => [...places[i], view.tall * (places[i][0] ** 2 + places[i][1] ** 2)]);
    const [u, v] = [b, c].map((p) => p.map((x, k) => x - a[k]));
    const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    const light = (0.45 * n[0] + 0.25 * n[1] + 0.86 * n[2]) / Math.max(1e-12, Math.hypot(...n));
    return fade(mix(colors.s1, colors.stage, 0.25 + 0.6 * Math.max(0, light)), 0.82);
  }

  /** The circle of a triangle. On the bowl, all of its points are in one plane. */
  function plane(corners) {
    const [x, y, r] = delaunayCircles(flat, new Uint32Array(corners));
    if (!Number.isFinite(r)) return 0;
    if (Math.hypot(x, y) + r < RIM) {
      const ring = Array.from({ length: 72 }, (_, i) => view.project([x + r * Math.cos((i * Math.PI) / 36), y + r * Math.sin((i * Math.PI) / 36), 0]));
      view.push(30, (c) => {
        c.beginPath();
        ring.forEach(([a, b]) => c.lineTo(a, b));
        c.closePath();
        c.fillStyle = fade(colors.s3, 0.22);
        c.fill();
      });
    }
    view.circle([x, y], r, { stroke: colors.s3, width: 2.5, lift: 31 });
    return places.filter((p, i) => !corners.includes(i) && Math.hypot(p[0] - x, p[1] - y) < r * (1 - 1e-9)).length;
  }

  function draw() {
    view.clear();
    const now = steps.step;
    const last = now === flips.count;
    const triangles = threes(flips.triangles(now));
    if (view.solid) view.drawShape(table(mix(colors.stage, colors.ink, 0.1), mix(colors.stage, colors.ink, 0.3)));
    else view.circle([0, 0], RIM, { stroke: fade(colors.ink, 0.3), width: 1.5 });

    // Triangles that are farther away come first.
    const depth = (t) => t.reduce((sum, i) => sum + view.project(spot(i))[2], 0);
    const order = triangles.map((t) => [depth(t), t]).sort((a, b) => a[0] - b[0]);
    order.forEach(([, t], i) => piece(t, { fill: view.solid ? shade([...t]) : fade(colors.s1, 0.1), stroke: fade(colors.ink, 0.55), lift: 10 + i / triangles.length }));

    const broken = flips.broken(now);
    for (let i = 0; i < broken.length; i += 2) piece([broken[i], broken[i + 1]], { stroke: colors.s2, width: 2.5, lift: 20 });
    let shown = triangles.length ? [...triangles[picked % triangles.length]] : null;
    if (!last) {
      // The old side goes from b to d, and the new one from a to c.
      const [a, b, , d] = flips.flip(now);
      shown = [a, b, d];
      piece([b, d], { stroke: colors.s2, width: 6, lift: 32 });
    }
    const below = shown ? plane(shown) : 0;
    const corner = last ? -1 : flips.flip(now)[2];
    places.forEach((_, i) => view.dot(spot(i), i === corner ? 8 : 5, i === corner ? colors.s2 : shown?.includes(i) ? colors.s3 : colors.ink, { lift: 40 }));
    view.flush();

    const wrong = broken.length / 2;
    say(!triangles.length ? "All points are on one line, so there are no triangles." : last
      ? "No side folds the wrong way any more. The sheet is as low as it can be, and no point is below the plane of any triangle. These are the Delaunay triangles."
      : `The orange point is below the green plane, so the thick side sticks out like a ridge. The other side between these four points is lower. ${wrong === 1 ? "One side still folds" : `${wrong} sides still fold`} the wrong way.`);
    out.set({ wrong, below: plural(below, "point"), gap: gaps[now].toFixed(3) });
  }

  draggableByTouch(view, () => places.map((_, i) => ({
    at: spot(i),
    reach: 20,
    move: (to) => {
      places[i] = inside(to);
      change();
    },
  })));
  // A click picks the triangle under it.
  clickable(view, (event) => {
    if (steps.step < flips.count) return;
    const [x, y] = view.unproject(event);
    const side = (p, q) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
    const at = threes(flips.triangles(steps.step)).findIndex((t) => [0, 1, 2].every((k) => side(places[t[k]], places[t[(k + 1) % 3]]) >= 0));
    if (at >= 0) picked = at;
    view.dirty = true;
  });

  load();
  steps.play();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
