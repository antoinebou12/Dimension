// One time step on a coarse grid, part by part, with all numbers.

import { View, colors, diverging, fade } from "../view.js";
import { caption, controls, digits, legend, player, readouts, stage } from "../ui.js";

// The cells at the border are walls. Lengths are in cells.
const [COLUMNS, ROWS] = [13, 8];
const TIME = 0.4;

const number = (x) => (Math.abs(x) < 5e-4 ? "0" : x.toFixed(3).replace("-", "−"));

export function mount(root, { SmokeLab }) {
  const canvas = stage(root, "A coarse grid of cells with an arrow on each edge and a number in each cell");
  legend(root, [["ink-2", "Speed through an edge"], ["high", "More flows out than in"], ["low", "More flows in than out"], ["s2", "The way back"]]);
  const steps = player(root, { label: "Part", interval: 4, onChange: () => (view.dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const rounds = bar.slider("Rounds for the pressure", { min: 1, max: 60, value: 40 }, () => build());
  const numbers = readouts(root, { cell: "Divergence of the marked cell", largest: "Largest divergence", energy: "Largest speed" });
  const view = new View(canvas, { flat: true, target: [COLUMNS / 2, ROWS / 2, 0], fit: [COLUMNS / 2 + 0.1, ROWS / 2 + 0.1] });
  let states = [];
  let picked = [5, 4];

  /** Makes the state after each part by doing all parts before it. */
  function build() {
    states = Array.from({ length: 5 }, (_, part) => {
      const lab = new SmokeLab(COLUMNS, ROWS, 1, 0);
      lab.setOptions(0, 1.7);
      // A calm whirl is there before the step begins.
      lab.push(6.5, 6, 4, 2.6, 0);
      lab.push(6.5, 2, 4, -2.6, 0);
      lab.project(300);
      if (part > 0) lab.push(4.5, 4, 2.2, 3, 1.2);
      const before = [lab.right(), lab.up()];
      if (part > 1) lab.moveVelocity(TIME);
      const [right, up, divergence, largest] = [lab.right(), lab.up(), lab.divergence(), lab.largestDivergence()];
      let pressure = null;
      if (part > 2) {
        lab.project(rounds.value);
        pressure = lab.pressure();
      }
      const state = part < 4
        ? { right, up, divergence, largest, pressure, before }
        : { right: lab.right(), up: lab.up(), divergence: lab.divergence(), largest: lab.largestDivergence(), before };
      lab.free();
      return state;
    });
    steps.setMax(4);
  }

  canvas.addEventListener("click", (e) => {
    const [x, y] = view.unproject(e).map(Math.floor);
    if (x < 1 || y < 1 || x > COLUMNS - 2 || y > ROWS - 2) return;
    picked = [x, y];
    view.dirty = true;
  });

  const NOTES = [
    "Start: a slow whirl. In each cell, as much flows in as out, so every number is 0.",
    "1. Forces: something pushes the fluid at the left to the right. Now some cells lose more than they get.",
    "2. Travel: the speeds move along with the flow. Each place asks where its fluid was before, follows the orange arrow back, and takes a mix of the four nearest values there. Click another cell to see its way back.",
    "3. Pressure: each cell looks for the pressure that makes its number 0. High pressure is blue here. It arises where too much flows in.",
    "4. Push back: the difference of the pressure between two cells changes the speed on their edge. Now the numbers are almost 0 again. With fewer rounds, more of them is left.",
  ];

  function draw() {
    const part = steps.step;
    const state = states[part];
    const { right, up, divergence, pressure } = state;
    view.clear();
    const at = (i) => [i % COLUMNS, Math.floor(i / COLUMNS)];
    const shown = part === 3 ? pressure : divergence;
    for (let i = 0; i < COLUMNS * ROWS; i++) {
      const [x, y] = at(i);
      const wall = x === 0 || y === 0 || x === COLUMNS - 1 || y === ROWS - 1;
      const value = shown[i];
      // The travel part is about the arrow, so its cells stay plain.
      const fill = wall ? fade(colors.shape, 0.8) : fade(diverging(part === 2 ? 0 : value / 1.5), 0.55);
      view.polygon([[x, y, 0], [x + 1, y, 0], [x + 1, y + 1, 0], [x, y + 1, 0]], { fill, stroke: colors.stage, width: 2, lift: -5 });
      if (wall) continue;
      if (view.scale > 26 && !(part === 2 && x === picked[0] && y === picked[1])) {
        const text = Math.abs(value) < 0.005 ? "0" : value.toFixed(view.scale > 40 ? 2 : 1).replace("-", "−");
        view.text([x + 0.5, y + 0.5, 0], text, { dx: 0, dy: 5, align: "center", lift: 2, color: Math.abs(value) < 0.005 ? colors.muted : colors.ink });
      }
      // Each arrow has its middle on the edge.
      const [r, u] = [right[i], up[i]].map((speed) => 0.34 * speed);
      if (Math.abs(r) > 0.03) view.arrow([x - r / 2, y + 0.5, 0], [r, 0, 0], colors["ink-2"], 2, 3.5);
      if (Math.abs(u) > 0.03) view.arrow([x + 0.5, y - u / 2, 0], [0, u, 0], colors["ink-2"], 2, 3.5);
    }
    const [x, y] = picked;
    view.path([[x, y, 0], [x + 1, y, 0], [x + 1, y + 1, 0], [x, y + 1, 0], [x, y, 0]], colors.s2, 2.5, { lift: 3 });
    if (part === 2) {
      const [r, u] = state.before;
      const i = y * COLUMNS + x;
      const speed = [(r[i] + r[i + 1]) / 2, (u[i] + u[i + COLUMNS]) / 2];
      const middle = [x + 0.5, y + 0.5, 0];
      const back = [-TIME * speed[0], -TIME * speed[1], 0];
      const from = [middle[0] + back[0], middle[1] + back[1], 0];
      const [cx, cy] = [Math.floor(from[0] - 0.5), Math.floor(from[1] - 0.5)];
      for (const [dx, dy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
        const share = (dx ? from[0] - 0.5 - cx : cx + 1.5 - from[0]) * (dy ? from[1] - 0.5 - cy : cy + 1.5 - from[1]);
        view.dot([cx + dx + 0.5, cy + dy + 0.5, 0], 4 + 9 * Math.sqrt(Math.max(0, share)), fade(colors.s2, 0.45), { ring: false, lift: 1 });
      }
      view.arrow(middle, back, colors.s2, 3, 6);
    }
    view.flush();
    const largest = Math.max(...right.map(Math.abs), ...up.map(Math.abs));
    numbers.set({
      cell: number(divergence[y * COLUMNS + x]),
      largest: number(state.largest),
      energy: `${digits(largest, 2)} cells / s`,
    });
    say(NOTES[part]);
  }

  build();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
