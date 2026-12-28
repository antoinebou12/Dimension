// The hash grid in 2D: the cells around one point, and the table behind them.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const [WIDTH, HEIGHT, CELL] = [12, 7, 1];

export function mount(root, { HashLab }) {
  const canvas = stage(root, "Points in the plane with a grid. Drag the marked point.");
  legend(root, [["s2", "The point that you drag"], ["s3", "In the nine cells and near enough"], ["s1", "In the nine cells, but too far"], ["shape", "Never looked at"]]);
  const table = stage(root, "The table: where each slot starts, and the list of points sorted by slot", "low");
  const say = caption(root);
  const bar = controls(root);
  const count = bar.slider("Points", { min: 10, max: 60, value: 40 }, () => restart());
  const numbers = readouts(root, { near: "Points in the nine cells", tested: "Distances for all points, with the table", all: "Distances without the table", found: "Near pairs" });
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2 + 0.2, HEIGHT / 2 + 0.2] });
  const list = new View(table, { flat: true });
  let lab = null;
  let picked = 0;

  function restart() {
    lab?.free();
    lab = new HashLab(count.value, WIDTH, HEIGHT, CELL, 5);
    lab.movePoint(0, 5.6, 3.4);
    view.dirty = true;
  }

  draggable(view, () => {
    const points = lab.points();
    return Array.from({ length: points.length / 2 }, (_, i) => ({
      at: [points[2 * i], points[2 * i + 1], 0],
      reach: i === picked ? 40 : 16,
      move: ([x, y]) => {
        picked = i;
        lab.movePoint(i, Math.max(0, Math.min(WIDTH - 1e-3, x)), Math.max(0, Math.min(HEIGHT - 1e-3, y)));
      },
    }));
  });

  function draw() {
    const points = lab.points();
    const at = (i) => [points[2 * i], points[2 * i + 1], 0];
    const here = at(picked);
    const cell = [Math.floor(here[0] / CELL), Math.floor(here[1] / CELL)];
    const near = new Set(lab.near(picked));
    const color = (i) => {
      if (i === picked) return colors.s2;
      if (!near.has(i)) return colors.shape;
      return Math.hypot(at(i)[0] - here[0], at(i)[1] - here[1]) <= CELL ? colors.s3 : colors.s1;
    };
    const slots = new Map();
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) slots.set(lab.slot(cell[0] + dx, cell[1] + dy), dx === 0 && dy === 0);

    view.clear();
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const [x, y] = [cell[0] + dx, cell[1] + dy];
        view.polygon([[x, y, 0], [x + 1, y, 0], [x + 1, y + 1, 0], [x, y + 1, 0]], { fill: fade(colors.s1, 0.14), lift: -3 });
        if (view.scale > 32) view.text([x, y + 1, 0], String(lab.slot(x, y)), { dx: 4, dy: 14, color: colors.muted, lift: -1.5 });
      }
    }
    for (let x = 0; x <= WIDTH; x++) view.line([x, 0, 0], [x, HEIGHT, 0], colors.line, 1, { lift: -2 });
    for (let y = 0; y <= HEIGHT; y++) view.line([0, y, 0], [WIDTH, y, 0], colors.line, 1, { lift: -2 });
    const circle = Array.from({ length: 61 }, (_, i) => [here[0] + CELL * Math.cos((i * Math.PI) / 30), here[1] + CELL * Math.sin((i * Math.PI) / 30), 0]);
    view.path(circle, colors.s2, 1.5, { lift: -1 });
    for (let i = 0; i < points.length / 2; i++) {
      view.dot(at(i), i === picked ? 11 : 9, color(i));
    }
    view.flush();
    const { context: c } = view;
    c.font = "600 10px system-ui, sans-serif";
    c.textAlign = "center";
    for (let i = 0; i < points.length / 2; i++) {
      const [x, y] = view.project(at(i));
      c.fillStyle = color(i) === colors.shape ? colors.ink : "#ffffff";
      c.fillText(String(i), x, y + 3.5);
    }

    drawTable(slots, color);
    const [tested, found] = lab.pairs();
    const n = points.length / 2;
    numbers.set({ near: near.size, tested, all: (n * (n - 1)) / 2, found });
    say(`Point ${picked} is in the cell with the slot ${lab.slot(...cell)}. The hash sends each cell to a slot, and the slot says where the points of the cell start in the sorted list. Two cells can share a slot, so each point also keeps the number of its cell.`);
  }

  /** Two blocks of small boxes: the slots, and below them the sorted points. */
  function drawTable(slots, color) {
    const { context: c, width, height } = list;
    list.clear();
    const [starts, sorted] = [lab.starts(), lab.sorted()];
    const perRow = Math.max(16, Math.min(32, Math.floor((width - 16) / 26)));
    const box = Math.min(28, (width - 16) / perRow);
    const tall = Math.min(24, box);
    const left = (width - perRow * box) / 2;
    const block = (top, title, values, paint) => {
      c.fillStyle = colors["ink-2"];
      c.font = "600 12px system-ui, sans-serif";
      c.textAlign = "left";
      c.fillText(title, left, top);
      c.font = `600 ${box < 24 ? 9 : 11}px system-ui, sans-serif`;
      c.textAlign = "center";
      values.forEach((value, i) => {
        const [x, y] = [left + (i % perRow) * box, top + 8 + Math.floor(i / perRow) * (tall + 2)];
        const [fill, ink] = paint(value, i);
        c.fillStyle = fill;
        c.fillRect(x + 1, y, box - 2, tall);
        c.fillStyle = ink;
        c.fillText(String(value), x + box / 2, y + tall / 2 + 4);
      });
      return top + 8 + Math.ceil(values.length / perRow) * (tall + 2) + 20;
    };
    const next = block(18, "Slots 0, 1, 2 …: where each one starts in the list", [...starts].slice(0, -1), (_, slot) =>
      slots.has(slot) ? [fade(colors.s1, slots.get(slot) ? 0.75 : 0.28), slots.get(slot) ? "#ffffff" : colors.ink] : [fade(colors.shape, 0.2), colors.muted]);
    const end = block(next, "List of all points, sorted by slot", [...sorted], (point) => {
      const own = color(point);
      return own === colors.shape ? [fade(own, 0.35), colors.ink] : [own, "#ffffff"];
    });
    // Narrow screens need more lines, so the picture gets as tall as the table.
    const needed = `${Math.round(end - 8)}px`;
    if (list.canvas.style.height !== needed) list.canvas.style.height = needed;
  }

  restart();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (view.dirty || list.dirty) draw();
      view.dirty = list.dirty = false;
    },
  };
}
