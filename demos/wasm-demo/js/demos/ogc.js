// Threads and rings that fall into a box and never cross. Without their circles, they do.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Stopwatch, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";
import { iconButton } from "../icons.js";
import { sides } from "../sides.js";

const FRAME = 1 / 60;
/** Seconds between two throws, as long as nobody touches the box. */
const AGAIN = 4;

export function mount(root, { OgcScene }) {
  const [left, right] = sides(root);
  const method = choice(left, "Method", [["circles", "With circles"], ["push", "Only the push"]], "circles", () => start());
  const canvas = stage(left, "Threads and rings in a box with two pegs. Pull on them with the pointer.", "tall grab");
  legend(left, [["s2", "Small circle: something is close"], ["s1", "Large circle: free to go"], ["shape", "Zone that pushes"], ["bad", "Crossing"]]);
  const bar = controls(right);
  const strength = bar.slider("How hard", { min: 2, max: 60, value: 12, format: (v) => `${v} m/s` });
  const pace = bar.slider("Speed of time", { min: 5, max: 100, step: 5, value: 100, format: (v) => `${v} %` });
  iconButton(bar, "shake", "Shake the box", () => {
    waited = -Infinity;
    scene.shake(strength.value);
  });
  iconButton(bar, "again", "Start again", () => start());
  const zones = bar.toggle("Zones", true);
  const circles = bar.toggle("Circles", true);
  const numbers = readouts(right, { crossings: "Crossings", gap: "Smallest gap", checks: "Measured in a step", time: "Computing time" });
  const view = new View(canvas, { flat: true, target: [0, 0.78, 0], fit: [1.27, 0.87] });
  const watch = new Stopwatch();
  let scene = null;
  let fixed = [];
  let threads = [];
  let hand = null;
  let checks = 0;
  let waited = matchMedia("(prefers-reduced-motion: reduce)").matches ? -Infinity : AGAIN - 1.2;

  function start() {
    scene?.free();
    scene = new OgcScene("box");
    fixed = scene.fixed();
    // Each piece belongs to the same thread as the one before if they share a point.
    threads = [];
    for (const [a, b] of groups(Float64Array.from(scene.edges()), 2)) {
      if (threads.at(-1)?.at(-1) !== a) threads.push([a]);
      threads.at(-1).push(b);
    }
    hand = null;
    watch.value = 0;
  }

  const point = (flat, i) => [flat[2 * i], flat[2 * i + 1], 0];
  draggable(view, () => {
    const flat = scene.points();
    return Array.from(fixed, (_, i) => i).filter((i) => !fixed[i]).map((i) => ({
      at: point(flat, i),
      reach: 34,
      move: ([x, y]) => {
        waited = -Infinity;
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
    const crossings = groups(scene.crossings(), 2);
    const k = view.scale;
    const { radius } = scene;
    const paths = threads.map((ends) => {
      const path = new Path2D();
      ends.forEach((i) => path.lineTo(all[i][0], all[i][1]));
      return path;
    });
    view.clear();
    view.push(0, (c) => {
      c.lineCap = c.lineJoin = "round";
      // Every thread on its own, so that two zones look darker where they push each other.
      c.lineWidth = 2 * radius * k;
      c.strokeStyle = fade(colors.shape, 0.4);
      if (zones.checked) paths.forEach((path) => c.stroke(path));
      if (circles.checked && method.value === "circles") {
        scene.circles().forEach((r, i) => {
          if (fixed[i]) return;
          const color = mix(colors.s2, colors.s1, Math.max(0, Math.min(1, 2 * r / radius - 0.7)));
          c.beginPath();
          c.arc(all[i][0], all[i][1], Math.max(1.5, r * k), 0, 7);
          c.fillStyle = fade(color, 0.22);
          c.fill();
          c.strokeStyle = color;
          c.lineWidth = 1.2;
          c.stroke();
        });
      }
      const shades = [mix(colors.s1, colors.ink, 0.1), mix(colors.s1, colors.ink, 0.5), mix(colors.s1, colors.stage, 0.4)];
      paths.forEach((path, t) => {
        const wall = fixed[threads[t][0]];
        c.lineWidth = wall ? 5 : 3.5;
        c.strokeStyle = wall ? colors.ink : threads[t].length > 20 ? shades[t % 3] : mix(colors.s3, colors.ink, 0.15);
        c.stroke(path);
      });
      for (const [x, y] of crossings) {
        const [px, py] = view.project([x, y, 0]);
        c.beginPath();
        c.arc(px, py, 8, 0, 7);
        c.strokeStyle = colors.bad;
        c.lineWidth = 3;
        c.stroke();
      }
    });
    if (hand) {
      view.line(point(flat, hand.i), [...hand.target, 0], colors.s2, 2, { dash: [5, 5], lift: 1 });
      view.dot(point(flat, hand.i), 7, colors.s2, { lift: 2 });
    }
    view.flush();
    numbers.set({
      crossings: crossings.length,
      gap: crossings.length ? "none" : `${digits(1000 * scene.smallestGap, 2)} mm`,
      checks: `${checks} ×`,
      time: `${digits(watch.value, 2)} ms`,
    });
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      waited += dt;
      if (waited > AGAIN) {
        waited = 0;
        scene.shake(strength.value);
      }
      watch.run(() => scene.step((FRAME * pace.value) / 100, method.value === "circles"));
      checks = scene.checks;
      // New circles around the places that are drawn.
      scene.measure();
      draw();
    },
  };
}
