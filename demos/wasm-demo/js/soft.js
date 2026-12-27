// What the soft-body pages share.

import { digits } from "./ui.js";
import { add, scale, sub } from "./math.js";

export const SOFT_SOLVERS = [
  { id: "vbd", name: "VBD", color: "s1" },
  { id: "xpbd", name: "XPBD", color: "s2" },
  { id: "neural", name: "NeDO", color: "s3" },
];
export const POSES = [["bend", "Bent"], ["twist", "Twisted"], ["stretch", "Stretched"], ["squash", "Squashed"], ["noise", "Crumpled"]];
export const STIFFNESS = [2e3, 5e3, 1e4, 3e4, 1e5, 3e5, 1e6];

export function stiffnessSlider(bar, onChange) {
  return bar.slider("Stiffness", { min: 0, max: STIFFNESS.length - 1, value: 3, format: (i) => `${digits(STIFFNESS[i] / 1000)} kPa` }, onChange);
}

/** One step lasts 1/60 s, so the real movement is hard to see. */
export function enlargeSlider(bar, onChange) {
  return bar.slider("Draw the movement", { min: 1, max: 20, value: 8, format: (v) => (v === 1 ? "as it is" : `${v} times larger`) }, onChange);
}

/** Moves `points` away from `start` by `times` the real movement. */
export const enlarge = (start, points, times) => points.map((p, i) => add(start[i], scale(sub(p, start[i]), times)));
