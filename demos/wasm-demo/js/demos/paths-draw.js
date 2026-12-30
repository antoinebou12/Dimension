// A line drawn by hand. Most of its points can go without a visible change.

import { View, colors, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { caption, controls, readouts, stage } from "../ui.js";

/** A wavy line with a shaky hand, for readers who have not drawn yet. */
const EXAMPLE = Array.from({ length: 320 }, (_, k) => {
  const t = k / 319;
  const shake = 0.018 * Math.sin(97 * t) + 0.014 * Math.sin(211 * t + 1);
  return [-4.3 + 8.6 * t, 1.35 * Math.sin(8.5 * t) * (1 - 0.5 * t) + shake];
});

export function mount(root, { PathRoute, thinLine }) {
  const view = new View(stage(root, "A line drawn by hand, and the few points that are left of it"), { flat: true, fit: [5, 2.3] });
  const say = caption(root);
  const row = controls(root);
  const error = row.slider("Most distance", { min: 0.01, max: 0.6, step: 0.01, value: 0.08, format: (v) => `${v.toFixed(2)} m` }, () => load());
  const smooth = row.toggle("Smooth curve", true, () => load());
  row.button("Example", () => {
    drawn = EXAMPLE;
    load();
  });
  const out = readouts(root, { drawn: "Points drawn", kept: "Points kept", gap: "Farthest from the curve" });

  let drawn = EXAMPLE;
  let kept = [];
  let line = [];
  let drawing = false;
  view.canvas.style.touchAction = "none";
  view.canvas.style.cursor = "crosshair";

  const flat = (points) => new Float32Array(points.flatMap(([x, y]) => [x, y, 0]));

  function load() {
    kept = Array.from(thinLine(flat(drawn), error.value), (k) => drawn[k]);
    const route = new PathRoute(flat(kept), smooth.checked ? "smooth" : "straight", false);
    line = groups(route.line(), 3);
    const gap = Math.max(...drawn.map(([x, y]) => route.gap([x, y, 0])));
    route.free();
    out.set({ drawn: drawn.length, kept: kept.length, gap: `${gap.toFixed(2)} m` });
    say(`${kept.length} of ${drawn.length} points are enough. ${smooth.checked ? "The curve through them is smoother than the hand was." : "Between them, the line is straight."} Draw a line of your own.`);
    view.dirty = true;
  }

  view.canvas.addEventListener("pointerdown", (event) => {
    drawing = true;
    view.canvas.setPointerCapture(event.pointerId);
    drawn = [view.unproject(event).slice(0, 2)];
  });
  view.canvas.addEventListener("pointermove", (event) => {
    if (!drawing) return;
    const at = view.unproject(event).slice(0, 2);
    const last = drawn.at(-1);
    if (Math.hypot(at[0] - last[0], at[1] - last[1]) > 0.015) drawn.push(at);
    if (drawn.length > 1) load();
  });
  const stop = () => {
    drawing = false;
    if (drawn.length < 2) drawn = EXAMPLE;
    load();
  };
  view.canvas.addEventListener("pointerup", () => drawing && stop());
  view.canvas.addEventListener("pointercancel", () => drawing && stop());

  function draw() {
    view.clear();
    strokePath(view, drawn.map(([x, y]) => [x, y, 0]), fade(colors.s2, 0.75), 5);
    strokePath(view, line, colors.s1, 2.5, { lift: 1 });
    kept.forEach(([x, y]) => view.dot([x, y, 0], 5, colors.ink, { lift: 2 }));
    view.flush();
  }

  load();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
