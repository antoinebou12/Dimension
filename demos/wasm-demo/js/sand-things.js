// What stands in a box of sand or mud: its walls, a striped ball, a wheel and a boot.

import { solid } from "./solids.js";
import { boxShape, diskShape } from "./shapes.js";
import { add } from "./math.js";

/** Bars on the wheel, as in the code of the sand. */
const BARS = 12;
const WALL = 0.008;

/** The four walls of a box, in meters. */
export function tray(width, length, rim) {
  return [-1, 1].flatMap((side) => [
    { mesh: boxShape([width / 2 + WALL, rim / 2, WALL / 2]), place: [width / 2, rim / 2 - 0.002, length / 2 + (side * (length + WALL)) / 2] },
    { mesh: boxShape([WALL / 2, rim / 2, length / 2]), place: [width / 2 + (side * (width + WALL)) / 2, rim / 2 - 0.002, length / 2] },
  ]);
}

/** The same ball with light stripes, so that one sees it roll. */
export function striped({ points, triangles }) {
  const light = (corners) => {
    const [x, , z] = corners.reduce(add);
    return Math.floor((Math.atan2(z, x) / Math.PI + 1) * 3) % 2 === 1;
  };
  return solid(points, triangles, light);
}

/** A wheel around the z axis, with bars on its tire and an orange rim. */
export function wheelShape(wheel) {
  const steps = 8;
  const outline = Array.from({ length: BARS * steps }, (_, i) => {
    const turn = (2 * Math.PI * (i + 0.5)) / (BARS * steps);
    const radius = (i % steps < steps / 2 ? 1 : 0.94) * wheel.radius;
    return [radius * Math.sin(turn), -radius * Math.cos(turn)];
  });
  const round = (radius) => Array.from({ length: 40 }, (_, i) => [radius * Math.cos((i * Math.PI) / 20), radius * Math.sin((i * Math.PI) / 20)]);
  const parts = [
    diskShape(outline, wheel.width / 2),
    diskShape(round(0.62 * wheel.radius), wheel.width / 2 + 0.0012),
    diskShape(round(0.17 * wheel.radius), wheel.width / 2 + 0.004),
  ];
  const [points, triangles] = [[], []];
  for (const part of parts) {
    triangles.push(...part.triangles.map((v) => v + points.length));
    points.push(...part.points);
  }
  const rim = new Set(parts[1].points);
  return solid(points, triangles, (corners) => rim.has(corners[0]));
}

/**
 * A rubber boot with its toes along the x axis and its sole at the height 0. `half` gives half of the width
 * for places from -0.5 to 0.5, for a boot that is one wide.
 */
export function bootShape(half, length, width, height) {
  const count = 44;
  // Around the sole from the toes to the heel and back.
  const outline = Array.from({ length: count }, (_, i) => {
    const turn = (2 * Math.PI * i) / count;
    const along = 0.499 * Math.cos(turn);
    return [along, Math.sign(Math.sin(turn)) * half(along)];
  });
  // Height, how much of the sole is left there, how far the toes go back, and how round it is.
  const levels = [
    [0, 0.97, 0, 0], [0.004, 1, 0, 0], [0.05, 1, 0, 0], [0.056, 0.9, 0, 0], [0.14, 0.93, 0.02, 0], [0.22, 0.88, 0.09, 0.1],
    [0.29, 0.8, 0.22, 0.25], [0.36, 0.76, 0.4, 0.5], [0.44, 0.75, 0.52, 0.8], [0.56, 0.75, 0.56, 1], [0.8, 0.82, 0.56, 1],
    [0.965, 0.87, 0.56, 1], [0.97, 0.93, 0.56, 1], [1, 0.93, 0.56, 1], [1, 0.8, 0.56, 1], [0.75, 0.74, 0.56, 1],
  ];
  const points = [];
  for (const [up, keep, back, round] of levels) {
    outline.forEach(([along, across], i) => {
      const turn = (2 * Math.PI * i) / count;
      const heel = -0.5;
      const x = heel + 0.03 * (1 - keep) + (along - heel) * (1 - back) * (0.94 + 0.06 * keep);
      const radius = 0.5 * (1 - back);
      const circle = [heel + 0.02 + radius + radius * Math.cos(turn), 0.44 * Math.sin(turn)];
      const at = [x + (circle[0] - x) * round, (across + (circle[1] - across) * round) * keep];
      points.push([at[0] * length, up * height, at[1] * width]);
    });
  }
  const triangles = [];
  for (let k = 0; k + 1 < levels.length; k++) {
    for (let i = 0; i < count; i++) {
      const [a, b] = [k * count + i, k * count + ((i + 1) % count)];
      triangles.push(a, a + count, b, b, a + count, b + count);
    }
  }
  const close = (ring, up) => {
    const middle = points.length;
    points.push([ring ? -0.27 * length : 0, up * height, 0]);
    for (let i = 0; i < count; i++) {
      const [a, b] = [ring * count + i, ring * count + ((i + 1) % count)];
      triangles.push(...(ring ? [a, middle, b] : [a, b, middle]));
    }
  };
  close(0, 0);
  close(levels.length - 1, 0.75);
  // The sole, the edge on top and the inside get the second color.
  const [low, high] = [0.053 * height, 0.967 * height];
  const inside = new Set(points.slice((levels.length - 2) * count));
  return solid(points, triangles, (corners) => {
    const middle = corners.reduce((sum, p) => sum + p[1], 0) / 3;
    return middle < low || middle > high || corners.every((p) => inside.has(p));
  });
}
