// Threads and rings that fall into a box and never cross. Without their circles, they do.

import { View, colors, draggable, fade } from "../view.js";
import { Stopwatch, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const FRAME = 1 / 60;

export function mount(root, { OgcScene }) {
  const method = choice(root, "Method", [["circles", "With circles"], ["push", "Only the push"]], "circles");
  const canvas = stage(root, "Threads and rings in a box with two pegs. Pull on them with the pointer.", "tall grab");
  const bar = controls(root);
  bar.button("Shake the box", () => shake());
  const strength = bar.slider("How hard", { min: 2, max: 60, value: 12, format: (v) => `${v} m/s` });
  const zones = bar.toggle("Show the zones", true);
  const circles = bar.toggle("Show the circles", true);
  bar.button("Start again", () => start());
  const numbers = readouts(root, { crossings: "Crossings", gap: "Smallest gap", checks: "Times it measured in a step", time: "Computing time" });
  legend(root, [["s2", "Circle: this far the point may go before the next measuring"], ["shape", "Zone that pushes"]]);
  const view = new View(canvas, { flat: true, target: [0, 0.74, 0], fit: [1.32, 0.84] });
  const watch = new Stopwatch();
  let scene = null;
  let edges = [];
  let fixed = [];
  let hand = null;

  function start() {
    scene?.free();
    scene = new OgcScene("box");
    edges = scene.edges();
    fixed = scene.fixed();
    hand = null;
    watch.value = 0;
  }
  const shake = () => scene.shake(strength.value);

  const point = (flat, i) => [flat[2 * i], flat[2 * i + 1], 0];
  draggable(view, () => {
    const flat = scene.points();
    return Array.from(fixed, (f, i) => i).filter((i) => !fixed[i]).map((i) => ({
      at: point(flat, i),
      reach: 34,
      move: ([x, y]) => {
        hand = { i, target: [x, y] };
        scene.pull(i, x, y);
      },
    }));
  });
  const letGo = () => {
    hand = null;
    scene.pull(-1, 0, 0);
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    const flat = scene.points();
    const all = Array.from(fixed, (_, i) => view.project(point(flat, i)));
    const k = view.scale;
    view.clear();
    // Each piece belongs to the same thread as the one before if they share a point.
    const lines = [new Path2D(), new Path2D()];
    for (let i = 0; i < edges.length; i += 2) {
      const path = lines[fixed[edges[i]] ? 0 : 1];
      path.moveTo(all[edges[i]][0], all[edges[i]][1]);
      path.lineTo(all[edges[i + 1]][0], all[edges[i + 1]][1]);
    }
    view.push(0, (c) => {
      c.lineCap = c.lineJoin = "round";
      if (zones.checked) {
        c.strokeStyle = fade(colors.shape, 0.45);
        c.lineWidth = 2 * scene.radius * k;
        lines.forEach((path) => c.stroke(path));
      }
      c.lineWidth = 4;
      c.strokeStyle = colors.ink;
      c.stroke(lines[0]);
      c.lineWidth = 3;
      c.strokeStyle = colors.s1;
      c.stroke(lines[1]);
      if (circles.checked && method.value === "circles") {
        c.strokeStyle = fade(colors.s2, 0.8);
        c.lineWidth = 1;
        scene.circles().forEach((r, i) => {
          if (fixed[i]) return;
          c.beginPath();
          c.arc(all[i][0], all[i][1], Math.min(r, 0.3) * k, 0, 7);
          c.stroke();
        });
      }
    });
    if (hand) {
      view.line(point(flat, hand.i), [...hand.target, 0], colors.s2, 2, { dash: [5, 5], lift: 1 });
      view.dot(point(flat, hand.i), 7, colors.s2, { lift: 2 });
    }
    view.flush();
    numbers.set({ crossings: scene.crossings, gap: scene.crossings ? "none" : `${digits(1000 * scene.smallestGap, 2)} mm`, checks: scene.checks, time: `${digits(watch.value, 2)} ms` });
  }

  start();
  return {
    redraw: () => draw(),
    frame() {
      watch.run(() => scene.step(FRAME, method.value === "circles"));
      scene.measure();
      draw();
      view.dirty = false;
    },
  };
}
