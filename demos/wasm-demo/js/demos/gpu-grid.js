// Balls that get sorted into the cells of a grid: count, sum up, hand out. Then one ball looks around.

import { colors, fade, mix } from "../view.js";
import { iconButton } from "../icons.js";
import { box, letters, pointer, setHeight, sheet, stroke } from "../flat.js";
import { caption, controls, legend, player, readouts } from "../ui.js";

const SIDE = 4; // cells in a row
const CELLS = SIDE * SIDE;
const BALLS = 14;
const RADIUS = 0.36; // in cells

export function mount(root, { CellSort }) {
  const view = sheet(root, "Balls in a grid, and the lists that sort them by cell");
  const steps = player(root, { label: "Step", interval: 1.3, onChange: () => (view.dirty = true) });
  const say = caption(root);
  legend(root, [["s2", "Changes in this step"], ["s1", "The ball that looks around, and what it finds"]]);
  const numbers = readouts(root, { every: "Pairs without the grid", near: "Pairs with the grid", rounds: "Rounds to sum up" });
  const bar = controls(root);
  iconButton(bar, "dice", "Other places", () => place());
  let seed = 3;
  let [balls, cells, rows, starts, order, counts] = [[], [], [], [], [], []];
  let who = 0;
  let last = 0;
  let shape = {};

  const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;

  function place() {
    balls = [];
    for (let tries = 0; balls.length < BALLS && tries < 5000; tries++) {
      const at = [0, 1].map(() => RADIUS + (SIDE - 2 * RADIUS) * random());
      if (balls.every((b) => Math.hypot(b[0] - at[0], b[1] - at[1]) > 1.6 * RADIUS)) balls.push(at);
    }
    cells = balls.map(([x, y]) => Math.floor(x) + SIDE * Math.floor(y));
    const sort = new CellSort(Uint32Array.from(cells), CELLS);
    rows = Array.from({ length: sort.rounds + 1 }, (_, i) => sort.round(i));
    [counts, starts, order] = [rows[0], sort.starts(), sort.order()];
    sort.free();
    who = Math.max(0, cells.findIndex((cell) => around(cell).length === 9));
    // The balls, the rounds with the counts, the starts, the list, and a look around.
    last = rows.length + 3;
    const near = balls.reduce((sum, _, i) => sum + candidates(i).filter((j) => j > i).length, 0);
    numbers.set({ every: (balls.length * (balls.length - 1)) / 2, near, rounds: rows.length - 1 });
    steps.setMax(last);
    view.dirty = true;
  }

  function around(cell) {
    const [x, y] = [cell % SIDE, Math.floor(cell / SIDE)];
    const out = [];
    for (let j = Math.max(0, y - 1); j <= Math.min(SIDE - 1, y + 1); j++) {
      for (let i = Math.max(0, x - 1); i <= Math.min(SIDE - 1, x + 1); i++) out.push(i + SIDE * j);
    }
    return out;
  }

  const candidates = (i) => around(cells[i]).flatMap((c) => Array.from(order.slice(starts[c], starts[c] + counts[c]))).filter((j) => j !== i);
  const touches = (i, j) => Math.hypot(balls[i][0] - balls[j][0], balls[i][1] - balls[j][1]) < 2 * RADIUS;

  /** The grid on the left and the lists on the right, or below on a phone. */
  function layout() {
    const wide = view.width > 700;
    const size = wide ? Math.min(330, 0.36 * view.width) : Math.min(260, view.width - 40);
    const left = wide ? 12 : (view.width - size) / 2;
    const [x, y] = wide ? [left + size + 94, 12] : [8, size + 34];
    const w = Math.min(38, (view.width - x - 8) / CELLS);
    const line = 41;
    setHeight(view, Math.max(size + 24, y + (rows.length + 2.6) * line));
    return (shape = { wide, size, left, top: 12, unit: size / SIDE, x, y, w, line });
  }

  function drawGrid(c, { looks, near, found, counting }) {
    const { size, left, top, unit } = shape;
    for (let i = 0; i < CELLS; i++) {
      const [a, b] = [left + (i % SIDE) * unit, top + Math.floor(i / SIDE) * unit];
      box(c, a, b, unit, unit, { fill: near.includes(i) ? fade(colors.s1, 0.14) : null, stroke: colors.line, line: 1, radius: 0 });
      letters(c, i, a + 9, b + 9, { size: 10, color: colors.muted, weight: 500 });
    }
    balls.forEach(([x, y], i) => {
      const at = [left + x * unit, top + y * unit];
      const on = looks && i === who;
      c.beginPath();
      c.arc(...at, RADIUS * unit, 0, 2 * Math.PI);
      c.fillStyle = on ? colors.s1 : found.includes(i) ? fade(colors.s1, touches(who, i) ? 0.6 : 0.25) : fade(colors.muted, 0.25);
      c.fill();
      c.lineWidth = 1.5;
      c.strokeStyle = on || found.includes(i) ? colors.s1 : colors.muted;
      c.stroke();
      letters(c, i, ...at, { size: 0.3 * unit, color: on ? "#fff" : colors.ink });
    });
    for (let i = 0; i < CELLS && counting; i++) {
      if (!counts[i]) continue;
      const [a, b] = [left + (i % SIDE) * unit, top + Math.floor(i / SIDE) * unit];
      box(c, a + unit - 26, b + unit - 19, 24, 17, { fill: colors.s2 });
      letters(c, `+${counts[i]}`, a + unit - 14, b + unit - 10, { size: 12, color: "#fff", weight: 700 });
    }
    box(c, left, top, size, size, { stroke: colors.muted, line: 1.5, radius: 0 });
  }

  function draw() {
    const { x, y, w, line, wide } = layout();
    const c = view.context;
    const { step } = steps;
    const sums = rows.length - 1;
    const looks = step === last;
    const near = looks ? around(cells[who]) : [];
    const found = looks ? candidates(who) : [];
    const tone = looks ? colors.s1 : colors.s2;
    view.clear();
    drawGrid(c, { looks, near, found, counting: step === 1 });

    const top = (at) => y + (at + 0.55) * line;
    const row = (at, words, values, on = () => false) => {
      if (wide) letters(c, words, x - 10, top(at) + 13, { size: 12, align: "right", color: colors.muted });
      else letters(c, words, x, top(at) - 7, { size: 11, align: "left", color: colors.muted });
      values.forEach((value, i) => {
        box(c, x + i * w + 1, top(at), w - 2, 26, { fill: on(i) ? fade(tone, 0.3) : null, stroke: on(i) ? tone : colors.line, radius: 3 });
        letters(c, value, x + (i + 0.5) * w, top(at) + 13, { size: Math.min(14, 0.52 * w) });
      });
    };
    if (wide) letters(c, "Cell", x - 10, y + 8, { size: 12, align: "right", color: colors.muted });
    for (let i = 0; i < CELLS; i++) letters(c, i, x + (i + 0.5) * w, y + (wide ? 8 : 0), { size: Math.min(10, 0.52 * w), color: colors.muted, weight: 500 });
    if (step > 0) row(0, "Balls", counts, (i) => step === 1 && counts[i] > 0);
    for (let r = 1; r <= Math.min(sums, step - 1); r++) {
      const [reach, now] = [2 ** (r - 1), step === r + 1];
      row(r, `Round ${r}`, rows[r], (i) => now && i >= reach);
      for (let i = reach; i < CELLS && now; i++) {
        stroke(c, [[x + (i - reach + 0.5) * w, top(r - 1) + 27], [x + (i + 0.5) * w, top(r) - 1]], fade(colors.s2, 0.8), 1.2);
      }
    }
    if (step >= sums + 2) row(sums + 1, "Start", starts, (i) => (looks ? near.includes(i) : step === sums + 2));
    if (step >= sums + 3) {
      const list = Array.from(order);
      row(sums + 2, "List", list, (i) => !looks || near.includes(cells[list[i]]));
      for (let i = 1; i < list.length; i++) {
        if (cells[list[i]] !== cells[list[i - 1]]) stroke(c, [[x + i * w, top(sums + 2) - 3], [x + i * w, top(sums + 2) + 29]], mix(colors.muted, colors.ink, 0.5), 2);
      }
    }
    say(words(step, sums, found));
  }

  function words(step, sums, found) {
    if (step === 0) return `${balls.length} balls. A cell of the grid is a bit wider than a ball, so two balls can only touch if their cells are neighbors.`;
    if (step === 1) return "Count. All balls work at the same time, and each one adds 1 to the number of its cell.";
    if (step <= sums + 1) {
      return `Sum up, round ${step - 1}. All cells work at the same time, and each one adds the number that is ${2 ** (step - 2)} to its left. ${step === sums + 1 ? "Now each cell knows how many balls are in it and in all cells before it." : ""}`;
    }
    if (step === sums + 2) return "Take away the own balls of the cell, and the sum is the place in the list where they start.";
    if (step === sums + 3) return "Hand out. Every ball takes the next free place of its cell and writes its number there. A thick line is between two cells.";
    return `Ball ${who} only looks at the balls of the cells around it: ${found.length} instead of ${balls.length - 1}. It touches ${found.filter((j) => touches(who, j)).length} of them. Tap another ball.`;
  }

  view.canvas.addEventListener("click", (event) => {
    const [px, py] = pointer(view, event);
    const hit = balls.findIndex(([x, y]) => Math.hypot(shape.left + x * shape.unit - px, shape.top + y * shape.unit - py) < RADIUS * shape.unit + 3);
    if (hit < 0) return;
    who = hit;
    steps.go(last);
  });

  place();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
