// The nine parts of each cell as arrows: a collision mixes them, and then each one moves on.

import { View, colors, fade } from "../view.js";
import { caption, legend, player, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [9, 5];
const HALVES = 16;
const MOVES = [[0, 0], [1, 0], [0, 1], [-1, 0], [0, -1], [1, 1], [-1, 1], [-1, -1], [1, -1]];
const SHARES = [4 / 9, 1 / 9, 1 / 9, 1 / 9, 1 / 9, 1 / 36, 1 / 36, 1 / 36, 1 / 36];
const MIDDLE = 2 * COLUMNS + 4;

export function mount(root, { DropLab }) {
  const view = new View(stage(root, "A small grid. Each cell has a dot for the part that rests, and eight arrows for the parts that move."), { flat: true, fit: [4.7, 2.7] });
  legend(root, [["s2", "What started in the middle cell"], ["s1", "All other parts"]]);
  const say = caption(root);
  const steps = player(root, { label: "Half step", interval: 1.1, onChange: () => explain() });
  const out = readouts(root, { middle: "Density of the middle cell", total: "Sum of all cells" });

  // The same fluid without attraction, and with a bit more of it in the middle.
  const lab = new DropLab(COLUMNS, ROWS);
  lab.setPull(0);
  lab.setOptions(0, 1, 0.8);
  lab.setDensity(Float32Array.from({ length: COLUMNS * ROWS }, (_, i) => (i === MIDDLE ? 1.8 : 1)));
  const states = [];
  for (let i = 0; i <= HALVES; i++) {
    states.push({ flows: Array.from(lab.flows()), density: Array.from(lab.density()) });
    i % 2 ? lab.stream() : lab.collide();
  }
  lab.free();

  function explain() {
    view.dirty = true;
    const step = steps.step;
    const { density } = states[step];
    out.set({ middle: density[MIDDLE].toFixed(3), total: density.reduce((a, b) => a + b, 0).toFixed(3) });
    if (step === 0) say("The middle cell has more fluid than the others, so all of its arrows are longer.");
    else if (step === 1) say("Collision: each cell comes closer to its balance. All cells are in balance already, so nothing changes in the first one.");
    else if (step === 2) say("Streaming: each part moves to the cell that its arrow points to. The orange ones have left the middle, and the part that rests stayed there.");
    else if (step % 2) say("Collision: each cell looks only at its own nine numbers. Their sum and their mean movement stay the same.");
    else say("Streaming: each part moves on by one cell. The bump becomes a wave that runs away in all directions, which is sound.");
  }

  /** Which parts came straight from the middle cell in the first streaming. */
  const special = (step, cell, k) => {
    if (step < 2) return cell === MIDDLE;
    const [dx, dy] = MOVES[k];
    return step < 4 && cell === MIDDLE + dx + dy * COLUMNS;
  };

  function draw() {
    view.clear();
    const { flows } = states[steps.step];
    for (let row = 0; row < ROWS; row++) {
      for (let column = 0; column < COLUMNS; column++) {
        const cell = row * COLUMNS + column;
        const [x, y] = [column - (COLUMNS - 1) / 2, row - (ROWS - 1) / 2];
        view.polygon([[x - 0.5, y - 0.5, 0], [x + 0.5, y - 0.5, 0], [x + 0.5, y + 0.5, 0], [x - 0.5, y + 0.5, 0]], { stroke: colors.line, lift: -2 });
        for (let k = 0; k < 9; k++) {
          // All arrows of a cell at rest with density 1 have the same length, although their shares differ.
          const size = flows[9 * cell + k] / SHARES[k];
          const mine = special(steps.step, cell, k);
          const color = mine ? colors.s2 : fade(colors.s1, 0.8);
          if (k === 0) view.dot([x, y, 0], 3 * Math.sqrt(size), color, { ring: false, lift: mine ? 2 : 1 });
          else {
            const length = 0.27 * size * (k > 4 ? Math.SQRT1_2 : 1);
            const [dx, dy] = MOVES[k];
            view.arrow([x + 0.07 * dx, y + 0.07 * dy, 0], [length * dx, length * dy, 0], color, mine ? 2.2 : 1.5, mine ? 2 : 1);
          }
        }
      }
    }
    view.flush();
  }

  steps.setMax(HALVES, 0);
  explain();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
