// Sudoku constraint-propagation + MRV backtracking solver demo.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["easy", "Easy"],
  ["medium", "Medium"],
  ["hard", "Hard"],
];

export function mount(root, { sudokuSolveJson }) {
  let showSolved = false;
  let data = JSON.parse(sudokuSolveJson("easy"));

  const pick = choice(root, "Sudoku difficulty", PRESETS, "easy", (p) => {
    data = JSON.parse(sudokuSolveJson(p));
    showSolved = false;
    render();
  });

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const boardEl = h("div", {
    role: "grid",
    "aria-label": "Sudoku 9x9 grid",
    style: "display: grid; grid-template-columns: repeat(9, minmax(26px, 38px)); border: 2px solid var(--text); width: fit-content; border-radius: 4px; overflow: hidden;",
  });
  left.append(boardEl);

  const say = caption(right);
  const stats = readouts(right, {
    difficulty: "Preset",
    status: "Solver status",
    nodes: "Nodes explored",
    backtracks: "Backtracks",
  });
  const bar = controls(right);
  bar.button("Solve with MRV", () => {
    showSolved = true;
    render();
  });
  bar.button("Show puzzle", () => {
    showSolved = false;
    render();
  });
  const chartCanvas = stage(right, "Histogram of digits 1 to 9 currently placed in the Sudoku grid.", "wide");
  chartCanvas.style.maxHeight = "110px";
  const chartView = new View(chartCanvas, { flat: true });

  function drawChart(board) {
    chartView.dirty = false;
    const c = chartView.context;
    const w = chartView.width;
    const ht = chartView.height;
    chartView.clear();
    const counts = new Array(10).fill(0);
    board.forEach((v) => { if (v >= 1 && v <= 9) counts[v] += 1; });
    const padL = 16, padR = 16, padB = 22, padT = 18;
    const cw = (w - padL - padR) / 9;
    const mh = ht - padT - padB;
    c.font = "600 10px system-ui, sans-serif";
    c.fillStyle = colors.ink;
    c.fillText("Digit counts (9 each when solved)", padL, 12);
    for (let d = 1; d <= 9; d++) {
      const bh = (counts[d] / 9) * mh;
      const x = padL + (d - 1) * cw;
      c.fillStyle = counts[d] === 9 ? "#0d9488" : "#2563ebcc";
      c.fillRect(x + 3, padT + mh - bh, cw - 6, bh);
      c.fillStyle = colors["ink-2"];
      c.textAlign = "center";
      c.fillText(String(d), x + cw * 0.5, ht - 7);
    }
    c.textAlign = "left";
  }

  function render() {
    stats.set({
      difficulty: pick.value,
      status: showSolved ? (data.solved ? "SOLVED" : "No solution") : "Unsolved",
      nodes: String(data.nodes),
      backtracks: String(data.backtracks),
    });
    drawChart(showSolved ? data.solved_board : data.initial);
    boardEl.replaceChildren();
    for (let i = 0; i < 81; i++) {
      const r = Math.floor(i / 9);
      const col = i % 9;
      const given = data.initial[i];
      const val = showSolved ? data.solved_board[i] : given;
      const bt = r % 3 === 0 && r > 0 ? "2px solid var(--text)" : "1px solid var(--border)";
      const bl = col % 3 === 0 && col > 0 ? "2px solid var(--text)" : "1px solid var(--border)";
      const cell = h(
        "div",
        {
          style: `aspect-ratio: 1; display: flex; align-items: center; justify-content: center; font-size: 0.95rem; font-weight: ${given ? "700" : "500"}; border-top: ${bt}; border-left: ${bl}; background: ${given ? "var(--card)" : "transparent"}; color: ${given ? "var(--text)" : "#2563eb"};`,
        },
        val > 0 ? String(val) : "",
      );
      boardEl.append(cell);
    }
  }

  say("Minimum Remaining Values (MRV) always branches on the empty cell with the fewest legal digits, solving even hard grids in milliseconds.");
  render();
  return { redraw: () => drawChart(showSolved ? data.solved_board : data.initial), frame() { if (chartView.dirty) drawChart(showSolved ? data.solved_board : data.initial); } };
}
