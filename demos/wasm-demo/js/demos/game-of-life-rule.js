// A small Game of Life with the number of living neighbors in every cell, and what happens next.

import { colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, readouts } from "../ui.js";
import { box, letters, pointer, setHeight, sheet } from "../flat.js";

const [COLUMNS, ROWS] = [18, 11];
const SHAPES = {
  blinker: { name: "Blinker", cells: [[8, 5], [9, 5], [10, 5]] },
  glider: { name: "Glider", cells: [[5, 2], [6, 3], [4, 4], [5, 4], [6, 4]] },
  block: { name: "Block", cells: [[8, 4], [9, 4], [8, 5], [9, 5]] },
  pentomino: { name: "R-pentomino", cells: [[9, 4], [10, 4], [8, 5], [9, 5], [9, 6]] },
};

/** What a cell does next, as the end of a sentence. */
const FATE = {
  born: () => "is born, because it has exactly 3 living neighbors.",
  stays: (n) => `stays alive with ${n} living neighbors.`,
  dies: (n) => (n < 2 ? `dies, because ${n ? "only 1 neighbor is" : "no neighbor is"} alive.` : `dies, because ${n} living neighbors are too many.`),
};

export function mount(root, { GameOfLifeLab }) {
  const shape = choice(root, "Pattern", Object.entries(SHAPES).map(([id, { name }]) => [id, name]), "blinker", () => load());
  const view = sheet(root, "A grid of cells. Each one shows the number of its living neighbors");
  view.canvas.tabIndex = 0;
  legend(root, [["s1", "Alive, and stays"], ["bad", "Alive, and dies"], ["s3", "Dead, and is born"]]);
  const say = caption(root);
  const bar = controls(root);
  bar.button("Next generation", () => step());
  const play = bar.button("Play", () => {
    running = !running;
    play.textContent = running ? "Pause" : "Play";
  });
  bar.button("Clear", () => {
    life.clear();
    read();
  });
  const numbers = readouts(root, { generation: "Generation", alive: "Alive", born: "Born next", dies: "Die next" });

  const life = new GameOfLifeLab(COLUMNS, ROWS);
  let cells = [];
  let counts = [];
  let chosen = null;
  let running = false;
  let wait = 0;
  let dirty = true;
  let place = { left: 0, top: 0, side: 1 };

  const fate = (i) => {
    const n = counts[i];
    if (cells[i]) return n === 2 || n === 3 ? "stays" : "dies";
    return n === 3 ? "born" : "";
  };

  function read() {
    cells = life.cells();
    counts = life.neighbors();
    const all = Array.from(cells, (_, i) => fate(i));
    const count = (what) => all.filter((f) => f === what).length;
    numbers.set({ generation: life.generation(), alive: life.alive(), born: count("born"), dies: count("dies") });
    explain();
    dirty = true;
  }

  function explain() {
    if (chosen === null) return say("Move over a cell to see what will happen to it. Click it to change it.");
    const [n, what] = [counts[chosen], fate(chosen)];
    if (what) return say(`This ${cells[chosen] ? "living" : "dead"} cell ${FATE[what](n)}`);
    say(`This dead cell stays dead: it has ${n} living ${n === 1 ? "neighbor" : "neighbors"}, and it needs exactly 3.`);
  }

  function load() {
    life.clear();
    for (const [x, y] of SHAPES[shape.value].cells) life.setCell(x, y, true);
    read();
  }

  function step() {
    life.step(1);
    read();
  }

  function draw() {
    const c = view.context;
    const side = Math.min(44, (view.width - 8) / COLUMNS);
    setHeight(view, side * ROWS + 8);
    place = { left: (view.width - side * COLUMNS) / 2, top: 4, side };
    view.clear();
    const quiet = mix(colors.stage, colors.shape, 0.16);
    for (let i = 0; i < COLUMNS * ROWS; i++) {
      const [x, y] = [place.left + (i % COLUMNS) * side, place.top + Math.floor(i / COLUMNS) * side];
      const what = fate(i);
      const color = { stays: colors.s1, dies: colors.bad, born: colors.s3 }[what];
      box(c, x + 1, y + 1, side - 2, side - 2, { fill: cells[i] ? color : what ? fade(color, 0.16) : quiet });
      if (what === "born") box(c, x + 2.5, y + 2.5, side - 5, side - 5, { stroke: color, line: 2, radius: 3 });
      if (counts[i] || cells[i]) {
        letters(c, String(counts[i]), x + side / 2, y + side / 2, {
          color: cells[i] ? "#fff" : what ? colors.ink : colors.muted,
          size: Math.min(16, 0.52 * side), weight: what ? 700 : 500,
        });
      }
    }
    if (chosen === null) return;
    // The eight neighbors of the cell under the pointer. They continue on the other side of the grid.
    const [column, row] = [chosen % COLUMNS, Math.floor(chosen / COLUMNS)];
    for (const k of [0, 1, 2, 3, 5, 6, 7, 8, 4]) {
      const [x, y] = [(column + (k % 3) - 1 + COLUMNS) % COLUMNS, (row + Math.floor(k / 3) - 1 + ROWS) % ROWS];
      const style = k === 4 ? { stroke: colors.ink, line: 3 } : { stroke: colors.s2, line: 1.5 };
      box(c, place.left + x * side, place.top + y * side, side, side, { ...style, radius: 5 });
    }
  }

  function cellAt(event) {
    const [x, y] = pointer(view, event);
    const [column, row] = [Math.floor((x - place.left) / place.side), Math.floor((y - place.top) / place.side)];
    return column >= 0 && column < COLUMNS && row >= 0 && row < ROWS ? row * COLUMNS + column : null;
  }

  function choose(cell) {
    if (cell === chosen) return;
    chosen = cell;
    explain();
    dirty = true;
  }

  function flip(cell) {
    if (cell === null) return;
    life.setCell(cell % COLUMNS, Math.floor(cell / COLUMNS), !cells[cell]);
    read();
  }

  const { canvas } = view;
  canvas.style.cursor = "pointer";
  canvas.addEventListener("pointermove", (event) => choose(cellAt(event)));
  canvas.addEventListener("pointerleave", () => choose(null));
  canvas.addEventListener("click", (event) => {
    choose(cellAt(event));
    flip(chosen);
  });
  canvas.addEventListener("keydown", (event) => {
    const move = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
    if (!move && event.key !== " " && event.key !== "Enter") return;
    event.preventDefault();
    const now = chosen ?? Math.floor((COLUMNS * ROWS) / 2);
    if (!move) return flip(now);
    const [column, row] = [(now % COLUMNS) + move[0], Math.floor(now / COLUMNS) + move[1]];
    choose(((row + ROWS) % ROWS) * COLUMNS + ((column + COLUMNS) % COLUMNS));
  });

  root.append(h("p", { class: "note" }, "The edges are connected: the left neighbor of a cell at the left edge is at the right edge."));
  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running && (wait += dt) > 0.6) {
        wait = 0;
        step();
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
