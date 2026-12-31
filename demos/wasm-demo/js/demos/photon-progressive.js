// Paths, one photon map, and many small maps, all after the same time.

import { gallery, percent } from "../painters.js";
import { iconButton } from "../icons.js";
import { controls } from "../ui.js";

const SIZE = [330, 220];
const RADIUS = 0.07;
const WAYS = [
  ["Path tracing", "paths from the eye that also ask the lamp", "power", []],
  ["One photon map", "sharp only with a huge number of photons", "photons", [50_000, RADIUS]],
  ["Progressive photon mapping", "a new map with a smaller circle in each round", "progressive", [50_000, RADIUS]],
];
const cm = (v) => `${(100 * v).toFixed(1)} cm`;

export function mount(root) {
  const cells = gallery(root, WAYS, SIZE);
  cells[0].canvas.parentElement.parentElement.className = "triple";
  const bar = controls(root);
  const time = bar.slider("Time for each picture", { min: -2, max: 6, value: 3, format: (v) => `${2 ** v} s` }, () => start());
  const turn = bar.slider("Place of the lamp", { min: 0, max: 350, step: 10, value: 50, format: (v) => `${v}°` }, () => start());
  iconButton(bar, "again", "Start again", () => start());

  function start() {
    cells.forEach(({ painter }, i) =>
      painter.start(["caustics", [(turn.value * Math.PI) / 180], WAYS[i][2], WAYS[i][3], ...SIZE], { seconds: 2 ** time.value }));
  }

  start();
  return {
    redraw: () => cells.forEach(({ view }) => (view.dirty = true)),
    frame() {
      cells.forEach((cell, i) => {
        if (!cell.tick()) return;
        const { rounds, numbers: [noise, radius], spent } = cell.painter;
        const about = [
          `${rounds} paths per pixel, noise ${percent(noise)}`,
          `1 map, circle ${cm(radius)}`,
          `${rounds} maps, circle ${cm(RADIUS)} → ${cm(radius)}`,
        ][i];
        cell.say(`${about}, ${(spent / 1000).toFixed(1)} s`);
      });
    },
  };
}
