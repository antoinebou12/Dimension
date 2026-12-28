// Photos of a relief under different lights, and the shape and the paint that explain them.

import { Pixels } from "../pixels.js";
import { View, colors, mix, sequential } from "../view.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";

const SIDE = 72;
const MOST = 8;
/** The relief on the screen uses every second pixel. */
const EVERY = 2;

export function mount(root, { PhotoStudio }) {
  const photos = h("div", { class: "quad" });
  root.append(photos);
  const shots = Array.from({ length: MOST }, (_, i) => {
    const cell = h("div", {});
    photos.append(cell);
    return { cell, view: new View(stage(cell, `Photo ${i + 1} of the relief`, "square"), { orbit: false }) };
  });
  const row = h("div", { class: "pair found" });
  root.append(row);
  const [left, maps] = [h("div", {}, h("h3", {}, "The relief")), h("div", { class: "quad" })];
  row.append(left, maps);
  const canvas = stage(left, "The relief that was found, in 3D. Drag to turn it.", "photo-low");
  const map = (title, label) => {
    const cell = h("div", {}, h("h3", {}, title));
    maps.append(cell);
    return new View(stage(cell, label, "square"), { orbit: false });
  };
  const [direction, paint] = [map("Direction", "The direction of the surface at each pixel as a color"), map("Paint", "How bright the surface itself is")];
  const say = caption(root);
  const bar = controls(root);
  const count = bar.slider("Photos", { min: 2, max: MOST, value: 4 }, () => load());
  const tilt = bar.slider("Lights lean to the side by", { min: 5, max: 80, value: 40, format: (v) => `${v}°` }, () => load());
  const noise = bar.slider("Noise in the photos", { min: 0, max: 10, step: 0.5, value: 1, format: (v) => `${v}%` }, () => load());
  const truth = bar.toggle("Show the true relief", false, () => load());
  const numbers = readouts(root, { angle: "Error of the direction", paint: "Error of the paint", height: "Error of the height", holes: "Pixels without an answer" });

  const view = new View(canvas, { target: [0, -3, 0], fit: [50, 40], yaw: 0.5, pitch: 0.7 });
  const images = Array.from({ length: MOST + 2 }, () => new Pixels(SIDE, SIDE));
  const studio = new PhotoStudio(SIDE);
  let heights = [];
  let found = [];

  function load() {
    studio.shoot(count.value, tilt.value, noise.value / 100, 3);
    shots.forEach(({ cell, view: one }, i) => {
      cell.hidden = i >= count.value;
      if (cell.hidden) return;
      images[i].gray(studio.photo(i));
      one.dirty = true;
    });
    found = studio.found();
    heights = studio.heights(truth.checked);
    const [angle, bright, height, holes] = studio.errors();
    const none = holes === 1;
    numbers.set({
      angle: none ? "–" : `${digits(angle, 2)}°`,
      paint: none ? "–" : `${digits(100 * bright, 2)}%`,
      height: none ? "–" : `${digits(height, 2)} pixels`,
      holes: `${digits(100 * holes, 2)}%`,
    });
    say(none ? "Two photos give two equations for three unknown numbers. Many directions explain them, so there is no answer."
      : holes > 0.02 ? "Some pixels lie in the shadow of too many lights. Fewer than three photos show them, and they stay without an answer. The heights only guess a flat ground there."
        : noise.value === 0 ? "Without noise, the equations give the exact direction and paint of each pixel, although the stripes and the shape are mixed in every photo."
          : "The painted stripes look like a part of the shape in every single photo. Together, the photos tell both apart. More photos make the noise smaller.");
    view.dirty = direction.dirty = paint.dirty = true;
  }

  function drawMaps() {
    const none = [128, 128, 128];
    images[MOST].paint((i) => {
      const [x, y, z, bright] = found.subarray(4 * i, 4 * i + 4);
      return bright ? [x, y, z].map((v) => Math.round(127.5 * (v + 1))) : none;
    });
    images[MOST + 1].paint((i) => {
      const bright = found[4 * i + 3];
      return bright ? none.map(() => Math.round(255 * Math.min(1, bright) ** (1 / 2.2))) : none;
    });
    direction.clear();
    images[MOST].fit(direction);
    paint.clear();
    images[MOST + 1].fit(paint);
  }

  function drawRelief() {
    view.clear();
    const at = (i, k) => [i - SIDE / 2 + 0.5, heights[k * SIDE + i], k - SIDE / 2 + 0.5];
    const top = heights.reduce((a, b) => Math.max(a, b), 1);
    const low = heights.reduce((a, b) => Math.min(a, b), 0);
    for (let k = 0; k + EVERY < SIDE; k += EVERY)
      for (let i = 0; i + EVERY < SIDE; i += EVERY) {
        const corners = [at(i, k), at(i, k + EVERY), at(i + EVERY, k + EVERY), at(i + EVERY, k)];
        const height = (corners[0][1] + corners[2][1]) / 2;
        const [ux, uy, uz] = corners[2].map((v, c) => v - corners[0][c]);
        const [vx, vy, vz] = corners[3].map((v, c) => v - corners[1][c]);
        const normal = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
        const size = Math.hypot(...normal) || 1;
        const fill = view.shade(mix(colors.shape, sequential((height - low) / (top - low || 1)), 0.75), normal.map((v) => v / size));
        view.polygon(corners, { fill, stroke: fill, width: 0.8 });
      }
    view.flush();
  }

  load();
  return {
    redraw() {
      view.dirty = direction.dirty = true;
      for (const { view: one } of shots) one.dirty = true;
    },
    frame() {
      shots.forEach(({ cell, view: one }, i) => {
        if (cell.hidden || !one.dirty) return;
        one.clear();
        images[i].fit(one);
        one.dirty = false;
      });
      if (direction.dirty || paint.dirty) drawMaps();
      if (view.dirty) drawRelief();
      view.dirty = direction.dirty = paint.dirty = false;
    },
  };
}
