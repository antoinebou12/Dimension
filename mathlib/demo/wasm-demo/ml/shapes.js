// The groups of points on the page about DBSCAN.

import { arc, blob, generator } from "./points.js";

/** Points spread evenly over a disc, like the seeds of a sunflower, but `loose` ones are less regular. */
function disc(random, [x, y], radius, count, loose = 0.45) {
  return Array.from({ length: count }, (_, i) => {
    const r = radius * Math.sqrt((i + 0.5) / count);
    const angle = 2.39996 * i;
    const shake = () => (loose * radius * (2 * random() - 1)) / Math.sqrt(count);
    return [x + r * Math.cos(angle) + shake(), y + r * Math.sin(angle) + shake()];
  });
}

export const SHAPES = {
  moons() {
    const random = generator(11);
    return [
      ...arc(random, [4.4, 3.1], 2.9, 0, 0.5, 34, 0.32), ...arc(random, [7.5, 4.6], 2.9, 0.5, 1, 34, 0.32),
      [1, 7], [11.2, 7], [1.1, 1.2], [6.2, 7.4], [11.3, 1.3],
    ];
  },
  ring() {
    const random = generator(5);
    return [...blob(random, [6, 4], 0.55, 26), ...arc(random, [6, 4], 3.1, 0, 1, 46, 0.3), [1.2, 1.4], [10.9, 6.8], [1.4, 6.9], [10.6, 1]];
  },
  round() {
    const random = generator(21);
    return [...disc(random, [2.7, 5.4], 1.35, 26), ...disc(random, [6.6, 2.4], 1.35, 26), ...disc(random, [9.4, 6], 1.35, 26)];
  },
  density() {
    const random = generator(8);
    return [...disc(random, [2.1, 5.9], 0.85, 34), ...disc(random, [4.1, 5.9], 0.85, 34), ...disc(random, [8.5, 3.4], 2.7, 34, 0.35)];
  },
};

export const DENSITY = "There are three groups, two dense ones and a thin one, but no radius finds all three. If it is large enough for the thin group, it also joins the dense ones.";
