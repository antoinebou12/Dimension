// The blocks of memory that a search in a rectangle has to read, for three orders of the cells.

import { View, colors, draggable, fade } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";

const BITS = 6;
const SIDE = 2 ** BITS;
const BLOCK = 64;
const CURVES = [["rows", "Row by row"], ["morton", "Z-order"], ["hilbert", "Hilbert"]];

export function mount(root, { curveCells, curveRanges }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = CURVES.map(([id, name]) => {
    const cell = h("div", {}, h("h3", {}, name));
    row.append(cell);
    const view = new View(stage(cell, `The rectangle and the blocks that it touches, in the order: ${name}`, "low"), { flat: true, fit: [1.06, 1.06] });
    const strip = new View(stage(cell, `Memory with the blocks to read, in the order: ${name}`, "strip"), { flat: true });
    const numbers = readouts(cell, { [`${id}-blocks`]: "Blocks to read", [`${id}-useful`]: "Useful part", [`${id}-stretches`]: "Stretches" });
    const flat = curveCells(id, BITS);
    const cells = Array.from({ length: SIDE * SIDE }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    return { id, view, strip, numbers, cells, ranges: [], blocks: new Set() };
  });
  legend(root, [["s1", "Cells that you asked for"], ["s2", "Read for nothing, because they are in the same block"]]);
  const bar = controls(root);
  const wide = bar.slider("Width", { min: 1, max: 32, value: 16 }, () => ask());
  const high = bar.slider("Height", { min: 1, max: 32, value: 16 }, () => ask());
  const corner = [18, 21];
  let dirty = true;

  const place = (v, size) => Math.max(0, Math.min(SIDE - size, Math.round(v)));

  function ask() {
    corner[0] = place(corner[0], wide.value);
    corner[1] = place(corner[1], high.value);
    const [x, y] = corner;
    for (const lane of lanes) {
      const flat = curveRanges(lane.id, x, y, x + wide.value - 1, y + high.value - 1, BITS);
      lane.ranges = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
      lane.blocks = new Set();
      for (const [from, to] of lane.ranges)
        for (let b = Math.floor(from / BLOCK); b <= Math.floor(to / BLOCK); b++) lane.blocks.add(b);
      lane.numbers.set({
        [`${lane.id}-blocks`]: lane.blocks.size,
        [`${lane.id}-useful`]: `${Math.round((100 * wide.value * high.value) / (BLOCK * lane.blocks.size))}%`,
        [`${lane.id}-stretches`]: lane.ranges.length,
      });
    }
    dirty = true;
  }

  const unit = 2 / SIDE;
  const middle = () => [-1 + (corner[0] + wide.value / 2) * unit, -1 + (corner[1] + high.value / 2) * unit, 0];
  for (const { view } of lanes) {
    draggable(view, () => [{
      at: middle(),
      reach: 80,
      move: ([x, y]) => {
        corner[0] = place((x + 1) / unit - wide.value / 2, wide.value);
        corner[1] = place((y + 1) / unit - high.value / 2, high.value);
        ask();
      },
    }]);
  }

  function draw({ view, strip, cells, ranges, blocks }) {
    const c = view.context;
    const pixel = unit * view.scale;
    const [left, bottom] = view.project([-1, -1, 0]);
    const square = ([x, y]) => c.fillRect(left + x * pixel, bottom - (y + 1) * pixel, pixel + 0.4, pixel + 0.4);
    view.clear();
    c.fillStyle = fade(colors.shape, 0.25);
    c.fillRect(left, bottom - SIDE * pixel, SIDE * pixel, SIDE * pixel);
    c.fillStyle = fade(colors.s2, 0.75);
    for (const b of blocks) for (let k = b * BLOCK; k < (b + 1) * BLOCK; k++) square(cells[k]);
    c.fillStyle = colors.s1;
    for (const [from, to] of ranges) for (let k = from; k <= to; k++) square(cells[k]);
    const [x, y] = [-1 + corner[0] * unit, -1 + corner[1] * unit];
    const [w, t] = [wide.value * unit, high.value * unit];
    view.polygon([[x, y, 0], [x + w, y, 0], [x + w, y + t, 0], [x, y + t, 0]], { stroke: colors.ink, width: 2 });
    view.flush();

    const s = strip.context;
    const scale = strip.width / cells.length;
    strip.clear();
    s.fillStyle = fade(colors.shape, 0.25);
    s.fillRect(0, 0, strip.width, strip.height);
    s.fillStyle = fade(colors.s2, 0.75);
    for (const b of blocks) s.fillRect(b * BLOCK * scale, 0, BLOCK * scale, strip.height);
    s.fillStyle = colors.s1;
    for (const [from, to] of ranges) s.fillRect(from * scale, 0, (to - from + 1) * scale, strip.height);
  }

  ask();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !lanes.some(({ view, strip }) => view.dirty || strip.dirty)) return;
      for (const lane of lanes) {
        draw(lane);
        lane.view.dirty = lane.strip.dirty = false;
      }
      dirty = false;
    },
  };
}
