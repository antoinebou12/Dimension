// Searches that may walk in any direction, on a map of squares: their names, and how to draw them.

import { colors, fade, mix } from "./view.js";
import { groups } from "./flat.js";

export const METHODS = [["grid", "A* on the grid"], ["theta", "Theta*"], ["zeta", "Zeta*: one ellipse"], ["nested", "Nested ellipses"]];

/** Runs one search, and returns all that the pictures need. */
export function findWay(map, start, goal, method) {
  map.search(Int32Array.from(start), Int32Array.from(goal), method);
  return {
    method, start, goal,
    size: [map.width, map.height],
    walls: map.walls(),
    steps: groups(map.steps(), 5).map(([look, x, y, a, b]) => (look ? { at: [x, y], from: [a, b] } : { at: [x, y], look: a })),
    way: groups(map.way(), 2),
    length: map.length,
    reads: map.reads,
  };
}

/** The ellipse of a look. Zeta* has the start in one focus, and nested ellipses have the corner. */
export function ellipse({ method, start, goal }, { at, look }) {
  const from = method === "zeta" ? start : at;
  const [dx, dy] = [goal[0] - from[0], goal[1] - from[1]];
  const half = look / 2;
  const short = Math.sqrt(Math.max(0, half * half - (dx * dx + dy * dy) / 4));
  return { center: [(from[0] + goal[0]) / 2, (from[1] + goal[1]) / 2], half: [half, short], angle: Math.atan2(dy, dx) };
}

/** Draws a map and the first `shown` steps of a search into a rectangle of a canvas. */
export function drawWay(c, { x, y, side }, search, { shown = search.steps.length, ellipses = true } = {}) {
  const [width, height] = search.size;
  const at = ([a, b]) => [x + a * side, y + b * side];
  const steps = search.steps.slice(0, shown);
  const done = shown >= search.steps.length;
  c.save();
  c.beginPath();
  c.rect(x, y, side * width, side * height);
  c.clip();
  c.fillStyle = mix(colors.stage, colors.shape, 0.18);
  c.fill();
  if (side > 8) {
    c.beginPath();
    for (let i = 1; i < width; i++) c.rect(x + i * side, y, 0, side * height);
    for (let i = 1; i < height; i++) c.rect(x, y + i * side, side * width, 0);
    c.strokeStyle = fade(colors.ink, 0.07);
    c.lineWidth = 1;
    c.stroke();
  }
  if (ellipses && (search.method === "zeta" || search.method === "nested")) {
    // A later ellipse around the same corners contains the earlier ones.
    const looks = new Map();
    for (const step of steps) if (step.look) looks.set(search.method === "zeta" ? "" : String(step.at), step);
    const last = steps.findLast((step) => step.look);
    // Hundreds of ellipses on top of each other must stay as clear as a few.
    const [pale, rim] = [Math.min(0.12, 1.5 / looks.size), Math.min(0.45, 8 / looks.size)];
    for (const step of looks.values()) {
      const { center, half, angle } = ellipse(search, step);
      c.beginPath();
      c.ellipse(...at(center), half[0] * side, Math.max(0.5, half[1] * side), angle, 0, 7);
      c.fillStyle = fade(colors.s3, search.method === "zeta" ? 0.2 : pale);
      c.fill();
      c.strokeStyle = fade(colors.s3, step === last && !done ? 1 : rim);
      c.lineWidth = step === last && !done ? 2.5 : 1.2;
      c.stroke();
    }
  }
  c.fillStyle = colors.ink;
  search.walls.forEach((wall, i) => {
    if (wall) c.fillRect(x + (i % width) * side - 0.3, y + Math.floor(i / width) * side - 0.3, side + 0.6, side + 0.6);
  });
  c.beginPath();
  for (const step of steps) {
    if (step.look) continue;
    c.moveTo(...at(step.from));
    c.lineTo(...at(step.at));
  }
  c.strokeStyle = fade(colors.s1, 0.6);
  c.lineWidth = 1.3;
  c.stroke();
  const many = steps.length > 250;
  for (const step of steps) {
    if (step.look) continue;
    c.beginPath();
    c.arc(...at(step.at), many ? Math.max(1.2, 0.13 * side) : Math.max(2, 0.2 * side), 0, 7);
    c.fillStyle = colors.s1;
    c.fill();
  }
  if (done && search.way.length) {
    c.beginPath();
    search.way.forEach((spot, i) => (i ? c.lineTo(...at(spot)) : c.moveTo(...at(spot))));
    c.lineJoin = c.lineCap = "round";
    c.strokeStyle = colors.stage;
    c.lineWidth = Math.max(4, 0.4 * side);
    c.stroke();
    c.strokeStyle = colors.s2;
    c.lineWidth = Math.max(2.5, 0.22 * side);
    c.stroke();
  }
  c.restore();
  const now = steps.at(-1);
  if (now && !done) {
    c.beginPath();
    c.arc(...at(now.at), Math.max(5, 0.4 * side), 0, 7);
    c.strokeStyle = colors.ink;
    c.lineWidth = 2;
    c.stroke();
  }
  for (const [spot, color] of [[search.start, colors.good], [search.goal, colors.bad]]) {
    c.beginPath();
    c.arc(...at(spot), Math.max(4, 0.42 * side), 0, 7);
    c.fillStyle = color;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();
  }
  c.strokeStyle = fade(colors.ink, 0.3);
  c.lineWidth = 1;
  c.strokeRect(x, y, side * width, side * height);
}

/** The largest rectangle for a map in the middle of a view. */
export function fitMap(view, [width, height], margin = 8) {
  const side = Math.min((view.width - 2 * margin) / width, (view.height - 2 * margin) / height);
  return { side, x: (view.width - side * width) / 2, y: (view.height - side * height) / 2 };
}
