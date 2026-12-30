// The tree of all ids of a Kademlia network: the first bit says left or right, then the second one,
// and so on. The peers are the leaves, from the smallest id to the largest.

import { colors, fade } from "./view.js";
import { box, cross, disc, segment, write } from "./networks.js";
import { h } from "./ui.js";

export const binary = (id, bits) => id.toString(2).padStart(bits, "0");

/** How many bits two ids share at the start. `bucket` is `idBucket` of the module. */
export const shared = (a, b, bits, bucket) => bits - 1 - bucket(a, b);

export class IdTree {
  constructor(ids, bits) {
    Object.assign(this, { ids, bits, branches: [] });
    this.root = this.build(0, ids.length, 0);
    this.levels = 1 + Math.max(0, ...this.branches.map((branch) => branch.depth));
  }

  /** The part of the tree with the leaves from `low` to `high`, whose ids share `depth` bits. */
  build(low, high, depth) {
    if (high - low < 2 || depth >= this.bits) return { low, high, depth: null };
    const bit = 2 ** (this.bits - 1 - depth);
    let middle = low;
    while (middle < high && Math.floor(this.ids[middle] / bit) % 2 === 0) middle++;
    if (middle === low || middle === high) return this.build(low, high, depth + 1);
    const branch = { low, high, depth, children: [this.build(low, middle, depth + 1), this.build(middle, high, depth + 1)] };
    this.branches.push(branch);
    return branch;
  }

  /** The leaves whose ids start with the first `count` bits of `id`. */
  range(id, count) {
    const size = 2 ** (this.bits - count);
    const start = Math.floor(id / size) * size;
    const low = this.ids.filter((other) => other < start).length;
    const high = this.ids.filter((other) => other < start + size).length;
    return [low, high];
  }

  /** Where the tree goes: left, top, width and height, with the leaves at the bottom. */
  place([left, top, width, height]) {
    this.area = { left, top, width, height };
    this.step = width / Math.max(1, this.ids.length);
  }

  /** The middle of a leaf. Also takes half numbers, for a place between two leaves. */
  x(index) {
    return this.area.left + (index + 0.5) * this.step;
  }

  y(depth) {
    const { top, height } = this.area;
    return depth === null ? top + height : top + (depth / this.levels) * height;
  }

  /** The place of an id, also if no peer has it. */
  placeOf(id) {
    const index = this.ids.indexOf(id);
    return this.x(index >= 0 ? index : this.ids.filter((other) => other < id).length - 0.5);
  }

  /** Shades all leaves from `low` to `high`, up to where their part of the tree starts. */
  shade(c, [low, high], color, below = 0) {
    if (high <= low) return;
    const inside = this.branches.filter((branch) => branch.low >= low && branch.high <= high).map((branch) => branch.depth);
    const top = inside.length ? this.y(Math.min(...inside)) - 10 : this.y(null) - 16;
    const left = this.x(low - 0.5);
    box(c, left, top, (high - low) * this.step, this.y(null) - top + below, { fill: color, radius: 8 });
  }

  /** The lines of the tree with a 0 on the left and a 1 on the right. */
  drawLines(c, { color = colors.muted, digits = true } = {}) {
    const middle = (node) => (this.x(node.low) + this.x(node.high - 1)) / 2;
    for (const branch of this.branches) {
      const [x, y] = [middle(branch), this.y(branch.depth)];
      branch.children.forEach((child, bit) => {
        const [u, v] = [middle(child), this.y(child.depth)];
        segment(c, x, y, u, v, color, 1.5);
        if (digits && branch.depth < 3 && Math.abs(u - x) > 14) write(c, String(bit), x + 0.5 * (u - x) + (bit ? 8 : -8), y + 0.5 * (v - y) - 4, { size: 11, weight: 400, color: colors["ink-2"], halo: true });
      });
    }
    for (const branch of this.branches) disc(c, middle(branch), this.y(branch.depth), 2.5, color);
  }

  get dot() {
    return Math.min(9, 0.42 * this.step);
  }

  drawLeaf(c, id, { fill = colors.shape, ring = colors.stage, width = 1.5, gone = false } = {}) {
    const [x, y] = [this.placeOf(id), this.y(null)];
    if (gone) {
      disc(c, x, y, this.dot, colors.stage, fade(colors.muted, 0.6), 1.2);
      cross(c, x, y, 0.4 * this.dot, colors.bad, 2);
    } else disc(c, x, y, this.dot, fill, ring, width);
  }

  /** The bits of an id from top to bottom. The first `match` of them are the same as in the target. */
  drawBits(c, id, match, top, line, strong = false) {
    const x = this.placeOf(id);
    if (match > 0) box(c, x - Math.min(7, 0.45 * this.step), top - line / 2, Math.min(14, 0.9 * this.step), match * line, { fill: fade(colors.s3, strong ? 0.4 : 0.22), radius: 3 });
    const text = binary(id, this.bits);
    for (let i = 0; i < this.bits; i++) write(c, text[i], x, top + i * line, { size: Math.min(12, line), mono: true, weight: i < match || strong ? 700 : 400, color: i < match || strong ? colors.ink : colors["ink-2"] });
  }
}

/** A curve below the leaves from one place to another, drawn up to a part from 0 to 1. */
export function drawArc(c, x0, x1, top, depth, part, color, width = 2.5, dash = []) {
  const at = (t) => [x0 + t * (x1 - x0), top + depth * Math.sin(Math.PI * t) ** 0.8];
  c.beginPath();
  for (let i = 0; i <= 90; i++) c.lineTo(...at((i / 90) * part));
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineCap = "round";
  c.setLineDash(dash);
  c.stroke();
  c.setLineDash([]);
  return at(part);
}

/** The bits of an id in HTML, with the first ones marked that are the same as in the target. */
export function bitText(id, bits, match) {
  const text = binary(id, bits);
  return h("span", { class: "mono" }, h("mark", { class: "same" }, text.slice(0, match)), text.slice(match));
}
