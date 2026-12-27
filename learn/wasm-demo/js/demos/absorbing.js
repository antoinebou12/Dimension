// Snakes and ladders: the average number of moves that are left on each square, and played games.

import { View, colors, fade, mix } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";

const LONGEST = 160;
const BIN = 5;

export function mount(root, { BoardGame }) {
  const split = h("div", { class: "pair" });
  const [left, right] = [h("div"), h("div")];
  root.append(split);
  split.append(left, right);
  const board = new View(stage(left, "The board. The color of each square shows how many moves are left on average.", "square"), { flat: true });
  const chart = new View(stage(right, "How many moves a game takes: the exact chances as a line, and played games as bars"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const roll = row.button("Roll the die", () => move());
  const auto = row.button("Play a game", () => {
    playing = !playing;
    if (playing && square === 100) [square, moves] = [0, 0];
    label2();
  });
  row.button("Play 1000 games", () => play(1000));
  const ladders = row.toggle("Ladders", true, () => change());
  const snakes = row.toggle("Snakes", true, () => change());
  const out = readouts(root, { now: "Moves left from here, on average", mean: "Moves of a whole game, on average", played: "Average of the played games", half: "Half of all games are done after" });

  let game = null;
  let steps = [];
  let jumps = [];
  let exact = [];
  let bins = [];
  let [games, sum] = [0, 0];
  let [square, moves, wait] = [0, 0, 0];
  let playing = false;
  let way = [];

  const label2 = () => (auto.textContent = playing ? "Pause" : "Play a game");

  function change() {
    game?.free();
    game = new BoardGame(ladders.checked, snakes.checked, Math.floor(2 ** 32 * Math.random()));
    steps = Array.from(game.steps());
    const flat = game.jumps();
    jumps = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    exact = Array.from(game.arrivals(1000));
    bins = new Array(LONGEST / BIN).fill(0);
    [games, sum, square, moves] = [0, 0, 0, 0];
    way = [];
    let done = 0;
    out.set({ mean: steps[0].toFixed(1), played: "–", half: `${exact.findIndex((p) => (done += p) >= 0.5)} moves` });
    say("The color shows how many moves are left on average. Just before a long ladder there are fewer, and just before a long snake there are more. A square with a ladder or a snake has the color of its other end.");
    show();
  }

  function show() {
    out.set({ now: square === 100 ? "0" : steps[square].toFixed(1) });
    board.dirty = chart.dirty = true;
  }

  function move() {
    if (square === 100) [square, moves] = [0, 0];
    const [die, landed, end] = game.roll(square);
    const before = square;
    way = landed === end ? [before, end] : [before, landed, end];
    square = end;
    moves++;
    const change = steps[before] - steps[end];
    if (end === 100) {
      say(`A ${die}, and the game is over after ${moves} ${moves === 1 ? "move" : "moves"}.`);
      count(moves);
      playing = false;
      label2();
    } else if (landed === before) say(`A ${die} is too much. The last square needs the exact number, so the piece stays.`);
    else if (landed < end) say(`A ${die}, and up the ladder from ${landed} to ${end}. This move is worth ${digits(change, 2)} average moves.`);
    else if (landed > end) say(`A ${die}, and down the snake from ${landed} to ${end}. Now there are ${digits(-change, 2)} more moves to go than before.`);
    else say(`A ${die}: from ${before} to ${end}.`);
    show();
  }

  function count(length) {
    games++;
    sum += length;
    bins[Math.min(bins.length - 1, Math.floor((length - 1) / BIN))]++;
    out.set({ played: `${(sum / games).toFixed(1)} in ${games.toLocaleString("en-US")} ${games === 1 ? "game" : "games"}` });
    chart.dirty = true;
  }

  function play(times) {
    for (const length of game.play(times)) count(length);
    say("The bars come from played games, and the line from the equations. The more games, the closer they get.");
  }

  /** The middle of a square in parts of the board. The numbers run to the right and then back. */
  function place(number) {
    if (number === 0) return [-0.045, 0.95];
    const [r, i] = [Math.floor((number - 1) / 10), (number - 1) % 10];
    return [((r % 2 ? 9 - i : i) + 0.5) / 10, 1 - (r + 0.5) / 10];
  }

  function drawBoard() {
    board.clear();
    const { context: c, width, height } = board;
    const size = Math.min(width - 44, height - 16);
    const [x0, y0] = [(width - size) / 2 + 12, (height - size) / 2];
    const px = (number) => place(number).map((v, k) => [x0, y0][k] + v * size);
    const cell = size / 10;
    const most = Math.max(...steps);
    const ends = new Map(jumps);
    for (let n = 1; n <= 100; n++) {
      const [x, y] = px(n);
      const part = steps[ends.get(n) ?? n] / most;
      c.fillStyle = mix(colors["seq-0"], colors["seq-1"], 0.75 * part);
      c.fillRect(x - cell / 2 + 0.5, y - cell / 2 + 0.5, cell - 1, cell - 1);
      c.font = `${Math.max(9, 0.26 * cell)}px system-ui, sans-serif`;
      c.textAlign = "left";
      c.fillStyle = part > 0.45 ? colors.stage : colors.ink;
      c.globalAlpha = 0.8;
      c.fillText(n, x - cell / 2 + 3, y - cell / 2 + Math.max(10, 0.3 * cell));
      c.globalAlpha = 1;
    }
    for (const [from, to] of jumps) {
      const [[ax, ay], [bx, by]] = [px(from), px(to)];
      const up = to > from;
      c.strokeStyle = up ? colors.s3 : colors.s2;
      c.lineCap = "round";
      c.lineWidth = Math.max(2.5, 0.11 * cell);
      c.beginPath();
      c.moveTo(ax, ay);
      if (up) c.lineTo(bx, by);
      else {
        // A snake is a wave around the straight line.
        const length = Math.hypot(bx - ax, by - ay);
        const [nx, ny] = [-(by - ay) / length, (bx - ax) / length];
        const waves = Math.max(1, Math.round(length / (1.6 * cell)));
        for (let i = 1; i <= 40; i++) {
          const t = i / 40;
          const off = 0.13 * cell * Math.sin(2 * Math.PI * waves * t);
          c.lineTo(ax + (bx - ax) * t + nx * off, ay + (by - ay) * t + ny * off);
        }
      }
      c.stroke();
      c.beginPath();
      c.arc(ax, ay, Math.max(3, 0.13 * cell), 0, 7);
      c.fillStyle = up ? colors.s3 : colors.s2;
      c.fill();
    }
    if (way.length > 1) {
      c.strokeStyle = colors.ink;
      c.lineWidth = 2;
      c.setLineDash([4, 4]);
      c.beginPath();
      way.map(px).forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
      c.stroke();
      c.setLineDash([]);
    }
    const [x, y] = px(square);
    c.beginPath();
    c.arc(x, y, 0.3 * cell, 0, 7);
    c.fillStyle = colors.ink;
    c.fill();
    c.lineWidth = 2.5;
    c.strokeStyle = colors.stage;
    c.stroke();
    board.flush();
  }

  function drawChart() {
    chart.clear();
    // The chance of each group of moves, for the line and for the bars.
    const groups = bins.map((_, i) => exact.slice(i * BIN + 1, (i + 1) * BIN + 1).reduce((a, b) => a + b, 0));
    const high = 1.15 * Math.max(...groups, ...(games > 50 ? bins.map((n) => n / games) : [0]));
    const plot = new Plot(chart, { x: [0, LONGEST], y: [0, high], box: [46, 24, -14, -40] });
    plot.axes({ x: "Moves until the end", y: `Share of games, ${BIN} moves per bar`, formatY: (v) => `${Math.round(100 * v)}%` });
    plot.clip(() => {
      if (games) bins.forEach((n, i) => plot.bar(i * BIN + 0.5, (i + 1) * BIN - 0.5, 0, n / games, fade(colors.s1, 0.45)));
      plot.line(groups.map((p, i) => [(i + 0.5) * BIN, p]), colors.ink, 2.5);
    });
    const mean = plot.px(Math.min(LONGEST, steps[0]));
    plot.stroke([[mean, plot.top], [mean, plot.bottom]], colors.s2, 1.5, [5, 5]);
    plot.label(mean + 6, plot.top + 12, "average", { color: colors.s2 });
    if (!games) label(chart.context, plot.right - 4, plot.top + 34, "Play games to fill the bars", { align: "right", color: colors.muted, light: true });
    chart.flush();
  }

  change();
  roll.classList.add("play");
  return {
    redraw: () => (board.dirty = chart.dirty = true),
    frame(dt) {
      if (playing) {
        wait += dt;
        if (wait > 0.45) {
          wait = 0;
          move();
        }
      }
      if (board.dirty) drawBoard();
      if (chart.dirty) drawChart();
      board.dirty = chart.dirty = false;
    },
  };
}
