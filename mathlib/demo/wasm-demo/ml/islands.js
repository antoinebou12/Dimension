// The number of points in a circle as the height of a landscape, with water up to the number that
// DBSCAN asks for. Each piece of land has the color of its group.

import { colors, mix, rgb } from "../../demos/js/view.js";
import { blockShape } from "../../demos/js/ground.js";
import { skin } from "../../demos/js/surface.js";
import { groupColor } from "./points.js";

const GROUPS = 8;
/** Colors for each group in the table of 256: the sea next to it, and its land from low to high. */
const SHADES = 28;
/** The sea is this deep, so that one can guess what is below. */
const DEPTH = 0.035;

/** The water stands between two whole numbers: a place with exactly `needed` points is dry. */
const line = (needed) => needed - 0.5;

/** Land of a group that is not in `found` has no color yet. */
export function islandPalette(found) {
  const out = new Uint8Array(768);
  const sea = [mix(colors.stage, colors.shape, 0.85), mix(colors.stage, colors.shape, 0.38)];
  for (let group = 0; group <= GROUPS; group++) {
    const color = group && found.has(group - 1) ? groupColor(group - 1) : colors.muted;
    for (let k = 0; k < SHADES; k++) {
      const t = k / (SHADES - 1);
      const shade = t < 0.45 ? mix(...sea, t / 0.45) : mix(mix(colors.stage, color, 0.42), color, Math.min(1, (t - 0.45) / 0.45));
      out.set(rgb(shade), 3 * (group * SHADES + k));
    }
  }
  return out;
}

/**
 * `counts` has the number of points for each corner of a grid, row by row from the top, and `most` is
 * the number at the top of the picture. `groupAt(x, y)` is the group of the land there, or -1.
 */
export function islandShape(area, columns, rows, counts, { needed, most, groupAt }) {
  const level = line(needed);
  const heights = Float32Array.from(counts, (n) => (n >= level ? n / most : level / most - DEPTH * (1 - n / level)));
  const shape = blockShape(area, columns, rows, heights);
  const { places, triangles, tops } = shape;
  const groups = Int32Array.from({ length: tops }, (_, i) => (groupAt(places[3 * i], places[3 * i + 1]) % GROUPS) + 1);
  const shade = (i, group) => {
    const t = counts[i] >= level ? 0.5 + (0.5 * (counts[i] - level)) / Math.max(1, most - level) : (0.4 * counts[i]) / level;
    return (group * SHADES + 0.5 + (SHADES - 1) * Math.min(1, t)) / 256;
  };
  const values = Array.from({ length: places.length / 3 }, (_, i) => (i < tops ? shade(i, groups[i]) : 1));

  // Colors of two groups must not mix where they meet. There, triangles get corners of their own.
  const from = Array.from({ length: values.length }, (_, i) => i);
  const own = new Map();
  const corners = Uint32Array.from(triangles, (i, k) => {
    const group = groups[triangles[k - (k % 3)]];
    if (i >= tops || groups[i] === group) return i;
    const key = i * (GROUPS + 1) + group;
    if (!own.has(key)) {
      own.set(key, from.length);
      from.push(i);
      values.push(shade(i, group));
    }
    return own.get(key);
  });
  let known = {};
  return Object.assign(shape, {
    values: Float32Array.from(values),
    /** The mesh for hills that are `rise` high, with y up. */
    skin(rise) {
      if (known.rise !== rise) {
        const positions = Float32Array.from(from.flatMap((i) => [places[3 * i], places[3 * i + 2] * rise, -places[3 * i + 1]]));
        known = { rise, mesh: skin({ positions, indices: corners }) };
      }
      return known.mesh;
    },
  });
}
