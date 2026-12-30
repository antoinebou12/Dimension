// An SVM with a curved border: the sum of a bump for each support vector.

import { arc, blob } from "./points.js";
import { street } from "./street.js";

const EXAMPLES = {
  ring: { name: "Ring", price: 10, width: 1.26, make: (r) => [blob(r, [6, 4], [0.7, 0.7], 20), arc(r, [6, 4], 3, 0, 1, 32, 0.35)] },
  moons: { name: "Two moons", price: 10, width: 1.26, make: (r) => [arc(r, [4.6, 3.2], 2.5, 0, 0.5, 24, 0.35), arc(r, [7.4, 4.8], 2.5, 0.5, 1, 24, 0.35)] },
  board: { name: "Chessboard", price: 10, width: 1.26,
    make: (r) => [[...blob(r, [3.6, 5.8], [0.6, 0.5], 12), ...blob(r, [8.4, 2.2], [0.6, 0.5], 12)], [...blob(r, [8.4, 5.8], [0.6, 0.5], 12), ...blob(r, [3.6, 2.2], [0.6, 0.5], 12)]] },
  mixed: { name: "Overlap", price: 1, width: 1.58, make: (r) => [blob(r, [4.6, 4.5], [1.3, 1.3], 24), blob(r, [7.4, 3.5], [1.3, 1.3], 24)] },
};

function verdict({ width }) {
  if (width < 0.45) return "But the bumps are so narrow that the border wraps around single points. It has learned them by heart.";
  if (width > 3) return "The bumps are so wide that the border is almost straight.";
  return "The thick line is the border at zero, and the thin ones are at 1 and −1.";
}

export const mount = (root, lib) => street(root, lib, {
  examples: EXAMPLES,
  bump: true,
  solid: true,
  label: "Points of two groups on a landscape. The border between them is where the landscape is at zero",
  verdict,
});
