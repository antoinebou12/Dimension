// Colors for heights from 0 to 1, as on a map: water, sand, grass, rock and snow.

import { rgb } from "./view.js";

const STOPS = [[0, "#1d4d7c"], [0.36, "#4a90bf"], [0.41, "#dcc98f"], [0.47, "#7fa857"], [0.6, "#4a7a45"], [0.72, "#8c8279"], [0.84, "#b9b4ae"], [0.92, "#ffffff"], [1, "#ffffff"]];

const table = Array.from({ length: 256 }, (_, i) => {
  const t = i / 255;
  const k = Math.max(1, STOPS.findIndex(([end]) => t <= end));
  const [[a, from], [b, to]] = [STOPS[k - 1], STOPS[k]];
  const [x, y] = [rgb(from), rgb(to)];
  return x.map((v, c) => Math.round(v + ((y[c] - v) * (t - a)) / (b - a)));
});

/** Red, green and blue for a height from 0 to 1. */
export const landColor = (height) => table[Math.max(0, Math.min(255, Math.round(255 * height)))];
