// Points for the pages about learning, and what their pictures share. The random numbers come from a
// fixed row, so every visit shows the same points.

import { colors } from "../../demos/js/view.js";

/** All flat examples lie in an area of 12 × 8. */
export const AREA = { target: [6, 4, 0], fit: [6.15, 4.15] };

export function generator(seed) {
  let state = seed;
  return () => (state = (state * 16807) % 2147483647) / 2147483647;
}

/** `count` points around a center. `spread` is about the standard deviation in each direction. */
export function blob(random, center, spread, count) {
  const bell = () => 2 * (random() + random() + random() - 1.5);
  return Array.from({ length: count }, () => center.map((c, i) => c + bell() * (spread[i] ?? spread)));
}

/** `count` points along a part of a ring, from one turn to another, up to `wide` away from it. */
export function arc(random, [x, y], radius, from, to, count, wide = 0.25) {
  return Array.from({ length: count }, (_, i) => {
    const angle = 2 * Math.PI * (from + ((to - from) * (i + 0.6 * random())) / count);
    const r = radius + wide * (2 * random() - 1);
    return [x + r * Math.cos(angle), y + r * Math.sin(angle)];
  });
}

export const flat = (points) => Float64Array.from(points.flat());

/** Keeps a place inside of the area. */
export const inside = ([x, y]) => [Math.max(0.05, Math.min(11.95, x)), Math.max(0.05, Math.min(7.95, y))];

/** Colors for up to eight groups. More groups start again from the first one. */
export function groupColor(i) {
  const css = getComputedStyle(document.documentElement);
  const more = (name) => css.getPropertyValue(name).trim();
  const all = [colors.s1, colors.s2, colors.s3, more("--g4"), more("--g5"), more("--g6"), more("--g7"), more("--g8")];
  return all[i % all.length];
}

/** A finger on something that moves keeps the page still. Elsewhere it scrolls. */
export function holdStill(view) {
  view.canvas.addEventListener("touchstart", (e) => view.busy && e.preventDefault(), { passive: false });
}
