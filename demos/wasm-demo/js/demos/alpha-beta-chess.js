// Chess on a small board. The computer looks a few moves ahead, with and without skipping.

import { barChart } from "../chart.js";
import { caption, choice, controls, h, readouts } from "../ui.js";

const POSITIONS = [["fork", "One move for two"], ["mate", "Win at once"], ["start", "Start of a game"]];
const PIECES = ["", "♟", "♞", "♝", "♜", "♛", "♚"];
const NAMES = ["empty", "pawn", "knight", "bishop", "rook", "queen", "king"];
const KING = 6;
const count = (x) => x.toLocaleString("en");
const square = (i) => `${"abcde"[i % 5]}${5 - Math.floor(i / 5)}`;

export function mount(root, { MiniChessLab }) {
  const position = choice(root, "Position", POSITIONS, "fork", () => load());
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const board = h("div", { class: "chess", role: "group", "aria-label": "Chess board with 5 by 5 squares" });
  const squares = Array.from({ length: 25 }, (_, i) => h("button", { type: "button", onclick: () => pick(i) }));
  board.append(...squares);
  left.append(board);

  const say = caption(right);
  const bar = controls(right);
  const depth = bar.slider("Moves to look ahead", { min: 1, max: 4, value: 3 }, () => think());
  bar.button("Make the best move", () => {
    if (best.from >= 0) move(best.from, best.to);
  });
  bar.button("Start again", () => load());
  const numbers = readouts(right, { turn: "To move", score: "White is ahead by", best: "Best move" });
  const chart = barChart(right, { title: "Positions that the search looks at", format: count });

  const lab = new MiniChessLab("fork");
  let pieces = [];
  let white = true;
  let chosen = -1;
  let best = { from: -1, to: -1 };

  function load() {
    lab.setPreset(position.value);
    chosen = -1;
    think();
  }

  function move(from, to) {
    const done = lab.makeMove(from, to);
    chosen = -1;
    if (done) think();
    else show();
    return done;
  }

  function pick(i) {
    if (chosen >= 0 && chosen !== i && move(chosen, i)) return;
    chosen = chosen !== i && pieces[i] * (white ? 1 : -1) > 0 ? i : -1;
    show();
  }

  function think() {
    ({ board: pieces, white } = JSON.parse(lab.boardJson()));
    const winner = [1, -1].find((side) => !pieces.includes(-KING * side));
    if (winner) {
      best = { from: -1, to: -1 };
      numbers.set({ turn: "–", score: "–", best: "–" });
      say(`${winner > 0 ? "White" : "Black"} has taken the king and wins.`);
      return show();
    }
    const found = JSON.parse(lab.searchJson(depth.value, false));
    best = found;
    const sure = Math.abs(found.score) > 9000;
    numbers.set({
      turn: white ? "White" : "Black",
      score: sure ? (found.score > 0 ? "the game" : "nothing, Black wins") : `${(found.score / 100).toFixed(1).replace("-", "−")} pawns`,
      best: `${square(found.from)} to ${square(found.to)}`,
    });
    chart.update([
      { name: "Alpha-beta", value: found.nodes_ab, color: "s1", active: true },
      { name: "All moves", value: found.nodes_raw, color: "shape" },
    ]);
    const taken = NAMES[Math.abs(pieces[found.to])];
    say(`Looking ${depth.value === 1 ? "one move" : `${depth.value} moves`} ahead, the best move is the ${NAMES[Math.abs(pieces[found.from])]} from ${square(found.from)} to ${square(found.to)}${taken === "empty" ? "" : `, where it takes the ${taken}`}.${sure ? ` ${found.score > 0 ? "White" : "Black"} will win.` : ""}`);
    show();
  }

  function show() {
    squares.forEach((el, i) => {
      const piece = pieces[i];
      const color = piece > 0 ? "white" : "black";
      el.textContent = PIECES[Math.abs(piece)];
      el.className = [piece ? color : "", i === chosen ? "chosen" : "", i === best.from || i === best.to ? "best" : ""].join(" ").trim();
      el.setAttribute("aria-label", `${square(i)}, ${piece ? `${color} ` : ""}${NAMES[Math.abs(piece)]}`);
    });
  }

  root.append(h("p", { class: "note" }, "The orange squares show the best move. Click a piece and then a square to make another one."));
  load();
  return { frame() {}, redraw() {} };
}
