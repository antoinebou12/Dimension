// A ball that only the sky lights, traced path by path.

import { Pixels } from "../pixels.js";
import { skies } from "../skies.js";
import { choice, controls, digits, readouts, stage } from "../ui.js";
import { View } from "../view.js";

const SIZE = [480, 300];
const SAMPLES = 256;
/** Milliseconds per picture of the page. */
const BUDGET = 12;

export function mount(root, wasm) {
  let now = null;
  let ball = null;
  let busy = false;
  let spent = 0;
  let shown = -1;

  const show = skies(root, wasm, (next) => {
    now = next;
    start();
  });
  const material = choice(root, "Material", [["matte", "Matte"], ["paint", "Car paint"], ["gold", "Gold"], ["mirror", "Mirror"], ["glass", "Glass"]], "paint", start);
  const canvas = stage(root, "A ball on a round table under the sky. Drag to turn the sky.", "sky-ball");
  const view = new View(canvas, { flat: true });
  const image = new Pixels(...SIZE);
  const row = controls(root);
  const turn = row.slider("Turn the sky", { min: -180, max: 180, step: 5, value: 0, format: (v) => `${v}°` }, start);
  const stops = row.slider("Exposure", { min: -4, max: 4, step: 0.5, value: 0, format: (v) => `${v > 0 ? "+" : ""}${v} stops` }, () => (shown = -1));
  const out = readouts(root, { samples: "Paths per pixel", rays: "Rays", time: "Time" });

  // Dragging sideways turns the sky, like walking around the ball.
  let last = null;
  canvas.addEventListener("pointerdown", (e) => {
    last = e.clientX;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (last === null || Math.abs(e.clientX - last) < 4) return;
    const degrees = turn.value + 5 * Math.round((e.clientX - last) / 4);
    turn.value = ((((degrees + 180) % 360) + 360) % 360) - 180;
    last = e.clientX;
    start();
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (last = null));

  function start() {
    ball?.free();
    ball = new wasm.SkyBall(now.sky, material.value, SIZE, (turn.value * Math.PI) / 180, true, SAMPLES, 6);
    [busy, spent, shown] = [true, 0, -1];
  }

  function draw() {
    image.rgba(ball.pixels(stops.value));
    view.clear();
    image.fit(view, { smooth: true });
    out.set({
      samples: `${ball.samples} of ${SAMPLES}`,
      rays: ball.rays > 1e6 ? `${digits(ball.rays / 1e6, 3)} million` : String(ball.rays),
      time: `${digits(spent / 1000, 2)} s`,
    });
    shown = ball.samples;
  }

  show();
  return {
    redraw: draw,
    frame() {
      const begin = performance.now();
      while (busy && performance.now() - begin < BUDGET) busy = ball.run(2);
      if (busy || shown !== ball.samples) spent += performance.now() - begin;
      // The first round fills the picture from the middle. Later, whole rounds are enough.
      if (shown !== ball.samples || ball.samples === 0 || view.dirty) {
        view.dirty = false;
        draw();
      }
    },
  };
}
