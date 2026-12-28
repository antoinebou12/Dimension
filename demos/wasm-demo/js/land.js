// Colors for heights from 0 to 1: a map with water, sand, grass, rock and snow, and some materials.

import { rgb } from "./view.js";

const LAND = [[0, "#1d4d7c"], [0.36, "#4a90bf"], [0.41, "#dcc98f"], [0.47, "#7fa857"], [0.6, "#4a7a45"], [0.72, "#8c8279"], [0.84, "#b9b4ae"], [0.92, "#ffffff"], [1, "#ffffff"]];

/** Red, green and blue for a height from 0 to 1, from colors at some heights. */
function colorsAt(stops) {
  const table = Array.from({ length: 256 }, (_, i) => {
    const t = i / 255;
    const k = Math.max(1, stops.findIndex(([end]) => t <= end));
    const [[a, from], [b, to]] = [stops[k - 1], stops[k]];
    const [x, y] = [rgb(from), rgb(to)];
    return x.map((v, c) => Math.round(v + ((y[c] - v) * (t - a)) / (b - a)));
  });
  return (height) => table[Math.max(0, Math.min(255, Math.round(255 * height)))];
}

export const landColor = colorsAt(LAND);

/** Names and colors to choose from. */
export const PALETTES = {
  land: ["Land", landColor],
  gray: ["Gray", colorsAt([[0, "#000000"], [1, "#ffffff"]])],
  sky: ["Sky", colorsAt([[0, "#2f6fb3"], [0.18, "#7fb0dc"], [0.5, "#ffffff"], [1, "#ffffff"]])],
  stone: ["Stone", colorsAt([[0, "#3b4650"], [0.25, "#a9adad"], [0.6, "#ece8df"], [1, "#fbf9f4"]])],
  wood: ["Wood", colorsAt([[0, "#6b3f1d"], [0.5, "#b97f45"], [1, "#e2b277"]])],
};
