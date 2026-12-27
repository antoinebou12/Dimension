// The same block of water falls twice: once the particles read the change on the grid, once the speed itself.

import { View, colors, fade, mix } from "../view.js";
import { Stopwatch, controls, digits, h, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, CELL] = [68, 42, 0.03];
const [WIDTH, HEIGHT] = [COLUMNS * CELL, ROWS * CELL];
const FRAME = 1 / 60;
const SHADES = 24;

export function mount(root, { FlipLab }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = [["mix", "Mostly the change (FLIP)", "s1"], ["pic", "Only the new speed (PIC)", "s2"]].map(([id, name, color]) => {
    const cell = h("div", { "data-lane": id }, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    pair.append(cell);
    const canvas = stage(cell, `Water in a box. ${name}. Stir it with the pointer.`);
    canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
    canvas.style.height = "auto";
    const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2, HEIGHT / 2] });
    const numbers = readouts(cell, { [`${id}-speed`]: "Average speed", [`${id}-cells`]: "Cells with water", [`${id}-time`]: "Computing time for a picture" });
    return { id, color, view, numbers, watch: new Stopwatch(), lab: null };
  });
  const bar = controls(root);
  const share = bar.slider("Share of FLIP on the left", { min: 0, max: 1, step: 0.05, value: 0.95, format: (v) => `${Math.round(100 * v)} %` }, () => settings());
  const rounds = bar.slider("Rounds for the pressure", { min: 1, max: 60, value: 30 });
  const firm = bar.toggle("Push out of crowded cells", true, () => settings());
  const grid = bar.toggle("Show the grid", false);
  bar.button("Start again", () => restart());
  let pointer = null;

  function settings() {
    for (const { id, lab } of lanes) lab.setOptions(id === "pic" ? 0 : share.value, firm.checked ? 0.1 : 0);
  }

  function restart() {
    for (const lane of lanes) {
      lane.lab?.free();
      lane.lab = new FlipLab(COLUMNS, ROWS, CELL);
      lane.lab.fill(CELL, CELL, CELL + 0.81, CELL + 0.99);
      lane.watch.value = 0;
    }
    pointer = null;
    settings();
  }

  for (const { view } of lanes) {
    view.canvas.addEventListener("pointerdown", (e) => {
      const at = view.unproject(e);
      pointer = { at, last: at };
      view.canvas.setPointerCapture(e.pointerId);
    });
    view.canvas.addEventListener("pointermove", (e) => pointer && (pointer.at = view.unproject(e)));
    for (const end of ["pointerup", "pointercancel"]) view.canvas.addEventListener(end, () => (pointer = null));
  }

  function draw({ view, lab, color }) {
    const [positions, velocities] = [lab.positions(), lab.velocities()];
    view.clear();
    const { context: c } = view;
    const [left, floor, , k] = view.project([0, 0, 0]);
    const size = 0.5 * CELL * k;
    const wet = new Set();
    const paths = Array.from({ length: SHADES }, () => new Path2D());
    for (let i = 0; i < positions.length; i += 2) {
      const [x, y] = [left + positions[i] * k, floor - positions[i + 1] * k];
      const shade = Math.min(SHADES - 1, Math.floor((Math.hypot(velocities[i], velocities[i + 1]) / 4) * SHADES));
      paths[shade].moveTo(x + size / 2, y);
      paths[shade].arc(x, y, size / 2, 0, 7);
      if (grid.checked) wet.add(Math.floor(positions[i + 1] / CELL) * COLUMNS + Math.floor(positions[i] / CELL));
    }
    if (grid.checked) {
      c.fillStyle = fade(colors[color], 0.16);
      for (const cell of wet) c.fillRect(left + (cell % COLUMNS) * CELL * k, floor - (Math.floor(cell / COLUMNS) + 1) * CELL * k, CELL * k - 0.5, CELL * k - 0.5);
    }
    paths.forEach((path, i) => {
      c.fillStyle = mix(colors[color], colors.stage, (0.8 * i) / (SHADES - 1));
      c.fill(path);
    });
    if (grid.checked) {
      // The speed in the middle of every second cell.
      const [right, up] = [lab.right(), lab.up()];
      for (const cell of wet) {
        const [column, row] = [cell % COLUMNS, Math.floor(cell / COLUMNS)];
        if (column % 2 || row % 2) continue;
        const speed = [(right[cell] + right[cell + 1]) / 2, (up[cell] + up[cell + COLUMNS]) / 2, 0];
        view.arrow([(column + 0.5) * CELL, (row + 0.5) * CELL, 0], speed.map((v) => 0.04 * v), colors.ink, 1.2);
      }
    }
    c.fillStyle = colors.shape;
    const wall = CELL * k;
    c.fillRect(left, floor - wall, WIDTH * k, wall);
    c.fillRect(left, floor - HEIGHT * k, WIDTH * k, wall);
    c.fillRect(left, floor - HEIGHT * k, wall, HEIGHT * k);
    c.fillRect(left + WIDTH * k - wall, floor - HEIGHT * k, wall, HEIGHT * k);
    view.flush();
  }

  restart();
  return {
    redraw: () => lanes.forEach(draw),
    frame() {
      for (const lane of lanes) {
        const { id, lab, watch, numbers, view } = lane;
        if (pointer) {
          const speed = [0, 1].map((k) => Math.max(-5, Math.min(5, (pointer.at[k] - pointer.last[k]) / FRAME)));
          lab.stir(pointer.at[0], pointer.at[1], 0.2, ...speed);
        }
        watch.run(() => lab.step(FRAME, 2, rounds.value));
        draw(lane);
        view.dirty = false;
        numbers.set({
          [`${id}-speed`]: `${digits(Math.sqrt(2 * lab.energy()[0]), 2)} m/s`,
          [`${id}-cells`]: lab.wetCells().toLocaleString("en-US"),
          [`${id}-time`]: `${digits(watch.value, 2)} ms`,
        });
      }
      if (pointer) pointer.last = pointer.at;
    },
  };
}
