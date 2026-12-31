// One step of the wind tunnel on a coarse grid, part by part.

import { View, colors, diverging, fade } from "../view.js";
import { caption, legend, player, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [26, 16];
const MIDDLE = [8, 8];
const SIZE = 5;
const REYNOLDS = 60;
/** Steps before the picture starts, and how much larger the changes are drawn than they are. */
const [BEFORE, TIMES] = [70, 12];
const [GRID, CARRY, STOP, COUNT, PRESS, PUSH, REPEAT] = [0, 1, 2, 3, 4, 5, 6];
const NOTES = [
  "The grid. The space is cut into cells, and each cell knows how fast the air in it is. The wind comes in on the left, slides along the upper and the lower side, and leaves on the right.",
  `Carry. Air takes its speed along to the next cell, and rubs against its neighbors. The orange arrows are the changes, ${TIMES} times as large as they are.`,
  "Stop. In the shape, no air may move. So the step takes away what has moved into it. This lost momentum is the force of the wind on the shape.",
  "Count. In front of the shape, more air comes into a cell than leaves it: blue. Behind it, more leaves than comes in: red. Air cannot be squeezed like that.",
  "Pressure. Find a number for each cell, so that air which flows from high to low pressure evens out all of these errors at once. It is high in front of the shape, where the air piles up.",
  `Push. The air speeds up away from high pressure, to the sides and around the shape. Again, the orange arrows are ${TIMES} times the change. Now the count is 0 in all cells.`,
  "And again. After 600 more steps, the wake behind the shape begins to swing. Nobody told the program about vortices. They follow from these few rules.",
];

export function mount(root, { WindTunnel }) {
  const canvas = stage(root, "A coarse grid with an arrow in each cell, and a round shape that stands in the wind");
  canvas.style.aspectRatio = `${COLUMNS} / ${ROWS}`;
  canvas.style.height = "auto";
  legend(root, [["ink-2", "Speed of the air"], ["s2", "Change in this part"], ["high", "Too much air, high pressure"], ["low", "Too little air, low pressure"]]);
  const steps = player(root, { label: "Part", interval: 5, onChange: () => (view.dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { excess: "Largest error in a cell", force: "Force on the shape" });
  const view = new View(canvas, { flat: true, target: [COLUMNS / 2, ROWS / 2, 0], fit: [COLUMNS / 2, ROWS / 2] });

  const outline = Array.from({ length: 48 }, (_, i) => [MIDDLE[0] + (SIZE / 2) * Math.cos((i * Math.PI) / 24), MIDDLE[1] + (SIZE / 2) * Math.sin((i * Math.PI) / 24)]);
  const lab = new WindTunnel(COLUMNS, ROWS, 1);
  lab.setShape(Float32Array.from(outline.flat()), SIZE, REYNOLDS);
  lab.advance(BEFORE);
  const filled = lab.filled();
  const force = lab.force()[0] * SIZE * 0.5;

  /** The velocities in the middle of the cells, and the errors. */
  const read = () => {
    const sides = lab.sides();
    const at = (i, j, k) => sides[2 * (j * COLUMNS + i) + k] ?? 0;
    const middles = [];
    for (let j = 0; j < ROWS; j++) {
      for (let i = 0; i < COLUMNS; i++) {
        const right = i + 1 < COLUMNS ? at(i + 1, j, 0) : at(i, j, 0);
        const above = j + 1 < ROWS ? at(i, j + 1, 1) : 0;
        middles.push([(at(i, j, 0) + right) / 2, (at(i, j, 1) + above) / 2]);
      }
    }
    return { middles, excess: lab.excess() };
  };
  const states = [read()];
  lab.carry();
  states.push(read());
  lab.stop();
  states.push(read(), read());
  lab.press();
  const pressures = lab.pressures();
  states.push(states[COUNT], read());
  lab.advance(600);
  states.push(read());
  const last = lab.swirls();
  const largest = (list) => list.reduce((most, v) => Math.max(most, Math.abs(v)), 0);
  const errors = states.map((s) => largest(s.excess));

  function draw() {
    const step = steps.step;
    const { middles, excess } = states[step];
    view.clear();
    const [, , , size] = view.project([0, 0, 0]);
    const corner = (i, j) => view.project([i, j + 1, 0]);
    view.push(-2, (c) => {
      for (let j = 0; j < ROWS; j++) {
        for (let i = 0; i < COLUMNS; i++) {
          const k = j * COLUMNS + i;
          let color = null;
          // Too much air comes in where less leaves than comes, so the sign turns around.
          if (step === COUNT) color = diverging(-excess[k] / (0.35 * errors[COUNT]));
          if (step === PRESS || step === PUSH) color = diverging(pressures[k] / 0.7);
          if (step === REPEAT) color = diverging(1.6 * last[k]);
          const [x, y] = corner(i, j);
          if (color) {
            c.fillStyle = color;
            c.fillRect(x, y, size + 0.5, size + 0.5);
          }
          c.strokeStyle = colors.line;
          c.lineWidth = 1;
          c.strokeRect(x, y, size, size);
        }
      }
    });
    view.polygon(outline.map((p) => [...p, 0]), { fill: fade(colors.shape, step === GRID || step === REPEAT ? 1 : 0.55), stroke: colors.ink, width: 1.5, lift: -1 });
    const before = step === CARRY ? states[GRID] : step === PUSH ? states[STOP] : null;
    middles.forEach(([u, v], k) => {
      const [i, j] = [k % COLUMNS, Math.floor(k / COLUMNS)];
      const at = [i + 0.5, j + 0.5, 0];
      const pale = before || step === COUNT || step === PRESS;
      if (step === STOP && filled[k] > 0.5) {
        const [lostX, lostY] = states[CARRY].middles[k];
        view.arrow(at, [TIMES * lostX, TIMES * lostY, 0], colors.s2, 2.5, 2);
        return;
      }
      if (Math.hypot(u, v) > 0.03) view.arrow([at[0] - 0.4 * u, at[1] - 0.4 * v, 0], [0.8 * u, 0.8 * v, 0], fade(colors["ink-2"], pale ? 0.35 : 0.9), 1.4, 1);
      if (!before) return;
      const [x, y] = [u - before.middles[k][0], v - before.middles[k][1]];
      if (Math.hypot(x, y) > 0.012) view.arrow(at, [TIMES * x, TIMES * y, 0], colors.s2, 2, 2);
    });
    view.flush();
    numbers.set({ excess: errors[step] < 5e-4 ? "0" : errors[step].toFixed(3), force: step >= STOP ? force.toFixed(2) : "–" });
    say(NOTES[step]);
  }

  steps.setMax(REPEAT);
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
