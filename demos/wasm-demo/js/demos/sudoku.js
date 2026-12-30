// Sudoku by trying and taking back. Forced digits and guesses have different colors.

import { barChart } from "../chart.js";
import { colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, player, readouts } from "../ui.js";
import { groups, letters, pointer, setHeight, sheet, stroke } from "../flat.js";

const PUZZLES = {
  easy: ["Easy", "530070000600195000098000060800060003400803001700020006060000280000419005000080079"],
  medium: ["Medium", "000260701680070090190004500820100040004602900050003028009300074040050036703018000"],
  hard: ["Hard", "800000000003600000070090200050007000000045700000100030001000068008500010090000400"],
  trap: ["A trap for row by row", "000000000000003085001020000000507000004000100090000000500000073002010000000040009"],
  empty: ["Empty, for your own", "0".repeat(81)],
};
const KEEP = 2000;
const [PLACE, DEAD_END, TAKE_BACK] = [0, 1, 2];
const count = (x) => x.toLocaleString("en");
const digitsOf = (bits) => [1, 2, 3, 4, 5, 6, 7, 8, 9].filter((digit) => (bits >> digit) & 1);
const list = (items) => (items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`);
const name = (cell) => `row ${Math.floor(cell / 9) + 1}, column ${(cell % 9) + 1}`;

export function mount(root, { SudokuSearch, sudokuConflict, sudokuDigits }) {
  const order = choice(root, "Next cell", [["few", "Cell with the fewest digits first"], ["rows", "Row by row"]], "few", () => solve());
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const view = sheet(left, "A Sudoku grid. Small digits show what still fits into an empty cell");
  view.canvas.tabIndex = 0;
  legend(left, [["ink", "Given"], ["s1", "Only this digit fits"], ["s2", "A guess"], ["bad", "Nothing fits"]]);

  const steps = player(right, { label: "Step", interval: 0.16, onChange: () => show() });
  const say = caption(right);
  const numbers = readouts(right, { empty: "Empty cells", guesses: "Open guesses", back: "Taken back" });
  const chart = barChart(right, { title: "Digits written until the grid is full", format: count });
  const bar = controls(root);
  const puzzle = bar.select("Puzzle", Object.entries(PUZZLES).map(([id, [title]]) => [id, title]), "easy", () => {
    given = Array.from(PUZZLES[puzzle.value][1], Number);
    chosen = null;
    solve();
  });
  const keys = h("div", { class: "examples", role: "group", "aria-label": "Digit for the chosen cell" },
    h("span", {}, "Chosen cell:"),
    ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((digit) => h("button", { type: "button", onclick: () => write(digit) }, String(digit))),
    h("button", { type: "button", onclick: () => write(0) }, "Empty"));
  root.append(keys);

  let given = Array.from(PUZZLES.easy[1], Number);
  let found = {};
  let film = [];
  let now = null;
  let chosen = null;
  let place = { left: 0, side: 1 };
  let dirty = true;

  function solve(quiet = false) {
    const cells = Uint8Array.from(given);
    for (const id of ["few", "rows"]) {
      const search = new SudokuSearch(cells, id === "rows", KEEP);
      found[id] = { outcome: search.outcome, placed: search.placed, back: search.takenBack, steps: groups(search.steps(), 4) };
      search.free();
    }
    chart.update([["few", "Fewest first"], ["rows", "Row by row"]].map(([id, title]) => {
      const { outcome, placed } = found[id];
      const value = sudokuConflict(cells) >= 0 ? NaN : placed;
      return { name: outcome === "gave up" ? `${title}, gave up` : title, value, color: id === "few" ? "s1" : "s3", active: id === order.value };
    }));
    film = found[order.value].steps;
    if (!quiet) steps.restart();
    steps.setMax(film.length, quiet ? 0 : undefined);
    show();
  }

  /** The grid after some steps, with the kind of each digit. */
  function replay(length) {
    const grid = Uint8Array.from(given);
    const guessed = new Set();
    let digits = null;
    for (const [event, cell, digit] of film.slice(0, length)) {
      digits = null;
      if (event === PLACE) {
        digits = sudokuDigits(grid)[cell];
        grid[cell] = digit;
        if (digitsOf(digits).length > 1) guessed.add(cell);
      } else if (event === TAKE_BACK) {
        grid[cell] = 0;
        guessed.delete(cell);
      }
    }
    return { grid, guessed, digits, fits: sudokuDigits(grid), step: length ? film[length - 1] : null };
  }

  function show() {
    now = replay(steps.step);
    const past = film.slice(0, steps.step);
    numbers.set({
      empty: now.grid.filter((digit) => !digit).length,
      guesses: now.guessed.size,
      back: past.filter(([event]) => event === TAKE_BACK).length,
    });
    say(explain());
    dirty = true;
  }

  function explain() {
    const { outcome, placed, back } = found[order.value];
    const wrong = sudokuConflict(Uint8Array.from(given));
    if (wrong >= 0) return `The ${given[wrong]} in ${name(wrong)} is there twice. No solution can fix that.`;
    if (!now.step) {
      if (!film.length) return "The grid is full.";
      return `${given.filter(Boolean).length} digits are given. The small ones show what still fits into each empty cell.`;
    }
    if (steps.step === film.length) {
      const more = film.length === KEEP ? ` The picture stops after ${count(KEEP)} steps.` : "";
      if (outcome === "solved") return `${more ? "The search goes on and finds the solution" : "Solved"}: ${count(placed)} digits written, ${count(back)} of them taken back.${more}`;
      if (outcome === "impossible") return `This grid has no solution. Every way was tried.${more}`;
      return `After ${count(placed)} digits, the page gives up.${more}`;
    }
    const [event, cell, digit] = now.step;
    if (event === DEAD_END) return `Dead end: nothing fits into ${name(cell)}. One of the guesses before was wrong.`;
    if (event === TAKE_BACK) return `Take the ${digit} in ${name(cell)} back.`;
    const fits = digitsOf(now.digits);
    if (fits.length === 1) return `Only ${digit} fits into ${name(cell)}. Its row, column and block have all the others.`;
    const again = digit > fits[0] ? "Go on with" : "Try";
    const why = order.value === "few" ? `${list(fits)} fit into ${name(cell)}, and no empty cell has fewer.` : `The next empty cell is ${name(cell)}, and ${list(fits)} fit.`;
    return `${why} ${again} ${digit}.`;
  }

  function draw() {
    const c = view.context;
    const side = Math.min(50, (view.width - 8) / 9);
    setHeight(view, 9 * side + 8);
    place = { left: (view.width - 9 * side) / 2, side };
    const at = (i) => [place.left + (i % 9) * side, 4 + Math.floor(i / 9) * side];
    const { grid, guessed, fits, step } = now;
    const wrong = sudokuConflict(grid);
    view.clear();

    for (let i = 0; i < 81; i++) {
      const [x, y] = at(i);
      const block = (Math.floor(i / 27) + Math.floor((i % 9) / 3)) % 2;
      const dead = !grid[i] && !fits[i];
      c.fillStyle = dead || i === wrong ? fade(colors.bad, 0.45) : given[i] ? mix(colors.stage, colors.shape, 0.38) : block ? mix(colors.stage, colors.shape, 0.1) : colors.stage;
      c.fillRect(x, y, side, side);
      if (grid[i]) {
        letters(c, String(grid[i]), x + side / 2, y + side / 2, { size: 0.56 * side, weight: given[i] ? 700 : 600, color: given[i] ? colors.ink : guessed.has(i) ? colors.s2 : colors.s1 });
        continue;
      }
      for (const digit of digitsOf(fits[i])) {
        const only = (fits[i] & (fits[i] - 1)) === 0;
        letters(c, String(digit), x + side * (0.2 + 0.3 * ((digit - 1) % 3)), y + side * (0.2 + 0.3 * Math.floor((digit - 1) / 3)), {
          size: Math.max(8, 0.24 * side), weight: only ? 800 : 500, color: only ? colors.s1 : colors.muted,
        });
      }
    }
    for (let k = 0; k <= 9; k++) {
      const [thick, color] = k % 3 ? [1, colors.line] : [2.5, colors.ink];
      const [a, b] = [place.left + k * side, 4 + k * side];
      stroke(c, [[a, 4], [a, 4 + 9 * side]], color, thick);
      stroke(c, [[place.left, b], [place.left + 9 * side, b]], color, thick);
    }
    const frame = (i, color) => {
      const [x, y] = at(i);
      c.strokeStyle = color;
      c.lineWidth = 3.5;
      c.strokeRect(x + 1, y + 1, side - 2, side - 2);
    };
    if (step) frame(step[1], step[0] === DEAD_END ? colors.bad : step[0] === TAKE_BACK ? colors.muted : guessed.has(step[1]) ? colors.s2 : colors.s1);
    if (chosen !== null) frame(chosen, colors.s3);
  }

  /** Changes a given digit. The search starts again and waits. */
  function write(digit) {
    if (chosen === null) return say("Click a cell first.");
    given[chosen] = digit;
    solve(true);
  }

  const { canvas } = view;
  canvas.style.cursor = "pointer";
  canvas.addEventListener("click", (event) => {
    const [x, y] = pointer(view, event);
    const [column, row] = [Math.floor((x - place.left) / place.side), Math.floor((y - 4) / place.side)];
    if (column < 0 || column > 8 || row < 0 || row > 8) return;
    chosen = row * 9 + column === chosen ? null : row * 9 + column;
    dirty = true;
  });
  canvas.addEventListener("keydown", (event) => {
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -9, ArrowDown: 9 }[event.key];
    const erase = ["Backspace", "Delete", "0", " "].includes(event.key);
    if (!by && !erase && !/^[1-9]$/.test(event.key)) return;
    event.preventDefault();
    if (!by) return write(erase ? 0 : Number(event.key));
    chosen = ((chosen ?? 40) + by + 81) % 81;
    dirty = true;
  });

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
