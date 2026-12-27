// Pick a point in a cut-open mesh and count how a ray from it crosses the surface.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, choice, controls, legend, player, readouts, stage } from "../ui.js";
import { clamp, cross, mulAdd, normalize, scale, sub, vectors } from "../math.js";
import { split } from "../mesh.js";
import { bands, cutOpen, drawSlice, join, plain, signed, stretches, tag } from "../winding.js";

const NAMES = [["ring", "Ring"], ["balls", "Two balls"], ["hollow", "Hollow box"], ["inward", "Inward ball"], ["open", "Open ball"]];
const HALF = [1.75, 1.15];
const ROWS = 230;
/** Where to take averages over all directions, for the shape with a hole, and in how many cells. */
const [AREA, GRID] = [[-1.1, -1.05, 1.1, 1.3], [110, 118]];

export function mount(root, { TriMesh, Winding }) {
  const at = (mesh, x) => {
    const moved = mesh.moved([x, 0, 0]);
    mesh.free();
    return moved;
  };
  // The point where each shape starts, and the direction of its ray in degrees.
  const SHAPES = {
    ring: { point: [-0.95, 0.06], angle: 6, make: () => TriMesh.ring(0.95, 0.38, 56, 24) },
    balls: { point: [0, -0.1], angle: 20, make: () => join(TriMesh, [{ mesh: at(TriMesh.ball(0.8, 3), -0.45) }, { mesh: at(TriMesh.ball(0.8, 3), 0.45) }]) },
    hollow: { point: [0, 0], angle: 12, make: () => join(TriMesh, [{ mesh: TriMesh.cuboid([1.15, 0.8, 0.8]) }, { mesh: TriMesh.ball(0.5, 3), inward: true }]) },
    inward: { point: [0.86, 0.12], angle: 174, make: () => join(TriMesh, [{ mesh: at(TriMesh.cuboid([0.9, 0.75, 0.75]), -0.4) }, { mesh: at(TriMesh.ball(0.6, 3), 0.7), inward: true }]) },
    open: { point: [0, -0.15], angle: 10, open: true, make: () => withHole(TriMesh.ball(1, 3), 0.35) },
  };

  /** Leaves out all triangles that reach above `height`. */
  function withHole(ball, height) {
    const { positions, indices } = ball;
    ball.free();
    const kept = [];
    for (let i = 0; i < indices.length; i += 3) {
      const t = indices.subarray(i, i + 3);
      if (t.every((v) => positions[3 * v + 1] < height)) kept.push(...t);
    }
    return new TriMesh(positions, new Uint32Array(kept));
  }

  const kind = choice(root, "Shape", NAMES, "ring", () => pick());
  const { left, right } = split(root);
  const view = new View(stage(left, "A mesh cut in half, with a point and a ray that you can move"), { fit: HALF, yaw: -0.5, pitch: 0.32 });
  legend(left, [["s1", "+1: the ray leaves"], ["s2", "−1: the ray enters"], ["s3", "Front of the surface"]]);
  const steps = player(left, { label: "Crossing", interval: 1.3, onChange: () => show() });
  const say = caption(left);
  const numbers = readouts(right, { number: "Winding number", inside: "The point is", average: "Average over all directions" });
  const bar = controls(right);
  const angle = bar.slider("Direction of the ray", { min: -180, max: 180, step: 1, value: 6, format: (v) => `${plain(v)}°` }, () => aim());
  const hint = document.createElement("p");
  hint.textContent = "Click anywhere on the cut to pick a point, or drag the point and the tip of the ray. Drag beside them to look from another side.";
  right.append(hint);

  const ready = {};
  let shape = null;
  let point = [0, 0, 0];
  let rays = null;
  let crossings = [];
  let hover = null;
  let dirty = true;

  /** Mesh, cut and slice of a shape. They never change, so each one is made once. */
  function prepare(name) {
    const mesh = SHAPES[name].make();
    const straight = new Winding(mesh, 0);
    const h = HALF[1];
    const slice = SHAPES[name].open
      ? bands(straight.averages(...AREA, ...GRID), AREA, ...GRID)
      : stretches(straight.rows(-h, h, ROWS), -h, h, ROWS);
    const points = vectors(mesh.positions);
    const triangles = mesh.indices;
    return { mesh, straight, slice, points, triangles, ...cutOpen(points, triangles) };
  }

  function pick() {
    shape = ready[kind.value] ??= prepare(kind.value);
    const start = SHAPES[kind.value];
    point = [...start.point, 0];
    angle.value = start.angle;
    hover = null;
    aim(true);
  }

  /** Turns the ray to the angle of the slider. */
  function aim(fromStart = false) {
    rays?.free();
    rays = new Winding(shape.mesh, (angle.value * Math.PI) / 180);
    count(fromStart);
  }

  function count(fromStart = false) {
    const flat = rays.crossings(point);
    crossings = [];
    for (let i = 0; i < flat.length; i += 3) crossings.push({ distance: flat[i], turn: flat[i + 1], triangle: flat[i + 2] });
    const play = fromStart && !matchMedia("(prefers-reduced-motion: reduce)").matches;
    steps.setMax(crossings.length, play ? 0 : crossings.length);
    if (play) steps.play();
  }

  const sum = (n = crossings.length) => crossings.slice(0, n).reduce((s, c) => s + c.turn, 0);
  const isOpen = () => Boolean(SHAPES[kind.value].open);

  function show() {
    if (!shape) return;
    const total = sum();
    const average = rays.average(point);
    numbers.set({
      number: isOpen() ? `${plain(total)} for this ray` : plain(total),
      inside: isOpen() ? `${average > 0.5 ? "more inside" : "more outside"}` : total ? "inside" : "outside",
      average: plain(average.toFixed(2).replace(/^-0\.00$/, "0.00")),
    });
    say(explain(steps.step, total, average));
    dirty = true;
  }

  function explain(step, total, average) {
    if (step === 0 && crossings.length) return "Send a ray from the point in any direction, and start counting at 0.";
    const c = crossings[step - 1];
    const moved = !c
      ? "The ray meets nothing, so the count stays 0."
      : c.turn > 0
        ? `Crossing ${step}: the ray leaves through the front of the surface. Add 1, which makes ${plain(sum(step))}.`
        : `Crossing ${step}: the ray enters, against the green arrow. Take 1 away, which makes ${plain(sum(step))}.`;
    if (step < crossings.length) return moved;
    if (isOpen()) return `${moved} This surface has a hole, so another direction may give another number. The average over all of them is ${plain(average.toFixed(2))}.`;
    const meaning = {
      "-1": "A number below 0 means that an inside-out surface goes around the point.",
      0: "The point is outside.",
      1: "The point is inside.",
    }[total] ?? `The point is inside of ${total} parts at once.`;
    return `${moved} ${meaning} Every other direction gives the same number.`;
  }

  /** Point of the cut under the pointer, or null if the view is almost from the side. */
  function onCut(event) {
    const { origin, direction } = view.ray(event);
    if (Math.abs(direction[2]) < 0.05 * Math.hypot(...direction)) return null;
    const p = mulAdd(origin, direction, -origin[2] / direction[2]);
    return [p[0], p[1], 0];
  }

  const heading = () => [Math.cos((angle.value * Math.PI) / 180), Math.sin((angle.value * Math.PI) / 180), 0];
  /** Length of the ray in the picture: up to the border, but past the last crossing. */
  const reach = () => {
    const direction = heading();
    const free = [0, 1].map((k) => (direction[k] ? (HALF[k] - 0.05) / Math.abs(direction[k]) - (point[k] * Math.sign(direction[k])) / Math.abs(direction[k]) : Infinity));
    return Math.max(0.5, (crossings.at(-1)?.distance ?? 0) + 0.25, Math.min(...free));
  };
  const tip = () => mulAdd(point, heading(), reach());

  function moveTo(p) {
    if (!p) return;
    point = [clamp(p[0], -HALF[0], HALF[0]), clamp(p[1], -HALF[1], HALF[1]), 0];
    count();
  }

  draggable(view, () => [
    { at: point, reach: 26, move: (_, event) => moveTo(onCut(event)) },
    {
      at: tip(),
      reach: 26,
      move: (_, event) => {
        const p = onCut(event);
        if (!p) return;
        angle.value = Math.round((Math.atan2(p[1] - point[1], p[0] - point[0]) * 180) / Math.PI);
        aim();
      },
    },
  ]);

  // A click that does not turn the view picks a point.
  const { canvas } = view;
  let pressed = null;
  canvas.addEventListener("pointerdown", (e) => (pressed = view.busy ? null : [e.clientX, e.clientY]));
  canvas.addEventListener("pointerup", (e) => {
    if (pressed && Math.hypot(e.clientX - pressed[0], e.clientY - pressed[1]) < 5) moveTo(onCut(e));
    pressed = null;
  });
  canvas.addEventListener("pointermove", (e) => {
    const p = e.pointerType === "mouse" && !e.buttons ? onCut(e) : null;
    hover = p && Math.abs(p[0]) < HALF[0] && Math.abs(p[1]) < HALF[1] ? p : null;
    dirty = true;
  });
  canvas.addEventListener("pointerleave", () => ((hover = null), (dirty = true)));

  const numberAt = (p) => (isOpen() ? plain(shape.straight.average(p).toFixed(2).replace(/^-0\.00$/, "0.00")) : plain(shape.straight.number(p)));

  function draw() {
    view.clear();
    // The half behind the cut, then the cut, then a hint of the half that was taken away.
    const eye = view.fromView([0, 0, view.far]);
    const [behind, ahead] = eye[2] > 0 ? [shape.back, shape.front] : [shape.front, shape.back];
    const face = (corners, inside) => {
      const normal = normalize(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
      return view.shade(inside ? mix(colors.shape, colors.stage, 0.45) : colors.shape, inside ? scale(normal, -1) : normal);
    };
    for (const corners of behind) {
      const fill = face(corners);
      view.polygon(corners, { fill, stroke: mix(fill, colors.stage, 0.35), width: 0.7, cull: true });
      if (!isOpen()) continue;
      const wall = face(corners, true);
      view.polygon([...corners].reverse(), { fill: wall, stroke: mix(wall, colors.stage, 0.35), width: 0.7, cull: true });
    }
    drawSlice(view, shape.slice, undefined, 100);
    for (const [a, b] of shape.line) view.line(a, b, colors.ink, 1.5, { lift: 200 });
    for (const corners of ahead) view.polygon(corners, { fill: fade(colors.shape, 0.1), stroke: fade(colors.muted, 0.14), width: 0.6, cull: true, lift: 300 });

    const step = steps.step;
    const direction = heading();
    const done = step >= crossings.length;
    const reached = crossings[step - 1]?.distance ?? 0;
    if (done) {
      view.arrow(point, scale(direction, reach()), colors.ink, 2.5, 400);
    } else {
      view.line(point, mulAdd(point, direction, reached), colors.ink, 2.5, { lift: 400 });
      view.line(mulAdd(point, direction, reached), tip(), colors.ink, 1.5, { dash: [2, 6], lift: 400 });
      view.dot(tip(), 5, colors.muted, { lift: 400 });
    }
    crossings.forEach((c, i) => {
      if (i >= step) return;
      const p = mulAdd(point, direction, c.distance);
      const [a, b, d] = [0, 1, 2].map((k) => shape.points[shape.triangles[3 * c.triangle + k]]);
      view.arrow(p, scale(normalize(cross(sub(b, a), sub(d, a))), 0.26), colors.s3, 2.5, 500);
      const color = c.turn > 0 ? colors.s1 : colors.s2;
      view.dot(p, i === step - 1 && !done ? 8 : 6, color, { lift: 600 });
      tag(view, p, signed(c.turn), { dy: 22, color });
    });
    view.dot(point, 8, colors.ink, { lift: 700 });
    tag(view, point, `w = ${isOpen() ? numberAt(point) : plain(sum(step))}`, { dy: -24 });
    if (hover) {
      view.dot(hover, 3, colors.ink, { lift: 700 });
      tag(view, hover, numberAt(hover), { dx: 20, dy: -16, color: colors.muted });
    }
    view.flush();
  }

  pick();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
