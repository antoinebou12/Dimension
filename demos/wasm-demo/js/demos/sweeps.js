// One sweep, step by step: the shape goes ahead by a way that is certainly free, measures, and goes on.

import { View, colors, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, player, readouts, stage } from "../ui.js";
import { clamp, hull2d } from "../math.js";

const FROM = [-2.1, 0, 0];
const WAY = [4.2, 0, 0];
const DEPTH = 0.2;
const ring = (radius, count = 40) => Array.from({ length: count }, (_, i) => [radius * Math.cos((2 * Math.PI * i) / count), radius * Math.sin((2 * Math.PI * i) / count)]);
const solid = (corners) => corners.flatMap(([x, y]) => [x, y, -DEPTH, x, y, DEPTH]);
const TRIANGLE = [[0.45, -0.3], [-0.35, -0.3], [-0.35, 0.4]];
const ROCK = [[0.5, 0.1], [0.2, 0.55], [-0.4, 0.45], [-0.6, -0.1], [-0.15, -0.55], [0.35, -0.4]];
/** The name and the size for the program, and the outline for the picture. */
const MOVING = {
  box: { name: "Plank", kind: "box", size: [0.6, 0.14, DEPTH], outline: [[-0.6, -0.14], [0.6, -0.14], [0.6, 0.14], [-0.6, 0.14]], tilt: 0.5 },
  ball: { name: "Ball", kind: "ball", size: [0.32], outline: ring(0.32), tilt: 0 },
  triangle: { name: "Wedge", kind: "hull", size: solid(TRIANGLE), outline: TRIANGLE, tilt: 0.2 },
};

export function mount(root, { Sweep }) {
  const kind = choice(root, "What moves", Object.entries(MOVING).map(([id, { name }]) => [id, name]), "box", () => solve(true));
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A shape that moves to the right in jumps until it touches a rock. Drag the rock up and down.");
  const chart = lineChart(right, { title: "Gap during the motion", x: "Part of the motion", y: "Meters", height: 220 });
  const numbers = readouts(right, { count: "Steps", part: "Free part", gap: "Gap" });
  const steps = player(root, { label: "Step", interval: 0.8, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const turn = bar.slider("Turns on the way", { min: 0, max: 2, step: 0.05, value: 0.35, format: (v) => String(v) }, () => solve());
  const grown = bar.toggle("Grow the rock instead", false, () => {
    turn.input.disabled = grown.checked;
    solve();
  });
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [2.9, 1.5] });
  let rock = [1.15, 0.2, 0];
  let found = { steps: [], hit: null, gaps: [] };
  let dirty = true;

  const spin = () => (grown.checked ? 0 : 2 * Math.PI * turn.value);

  function solve(again = false) {
    const { kind: name, size, tilt } = MOVING[kind.value];
    const turned = [Math.cos(tilt / 2), 0, 0, Math.sin(tilt / 2)];
    const sweep = new Sweep(name, size, FROM, turned, WAY, [0, 0, spin()], "hull", solid(ROCK), rock);
    const flat = sweep.steps();
    const list = Array.from({ length: flat.length / 9 }, (_, i) => {
      const [part, gap, speed, ...points] = flat.subarray(9 * i, 9 * i + 9);
      return { part, gap, speed, a: points.slice(0, 3), b: points.slice(3) };
    });
    const hit = [...sweep.hit()];
    const gaps = [...sweep.gaps(121)].map((gap, i) => [i / 120, gap]);
    sweep.free();
    found = { steps: list, hit: hit.length ? { part: hit[0], point: hit.slice(1, 4), normal: hit.slice(4) } : null, gaps };
    if (again) steps.restart();
    steps.setMax(list.length - 1);
    dirty = true;
  }

  /** The outline of the moving shape after a part of the motion. */
  function outline(part) {
    const { outline, tilt } = MOVING[kind.value];
    const [sin, cos] = [Math.sin(tilt + spin() * part), Math.cos(tilt + spin() * part)];
    return outline.map(([x, y]) => [FROM[0] + part * WAY[0] + cos * x - sin * y, FROM[1] + sin * x + cos * y, 0]);
  }

  function draw() {
    const now = Math.min(steps.step, found.steps.length - 1);
    const { part, gap, speed, a, b } = found.steps[now];
    const last = now === found.steps.length - 1;
    const stone = ROCK.map(([x, y]) => [x + rock[0], y + rock[1], 0]);
    view.clear();
    view.arrow(FROM, WAY, fade(colors.muted, 0.6), 1.5, -9);
    if (grown.checked) {
      // Every place of the middle where the shape would touch the rock.
      const middle = [FROM[0] + part * WAY[0], FROM[1], 0];
      const own = outline(part).map(([x, y]) => [x - middle[0], y - middle[1]]);
      const sum = hull2d(stone.flatMap(([x, y]) => own.map(([u, v]) => [x - u, y - v])));
      view.polygon(sum.map(([x, y]) => [x, y, 0]), { fill: fade(colors.s3, 0.16), stroke: colors.s3, width: 1.5, lift: -8 });
      view.dot(middle, 6, colors.s3, { lift: 5 });
    }
    view.polygon(stone, { fill: fade(colors.muted, 0.35), stroke: colors.ink, width: 2, lift: -5 });
    for (let i = 0; i < now; i++) view.polygon(outline(found.steps[i].part), { stroke: fade(colors.s1, 0.2 + (0.4 * (i + 1)) / (now + 1)), width: 1.3, lift: -3 });
    view.polygon(outline(part), { fill: fade(colors.s1, grown.checked ? 0.3 : 0.75), stroke: colors.s1, width: 2 });
    view.line(a, b, colors.s2, 3, { lift: 3 });
    for (const p of [a, b]) view.dot(p, 4.5, colors.s2, { lift: 4 });
    const { hit } = found;
    if (last && hit) view.arrow(hit.point, hit.normal.map((v) => 0.6 * v), colors.s3, 3, 6);
    view.flush();
    numbers.set({ count: `${now} of ${found.steps.length - 1}`, part: `${digits(100 * part, 3)} %`, gap: `${digits(1000 * Math.max(0, gap), 3)} mm` });
    say(!last ? (now ? "Measured again. On a part of the way that is too short for the orange gap, nothing can happen."
      : "The orange line is the shortest way between the two shapes. It says how far the shape can go for sure.")
      : hit ? `They touch after ${digits(100 * hit.part, 3)} % of the way. The green arrow is the normal: the direction in which the rock pushes back.`
        : "The way is free. The gap grows again, or the motion ends first.");
    // The straight line down from the current gap: what would happen at the highest speed.
    const end = Math.min(1, part + gap / Math.max(speed, 1e-9));
    chart.update({
      series: [
        { name: "Real gap", color: "s2", points: found.gaps },
        { name: "At worst", color: "s1", points: [[part, gap], [end, Math.max(0, gap - Math.max(speed, 0) * (end - part))]] },
      ],
      marker: part,
    });
  }

  let held = null;
  const pointer = (e) => view.unproject(e, [0, 0, 0]);
  canvas.addEventListener("pointerdown", (e) => {
    const p = pointer(e);
    held = [rock[0] - p[0], rock[1] - p[1]];
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!held) return;
    const p = pointer(e);
    rock = [clamp(p[0] + held[0], -0.4, 2.1), clamp(p[1] + held[1], -0.95, 0.95), 0];
    solve();
  });
  const stop = () => (held = null);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
  canvas.style.cursor = "grab";

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
