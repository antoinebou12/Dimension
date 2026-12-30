// What both pictures about home routers share: computers with an address, letters that travel between
// them and get another sender on the way, and the table of a router.

import { colors, fade } from "./view.js";
import { box, cross, disc, groups, segment, write } from "./networks.js";
import { h } from "./ui.js";

/** The four kinds of routers, from the most open to the strictest. */
export const KINDS = [["full", "Full cone"], ["address", "Restricted"], ["port", "Port restricted"], ["symmetric", "Symmetric"]];

export const addressOf = (endpoint) => endpoint.split(":")[0];
export const portOf = (endpoint) => endpoint.split(":")[1];

/** A box that hides the lines behind it. */
function body(c, x, y, w, height, color, radius) {
  box(c, x, y, w, height, { fill: colors.stage, radius });
  box(c, x, y, w, height, { fill: fade(color, 0.16), stroke: color, width: 2, radius });
}

const ICONS = {
  laptop(c, x, y, color) {
    body(c, x - 15, y - 15, 30, 21, color, 3);
    segment(c, x - 20, y + 11, x + 20, y + 11, color, 4);
  },
  phone(c, x, y, color) {
    body(c, x - 10, y - 17, 20, 33, color, 4);
    segment(c, x - 3, y + 11, x + 3, y + 11, color, 2);
  },
  server(c, x, y, color) {
    for (const top of [-16, -4, 8]) {
      body(c, x - 17, y + top, 34, 9, color, 2.5);
      disc(c, x + 11, y + top + 4.5, 1.7, color);
    }
  },
  router(c, x, y, color) {
    segment(c, x - 12, y - 17, x - 12, y, color, 2.5);
    segment(c, x + 12, y - 17, x + 12, y, color, 2.5);
    body(c, x - 23, y - 3, 46, 17, color, 4);
    for (const dx of [-13, -5, 3]) disc(c, x + dx, y + 5.5, 1.9, color);
  },
};

/** A computer or a router with its name and its address below. */
export function drawPlace(c, { x, y, icon, name, address, color = colors.muted, small = false }) {
  ICONS[icon](c, x, y, color);
  write(c, name, x, y + 29, { size: small ? 12 : 13, halo: true });
  if (address) write(c, address, x, y + 44, { size: small ? 10.5 : 11.5, weight: 400, color: colors["ink-2"], halo: true });
}

/** The part of the picture that is behind a router. */
export function drawHome(c, [x, y, w, height], text, low = false) {
  box(c, x, y, w, height, { fill: fade(colors.shape, 0.14), stroke: colors.line, width: 1.5, radius: 10 });
  write(c, text, x + 10, low ? y + height - 10 : y + 14, { size: 11.5, align: "left", weight: 400, color: colors["ink-2"] });
}

/** The way between places, as a line. */
export function drawWay(c, points, color = colors.line, width = 2, dash = []) {
  for (let i = 1; i < points.length; i++) segment(c, ...points[i - 1], ...points[i], color, width, dash);
}

/** The point after a part from 0 to 1 of the way, and the number of the piece that it is on. */
export function along(points, part) {
  const lengths = points.slice(1).map(([x, y], i) => Math.hypot(x - points[i][0], y - points[i][1]));
  let rest = part * lengths.reduce((sum, length) => sum + length, 0);
  for (let i = 0; i < lengths.length; i++) {
    if (rest <= lengths[i] || i === lengths.length - 1) {
      const t = Math.min(1, rest / (lengths[i] || 1));
      const [a, b] = [points[i], points[i + 1]];
      return [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), i];
    }
    rest -= lengths[i];
  }
  return [...points[0], 0];
}

/** The part of the way where a point of it is reached. */
export function partAt(points, index) {
  const length = (list) => list.slice(1).reduce((sum, [x, y], i) => sum + Math.hypot(x - list[i][0], y - list[i][1]), 0);
  return length(points.slice(0, index + 1)) / (length(points) || 1);
}

/** The parts of the way where a letter starts and ends, so that it does not cover the pictures there. */
export function ends(points, small) {
  const all = points.slice(1).reduce((sum, [x, y], i) => sum + Math.hypot(x - points[i][0], y - points[i][1]), 0);
  const free = ([x, y], [u, v]) => {
    const length = Math.hypot(u - x, v - y);
    const [dx, dy] = [Math.abs(u - x) / length, (v - y) / length];
    // Names and addresses stand below the pictures, so a letter from there needs more room.
    const gap = Math.min((small ? 73 : 89) / dx, 21 / Math.abs(dy)) + (dy > 0.5 ? 62 : 26);
    return Math.min(0.5 * length, gap) / all;
  };
  return [free(points[0], points[1]), 1 - free(points.at(-1), points.at(-2))];
}

/** A letter with its sender and its destination. `fresh` marks a line that a router has rewritten. */
export function drawLetter(c, view, x, y, { from, to, fresh, small }) {
  const w = small ? 146 : 178;
  const size = small ? 10.5 : 12;
  const left = Math.max(3, Math.min(view.width - w - 3, x - w / 2));
  const top = Math.max(3, y - 21);
  box(c, left, top, w, 42, { fill: colors.stage, stroke: colors.s1, width: 2, radius: 6 });
  for (const [i, name, value] of [[0, "from", from], [1, "to", to]]) {
    const middle = top + 13 + 17 * i;
    if (fresh === name) box(c, left + 3, middle - 8, w - 6, 16, { fill: fade(colors.s2, 0.25), radius: 4 });
    write(c, name, left + 8, middle, { size: size - 1, align: "left", weight: 400, color: colors["ink-2"] });
    write(c, value, left + (small ? 34 : 40), middle, { size, align: "left" });
  }
}

/** A letter that a router has thrown away. */
export function drawRefusal(c, x, y, text) {
  cross(c, x, y, 11, colors.bad, 4);
  write(c, text, x, y - 25, { size: 12.5, color: colors.bad, halo: true });
}

/** The table of a router in HTML. `update(lines, port, kind)` marks the line with this port. */
export function routerTable(root) {
  const body = h("tbody");
  root.append(h("div", { class: "wide-scroll" }, h("table", { class: "rows" },
    h("thead", {}, h("tr", {}, h("th", {}, "Inside"), h("th", {}, "Public port"), h("th", {}, "Who may come in"))),
    body)));
  return (texts, port, kind) => {
    const lines = groups(texts, 3).map(([inside, outside, contacted]) => {
      const list = contacted.split(" ");
      const allowed = kind === "full" ? ["everybody"] : kind === "address" ? [...new Set(list.map(addressOf))] : list;
      const cells = [h("td", { class: "mono" }, inside), h("td", { class: "mono" }, outside), h("td", { class: "mono" }, ...allowed.flatMap((text, i) => (i ? [h("br"), text] : [text])))];
      return h("tr", { "aria-current": outside === port ? "true" : null }, ...cells);
    });
    body.replaceChildren(...(lines.length ? lines : [h("tr", {}, h("td", { colspan: 3 }, "Still empty"))]));
  };
}
