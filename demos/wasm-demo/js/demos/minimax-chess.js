// 5x5 Gardner Mini-Chess with interactive minimax alpha-beta pruning comparison.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["fork-tactic", "Fork tactic"],
  ["mate-in-2", "Mate in 2"],
  ["start", "Opening"],
];

const GLYPHS = {
  1: "♙", 2: "♘", 3: "♗", 4: "♖", 5: "♕", 6: "♔",
  [-1]: "♟", [-2]: "♞", [-3]: "♝", [-4]: "♜", [-5]: "♛", [-6]: "♚",
};

export function mount(root, { MiniChessLab }) {
  const lab = new MiniChessLab("fork-tactic");
  let selected = -1;
  let lastBest = { from: -1, to: -1 };

  const pick = choice(root, "Position preset", PRESETS, "fork-tactic", (p) => {
    lab.setPreset(p);
    selected = -1;
    lastBest = { from: -1, to: -1 };
    render();
    runSearch(false);
  });

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const boardEl = h("div", {
    role: "grid",
    "aria-label": "5x5 Mini-Chess board",
    style: "display: grid; grid-template-columns: repeat(5, minmax(46px, 68px)); gap: 0; border: 2px solid var(--border); width: fit-content; border-radius: 6px; overflow: hidden;",
  });
  left.append(boardEl);

  const say = caption(right);
  const stats = readouts(right, {
    turn: "Side to move",
    score: "Eval score",
    ab: "Alpha-beta nodes",
    raw: "Raw minimax nodes",
    saved: "Pruned",
  });
  const bar = controls(right);
  const depth = bar.slider("Search depth", { min: 1, max: 3, value: 3 }, () => runSearch(false));
  bar.button("AI play best", () => runSearch(true));
  bar.button("Reset position", () => {
    lab.setPreset(pick.value);
    selected = -1;
    lastBest = { from: -1, to: -1 };
    render();
    runSearch(false);
  });
  const chartCanvas = stage(right, "Bar chart comparing alpha-beta pruned node count against raw minimax node count.", "wide");
  chartCanvas.style.maxHeight = "110px";
  const chartView = new View(chartCanvas, { flat: true });
  let lastNodes = { ab: 1, raw: 1 };

  function drawChart() {
    chartView.dirty = false;
    const c = chartView.context;
    const w = chartView.width;
    const ht = chartView.height;
    chartView.clear();
    const maxN = Math.max(1, lastNodes.ab, lastNodes.raw);
    const padL = 78, padR = 16;
    const pw = Math.max(40, w - padL - padR);
    c.font = "600 10.5px system-ui, sans-serif";
    c.fillStyle = colors.ink;
    c.textAlign = "right";
    c.fillText("Alpha-beta", padL - 8, 34);
    c.fillStyle = "#0d9488";
    c.fillRect(padL, 20, Math.max(4, (lastNodes.ab / maxN) * pw), 20);
    c.fillStyle = colors.ink;
    c.fillText("Raw minimax", padL - 8, 68);
    c.fillStyle = "#94a3b8";
    c.fillRect(padL, 54, Math.max(4, (lastNodes.raw / maxN) * pw), 20);
    c.textAlign = "left";
    c.fillStyle = colors["ink-2"];
    c.fillText(`${lastNodes.ab} vs ${lastNodes.raw} nodes`, padL, ht - 10);
  }

  function runSearch(playBest) {
    const res = JSON.parse(lab.searchJson(depth.value, playBest));
    lastBest = { from: res.from, to: res.to };
    lastNodes = { ab: res.nodes_ab, raw: res.nodes_raw || res.nodes_ab };
    drawChart();
    const savedPct = res.nodes_raw > 0
      ? `${(((res.nodes_raw - res.nodes_ab) / res.nodes_raw) * 100).toFixed(0)}%`
      : "n/a";
    stats.set({
      turn: res.white ? "White" : "Black",
      score: `${res.score >= 0 ? "+" : ""}${(res.score / 100).toFixed(2)}`,
      ab: String(res.nodes_ab),
      raw: res.nodes_raw > 0 ? String(res.nodes_raw) : "n/a",
      saved: savedPct,
    });
    render();
  }

  function render() {
    const data = JSON.parse(lab.boardJson());
    boardEl.replaceChildren();
    data.board.forEach((piece, sq) => {
      const r = Math.floor(sq / 5);
      const col = sq % 5;
      const dark = (r + col) % 2 === 1;
      const isSel = sq === selected;
      const isHint = sq === lastBest.from || sq === lastBest.to;
      const bg = isSel
        ? "#f59e0b88"
        : isHint
          ? "#0d948855"
          : dark
            ? "#94a3b866"
            : "#f8fafc";
      const cell = h(
        "button",
        {
          type: "button",
          "aria-label": `Square ${r + 1},${col + 1}`,
          style: `aspect-ratio: 1; font-size: clamp(1.5rem, 4vw, 2.2rem); border: 0; cursor: pointer; background: ${bg}; color: #0f172a; display: flex; align-items: center; justify-content: center; padding: 0;`,
          onclick: () => {
            if (selected === -1) {
              if (piece !== 0) {
                selected = sq;
                render();
              }
            } else if (selected === sq) {
              selected = -1;
              render();
            } else {
              const moved = lab.makeMove(selected, sq);
              selected = -1;
              if (moved) {
                runSearch(false);
              } else {
                render();
              }
            }
          },
        },
        GLYPHS[piece] || "",
      );
      boardEl.append(cell);
    });
  }

  say("Teal highlights show the best minimax move. Click a piece then a destination square, or click AI play best.");
  runSearch(false);
  return { redraw: drawChart, frame() { if (chartView.dirty) drawChart(); } };
}
