// A sky with clouds from a small cube of noise, with a switch for each part of it.

import { CloudPicture, SIDE, noiseOf } from "../cloud-picture.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { View } from "../view.js";

const PARTS = [
  ["profiled", "Flat below, round above", "Now the height does not matter, and the clouds end like cut with a knife."],
  ["detail", "Fine noise at the edges", "Only the coarse noise is left. The clouds look like cotton without fibers."],
  ["shaded", "Shadow inside", "Every place gets the full sun, so the clouds have no shape. Most of what you see of a cloud is its own shadow."],
  ["scatters", "Light goes on", "Drops send light the same way to all sides now. Look at the sun: the bright edges of the clouds are gone."],
  ["bounces", "Many bounces", "Light that meets more than one drop is lost now, and thick clouds get much too dark."],
  ["jitters", "Random start", "All rays step at the same places now. With few steps, you see layers."],
];

export function mount(root, { CloudNoise }) {
  const canvas = stage(root, "A sky with clouds. Drag to look around.", "tall grab");
  const view = new View(canvas, { flat: true });
  const say = caption(root);
  const switches = controls(root);
  const boxes = Object.fromEntries(PARTS.map(([id, name, without]) => [id, switches.toggle(name, true, (on) => say(on ? TEXT : without))]));
  const bar = controls(root);
  const cover = bar.slider("Clouds in the sky", { min: 0, max: 1, step: 0.01, value: 0.44, format: (v) => `${Math.round(100 * v)}%` });
  const thick = bar.slider("Water in them", { min: 2, max: 40, step: 1, value: 16 });
  const detail = bar.slider("Torn edges", { min: 0, max: 1, step: 0.01, value: 0.42, format: (v) => v.toFixed(2) });
  const height = bar.slider("Height of the sun", { min: 0, max: 80, step: 1, value: 24, format: (v) => `${v}°` });
  const wind = bar.slider("Wind", { min: 0, max: 1, step: 0.05, value: 0.25, format: (v) => v.toFixed(2) });
  const steps = bar.slider("Steps of a ray", { min: 4, max: 96, step: 4, value: 48 });
  const numbers = readouts(root, { noise: "Time for the noise", size: "Its size", draw: "Time for a picture", pixels: "Pixels" });
  const TEXT = "Drag to look around. Take away one part after another to see what it does.";
  const picture = new CloudPicture(view);
  let time = 0;
  // With the sun on the right, the light comes from the side and shows the shapes.
  let eye = [-0.3, 0.34];
  let drift = [0, 0, 0];

  const { noise, time: made } = noiseOf(CloudNoise);
  numbers.set({ noise: `${Math.round(made)} ms`, size: `${SIDE}³ places, ${(4 * SIDE ** 3) / 2 ** 20} MB` });
  picture.load(noise.bytes(), SIDE);
  say(picture.gl ? TEXT : "This browser has no WebGL 2, which draws the clouds.");

  let from = null;
  canvas.addEventListener("pointerdown", (event) => {
    from = [event.clientX, event.clientY];
    canvas.setPointerCapture(event.pointerId);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!from) return;
    const turn = 1.25 / canvas.clientHeight;
    eye = [eye[0] - turn * (event.clientX - from[0]), Math.max(-0.15, Math.min(1.45, eye[1] + turn * (event.clientY - from[1])))];
    from = [event.clientX, event.clientY];
  });
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (from = null));

  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (!picture.gl) return;
      drift = [drift[0] + dt * wind.value, 0, drift[2] + 0.3 * dt * wind.value];
      const angle = (height.value * Math.PI) / 180;
      const spent = picture.draw({
        yaw: eye[0],
        pitch: eye[1],
        sun: [0.38 * Math.cos(angle), Math.sin(angle), -0.925 * Math.cos(angle)],
        drift,
        cover: cover.value,
        detail: detail.value,
        thick: thick.value,
        steps: steps.value,
        uses: Object.fromEntries(PARTS.map(([id]) => [id, boxes[id].checked])),
      });
      if (spent === null) return;
      time += (spent - time) * (time ? 0.08 : 1);
      numbers.set({ draw: `${time.toFixed(1)} ms`, pixels: `${picture.canvas.width} × ${picture.canvas.height}` });
    },
  };
}
