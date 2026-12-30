// An SVM with a straight border: the widest street between two groups.

import { blob } from "./points.js";
import { street } from "./street.js";

const EXAMPLES = {
  apart: { name: "Apart", price: 1, make: (r) => [blob(r, [3.5, 5], [0.85, 0.85], 16), blob(r, [8.3, 3.2], [0.85, 0.85], 16)] },
  odd: { name: "One odd point", price: 100, make: (r) => [[...blob(r, [3.3, 5], [0.8, 0.8], 16), [6.2, 3.7]], blob(r, [8.4, 3], [0.8, 0.8], 16)] },
  overlap: { name: "Overlap", price: 1, make: (r) => [blob(r, [4.6, 4.5], [1.2, 1.2], 22), blob(r, [7.4, 3.5], [1.2, 1.2], 22)] },
};

const VERDICTS = {
  apart: () => "Drag one that is far from the street, and then one at its edge.",
  odd: ({ price }) => (price > 0.5 ? "One odd point makes the street narrow. Lower the price C, and the street ignores it." : "At this price, it is cheaper to leave the odd point in the street or on the wrong side than to have a narrow street."),
  overlap: () => "No line can separate these groups, so some points stay in the street or on the wrong side, and each one costs something.",
};

export const mount = (root, lib) => street(root, lib, {
  examples: EXAMPLES,
  label: "Two groups of points with the widest street between them",
  verdict: (now) => VERDICTS[now.example](now),
});
