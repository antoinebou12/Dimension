// A curve through a grid, one cell at a time, with the bits that lead to each cell.

import { View, colors, fade, mix, sequential } from "../view.js";
import { caption, choice, controls, h, legend, player, readouts, stage } from "../ui.js";

const NOTES = {
  rows: "Row by row: put the bits of y in front of the bits of x. The cell above is a whole row away in memory.",
  morton: "Z-order: take one bit of y, then one bit of x, and repeat. Every square of 2 × 2 or 4 × 4 cells is one piece of memory.",
  hilbert: "Hilbert: like the Z, but each square is turned so that its end touches the next one. No jumps, but more work for each cell.",
};

export function mount(root, { curveCells }) {
  const curve = choice(root, "Curve", [["rows", "Row by row"], ["morton", "Z-order (Morton)"], ["hilbert", "Hilbert"]], "morton", () => build());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A grid of cells with a line that visits them in the order of the curve");
  const side = h("div");
  split.append(side);
  const bits = h("div", { class: "bits", "aria-live": "off" });
  side.append(bits);
  const numbers = readouts(side, { step: "Average step", far: "Longest step", near: "Neighbors in the same 8 cells of memory" });
  legend(root, [["s1", "Bits of x"], ["s2", "Bits of y"], ["s3", "Where the curve is now"]]);
  const steps = player(root, { label: "Position", interval: 0.16, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const size = bar.slider("Cells per side", { min: 1, max: 5, value: 3, format: (b) => String(2 ** b) }, () => build());

  const view = new View(canvas, { flat: true, fit: [1.08, 1.08] });
  let cells = [];
  let dirty = true;

  function build() {
    const flat = curveCells(curve.value, size.value);
    cells = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    const jumps = cells.slice(1).map(([x, y], i) => Math.hypot(x - cells[i][0], y - cells[i][1]));
    // Cells that share an edge, and are also next to each other along the curve.
    const place = new Map(cells.map(([x, y], i) => [`${x} ${y}`, i]));
    let [close, all] = [0, 0];
    for (const [x, y] of cells) {
      for (const other of [`${x + 1} ${y}`, `${x} ${y + 1}`]) {
        if (!place.has(other)) continue;
        all += 1;
        // Eight cells of eight bytes share a cache line.
        close += Math.floor(place.get(other) / 8) === Math.floor(place.get(`${x} ${y}`) / 8) ? 1 : 0;
      }
    }
    numbers.set({
      step: `${(jumps.reduce((a, b) => a + b, 0) / jumps.length).toFixed(2)} cells`,
      far: `${Math.max(...jumps).toFixed(1)} cells`,
      near: `${Math.round((100 * close) / all)}%`,
    });
    steps.setMax(cells.length - 1, Math.min(steps.step, cells.length - 1));
    dirty = true;
  }

  /** One row of bits with a name, from the high bit to the low one. */
  function row(name, value, count, colorOf) {
    const digits = Array.from({ length: count }, (_, i) => count - 1 - i).map((bit) =>
      h("b", { style: `background: var(--${colorOf(bit)})` }, String((value >> bit) & 1)));
    return h("div", {}, h("span", {}, name), h("span", { class: "bit-row" }, ...digits), h("span", {}, `= ${value}`));
  }

  function draw() {
    const side = 2 ** size.value;
    const cell = 2 / side;
    const at = ([x, y]) => [-1 + (x + 0.5) * cell, -1 + (y + 0.5) * cell, 0];
    view.clear();
    cells.forEach((c, i) => {
      const [x, y] = at(c);
      const r = 0.47 * cell;
      const seen = i <= steps.step;
      const fill = seen ? mix(colors.stage, sequential(i / cells.length), 0.35) : fade(colors.shape, 0.18);
      view.polygon([[x - r, y - r, 0], [x + r, y - r, 0], [x + r, y + r, 0], [x - r, y + r, 0]], { fill, lift: -1 });
      if (side <= 8) view.text([x, y, 0], String(i), { dx: 0, dy: -0.18 * cell * view.scale + 4, align: "center", color: seen ? colors.ink : colors.muted });
    });
    view.path(cells.slice(0, steps.step + 1).map(at), colors.ink, side <= 8 ? 2.5 : 1.5, { lift: 1 });
    view.dot(at(cells[steps.step]), side <= 8 ? 8 : 5, colors.s3, { lift: 2 });
    view.flush();

    const [x, y] = cells[steps.step];
    const b = size.value;
    const rows = [row("x", x, b, () => "s1"), row("y", y, b, () => "s2")];
    if (curve.value !== "hilbert") {
      const fromX = (bit) => (curve.value === "morton" ? bit % 2 === 0 : bit < b);
      rows.push(row("position", steps.step, 2 * b, (bit) => (fromX(bit) ? "s1" : "s2")));
    } else {
      rows.push(row("position", steps.step, 2 * b, () => "muted"));
    }
    bits.replaceChildren(...rows);
    say(NOTES[curve.value]);
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
