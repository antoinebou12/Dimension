// Networks of people in groups, and how to draw them.

import { colors, fade } from "./view.js";
import { groups, letters } from "./flat.js";
import { groupColors } from "./clusters.js";

/** Splits the list of all moves into one list of groups for each. */
export const movesOf = (net, people, sharpness) => groups(net.moves(sharpness), people);

/** Counts how many members each group has. */
export function sizes(groupOf) {
  const count = new Map();
  for (const group of groupOf) count.set(group, (count.get(group) ?? 0) + 1);
  return count;
}

/**
 * A color for each group. Groups on the way get the color of the last group in which most of their
 * members end, so that colors do not jump. People who are alone have none.
 */
export function paintGroups(groupOf, last) {
  const palette = groupColors();
  const order = [...sizes(last).entries()].sort((a, b) => b[1] - a[1]).map(([group]) => group);
  const votes = new Map();
  groupOf.forEach((group, i) => {
    const vote = votes.get(group) ?? votes.set(group, new Map()).get(group);
    vote.set(last[i], (vote.get(last[i]) ?? 0) + 1);
  });
  const count = sizes(groupOf);
  const result = new Map();
  for (const [group, vote] of votes) {
    if (count.get(group) < 2) continue;
    const [winner] = [...vote.entries()].sort((a, b) => b[1] - a[1])[0];
    result.set(group, palette[order.indexOf(winner) % palette.length]);
  }
  return result;
}

/** Puts the places of a layout into a view. */
export function fit(flat, view, margin = 22) {
  const spots = groups(flat, 2);
  const range = (axis) => {
    const all = spots.map((spot) => spot[axis]);
    return [Math.min(...all), Math.max(...all)];
  };
  const [[x0, x1], [y0, y1]] = [range(0), range(1)];
  const [sx, sy] = [(view.width - 2 * margin) / (x1 - x0 || 1), (view.height - 2 * margin) / (y1 - y0 || 1)];
  // A little stretching uses the space better, but too much looks wrong.
  const [kx, ky] = [Math.min(sx, 1.5 * sy), Math.min(sy, 1.5 * sx)];
  return spots.map(([x, y]) => [view.width / 2 + (x - (x0 + x1) / 2) * kx, view.height / 2 + (y - (y0 + y1) / 2) * ky]);
}

export function drawFriends(c, spots, links, groupOf, paint, names, radius = 11) {
  for (const same of [false, true]) {
    c.lineWidth = same ? 2 : 1;
    for (const [a, b] of links) {
      const inside = groupOf[a] === groupOf[b];
      if (inside !== same) continue;
      c.beginPath();
      c.moveTo(...spots[a]);
      c.lineTo(...spots[b]);
      c.strokeStyle = inside ? paint.get(groupOf[a]) : fade(colors.ink, 0.2);
      c.stroke();
    }
  }
  spots.forEach(([x, y], i) => {
    const color = paint.get(groupOf[i]);
    c.beginPath();
    c.arc(x, y, radius, 0, 7);
    c.fillStyle = color ?? colors.shape;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 1.5;
    c.stroke();
    letters(c, names[i], x, y, { color: color ? "#ffffff" : colors.ink, size: Math.min(11, radius) });
  });
}
