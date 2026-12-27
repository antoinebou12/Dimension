// How to draw the made-up country of the pages about road maps.

import { colors, fade } from "./view.js";
import { groups } from "./flat.js";

/** Places and roads as arrays, and the pixels of each place in a view. */
export class Country {
  constructor(map) {
    this.places = groups(map.places(), 2);
    this.roads = groups(map.roads(), 3);
  }

  /** Where each place is on the screen. */
  spots(view, margin = 10) {
    const { side, left, top } = this.frame(view, margin);
    return this.places.map(([x, y]) => [left + x * side, top + y * side]);
  }

  /** Pixels for a length of 1, and the left upper corner. The country is 2 wide and 1 high. */
  frame(view, margin = 10) {
    const side = Math.min((view.width - 2 * margin) / 2, view.height - 2 * margin);
    return { side, left: view.width / 2 - side, top: (view.height - side) / 2 };
  }
}

export function road(c, a, b, color, width, dash = []) {
  c.beginPath();
  c.moveTo(...a);
  c.lineTo(...b);
  c.setLineDash(dash);
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineCap = "round";
  c.stroke();
  c.setLineDash([]);
}

/** All roads, with thick lines for highways. */
export function drawRoads(c, { roads }, spots) {
  for (const [a, b, fast] of roads) if (!fast) road(c, spots[a], spots[b], fade(colors.ink, 0.22), 1);
  for (const [a, b, fast] of roads) if (fast) road(c, spots[a], spots[b], fade(colors.ink, 0.32), 9);
}

/** A way. It is thinner than a highway, so that you see where it uses one. */
export function drawTrip(c, path, spots) {
  c.beginPath();
  path.forEach((place, i) => (i ? c.lineTo(...spots[place]) : c.moveTo(...spots[place])));
  c.lineJoin = c.lineCap = "round";
  c.strokeStyle = colors.s2;
  c.lineWidth = 4;
  c.stroke();
}

export function spot(c, [x, y], radius, fill, ring = colors.stage) {
  c.beginPath();
  c.arc(x, y, radius, 0, 7);
  c.fillStyle = fill;
  c.fill();
  if (ring) {
    c.strokeStyle = ring;
    c.lineWidth = 2;
    c.stroke();
  }
}
