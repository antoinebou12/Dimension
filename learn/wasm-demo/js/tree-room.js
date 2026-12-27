// Rooms with obstacles for the pages about trees that grow, and how to draw them.

import { colors, fade, mix } from "./view.js";

export const ROOM = [12, 7];
/** How far a branch reaches in one try. */
export const REACH = 0.6;
export const RULES = [["random", "RRT"], ["better", "RRT*"], ["ellipse", "RRT* in an ellipse"], ["tight", "Ellipse, pulled tight"]];

/** Name, start and goal, and obstacles: 0, center, radius, 0 or 1 and two corners. */
export const ROOMS = {
  furniture: ["Furniture", [1, 3.5, 11, 3.5], [[0, 4, 2.2, 1, 0], [0, 6.2, 4.6, 1.15, 0], [1, 8, 1.4, 9, 3.9], [0, 9.3, 5.6, 0.6, 0], [1, 2.3, 4.4, 3.4, 6]]],
  door: ["A small door", [1.5, 3.5, 10.5, 3.5], [[1, 5.6, 0, 6.4, 4.7], [1, 5.6, 5.3, 6.4, 7]]],
  wall: ["A long wall", [1.5, 3.5, 10.5, 3.5], [[1, 5.6, 1, 6.4, 7]]],
  free: ["Nothing in the way", [1.5, 3.5, 10.5, 3.5], []],
};

export const grow = (InformedTree, ends, obstacles, rule, seed) =>
  new InformedTree(Float64Array.from(ROOM), Float64Array.from(ends), Float64Array.from(obstacles.flat()), REACH, rule, seed);

/** Draws a tree into a view with (0, 0) at the left lower corner of the room. */
export function drawTree(view, tree, obstacles) {
  const c = view.context;
  const at = (x, y) => view.project([x, y, 0]).slice(0, 2);
  const k = view.scale;
  view.clear();
  const [left, top] = at(0, ROOM[1]);
  c.save();
  c.beginPath();
  c.rect(left, top, k * ROOM[0], k * ROOM[1]);
  c.fillStyle = mix(colors.stage, colors.shape, 0.18);
  c.fill();
  c.clip();
  const ellipse = tree.ellipse();
  if (ellipse.length) {
    const [x, y, a, b, angle] = ellipse;
    c.beginPath();
    c.ellipse(...at(x, y), a * k, Math.max(0.5, b * k), -angle, 0, 7);
    c.fillStyle = fade(colors.s3, 0.18);
    c.fill();
    c.strokeStyle = colors.s3;
    c.lineWidth = 1.8;
    c.stroke();
  }
  const [points, parents, way] = [tree.points(), tree.parents(), tree.way()];
  c.beginPath();
  parents.forEach((parent, i) => {
    if (parent < 0) return;
    c.moveTo(...at(points[2 * parent], points[2 * parent + 1]));
    c.lineTo(...at(points[2 * i], points[2 * i + 1]));
  });
  c.strokeStyle = fade(colors.s1, 0.75);
  c.lineWidth = 1;
  c.stroke();
  c.fillStyle = colors.ink;
  for (const [kind, a, b, d, e] of obstacles) {
    c.beginPath();
    if (kind === 0) c.arc(...at(a, b), d * k, 0, 7);
    else c.rect(...at(a, e), (d - a) * k, (e - b) * k);
    c.fill();
  }
  if (way.length) {
    c.beginPath();
    for (let i = 0; i < way.length; i += 2) c.lineTo(...at(way[i], way[i + 1]));
    c.lineJoin = c.lineCap = "round";
    c.strokeStyle = colors.stage;
    c.lineWidth = 6;
    c.stroke();
    c.strokeStyle = colors.s2;
    c.lineWidth = 3.5;
    c.stroke();
  }
  c.restore();
  [colors.good, colors.bad].forEach((color, i) => {
    c.beginPath();
    c.arc(...at(points[2 * i], points[2 * i + 1]), 8, 0, 7);
    c.fillStyle = color;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();
  });
  c.strokeStyle = fade(colors.ink, 0.3);
  c.lineWidth = 1;
  c.strokeRect(left, top, k * ROOM[0], k * ROOM[1]);
}
