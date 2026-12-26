// An island out of thousands of soft blobs that you can turn.

import { Pixels } from "../pixels.js";
import { View, colors, rgb } from "../view.js";
import { Stopwatch, choice, controls, digits, readouts, stage } from "../ui.js";

// While the picture moves, it gets fewer rows of pixels if a picture takes too many milliseconds.
const [FEWEST, SLOW, FAST] = [160, 13, 9];

export function mount(root, { SplatScene }) {
  const refresh = () => (dirty = true);
  const kind = choice(root, "How to draw", [["blobs", "Soft blobs"], ["solid", "Solid ellipses"]], "blobs", refresh);
  const view = new View(stage(root, "A small island with a tree, a house and a pond, made of blobs", "tall grab"), { yaw: 0.5, pitch: 0.4 });
  const bar = controls(root);
  const percent = (v) => `${Math.round(100 * v)}%`;
  const size = bar.slider("Size of the blobs", { min: 0.05, max: 1.2, step: 0.05, value: 1, format: percent }, refresh);
  const distance = bar.slider("Distance", { min: 3, max: 12, step: 0.1, value: 7, format: (v) => v.toFixed(1) }, refresh);
  const sorted = bar.toggle("Sort by depth", true, refresh);
  const turning = bar.toggle("Keep turning", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  const numbers = readouts(root, { count: "Blobs", time: "Time for a picture", size: "Pixels" });

  const scene = new SplatScene(1, 1);
  const watch = new Stopwatch();
  let pixels = null;
  let rows = 320;
  let still = 0;
  let sharp = false;
  let dirty = true;
  view.canvas.addEventListener("pointerdown", () => (turning.checked = false));
  view.canvas.addEventListener("keydown", (e) => (turning.checked &&= !e.key.startsWith("Arrow")));

  function draw(height) {
    const width = Math.round((height * view.width) / view.height);
    if (pixels?.width !== width || pixels.height !== height) {
      pixels = new Pixels(width, height);
      scene.resize(width, height);
    }
    const background = rgb(colors.stage).map((v) => v / 255);
    const picture = () => scene.draw([view.yaw, view.pitch, distance.value], size.value, sorted.checked, kind.value === "solid", background);
    view.clear();
    pixels.rgba(watch.run(picture)).draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    numbers.set({ count: scene.count(), time: `${digits(watch.value, 2)} ms`, size: `${width} × ${height}` });
  }

  return {
    redraw: refresh,
    frame(dt) {
      if (turning.checked) view.turn(0.25 * dt, 0);
      const full = Math.round(view.height);
      if (dirty || view.dirty) {
        const limit = Math.min(rows, full);
        draw(limit);
        if (watch.value > SLOW) rows = Math.max(FEWEST, limit - 20);
        if (watch.value < FAST) rows = Math.min(full, limit + 20);
        [still, sharp] = [0, limit === full];
        dirty = view.dirty = false;
      } else if (!sharp && (still += dt) > 0.25) {
        // Nothing moves, so there is time for all pixels.
        const { value } = watch;
        watch.value = 0;
        draw(full);
        watch.value = value;
        sharp = true;
      }
    },
  };
}
