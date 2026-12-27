// Points of `MethodLab`, which lives in a plane.

/** Splits a flat array of pairs into points for a `View`. */
export const vectors2 = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);
