/**
 * The three loops of a matrix product in different orders: which numbers they touch, how many cache
 * lines a model of a cache fetches for them, and how long they take. All from the library
 * (`mathlib/src/linear/product.rs`).
 */
import { bars, chart, controls, digits, el, figure, label, player, time, whenSeen } from "../figure.js";
import { Bench } from "../timing.js";

const SIZE = 8;
const BLOCK = 4;
const TRAIL = 24; // steps until an entry has faded out
const ORDERS = [["ijk", "i j k"], ["ikj", "i k j"], ["jki", "j k i"], ["blocked", "in blocks"]];
const COLOR = { ijk: 2, ikj: 4, jki: 1, blocked: 3 };

/** What the inner loop does in A, B and C. */
const MOVES = {
  ijk: ["next column", "next number", "stays"],
  ikj: ["stays", "next column", "next column"],
  jki: ["next number", "stays", "next number"],
  blocked: ["next number", "stays", "next number"],
};
const STORY = {
  ijk: "The order from the textbook. It finishes one number of C after the other, but it jumps through A.",
  ikj: "It finishes one row of C after the other. That is the best order for matrices stored row by row, and the worst one here.",
  jki: "It builds one column of C as a sum of columns of A. No loop jumps.",
  blocked: "Like j k i, but it stays in one block of A until the block is used up. The block stays in the cache.",
};

/** Places of the three grids for a width. */
function layout(width) {
  const wide = width > 560;
  const gap = wide ? 44 : 14;
  const cell = Math.min(24, Math.floor((width - 24 - 2 * gap) / 3 / SIZE));
  const side = SIZE * cell;
  return { wide, gap, cell, side, left: (width - 3 * side - 2 * gap) / 2, top: 30 };
}

export function loops(host, lib) {
  host.append(
    el("h3", {}, "The same product, four ways to loop"),
    el("p", {}, "A product needs three loops: over the rows i of A, the columns j of B and the numbers k in between. Any order gives the same result, but not at the same speed. This library stores matrices column by column, so a step down a column goes to the next number in memory, and a step to the next column jumps."));
  const order = controls(host).choice("Order", ORDERS, "jki", restart);
  let steps = lib.productSteps(SIZE, "jki", BLOCK);
  let at = 0;

  function draw(ctx, width, height, c) {
    const { wide, gap, cell, side, left, top } = layout(width);
    // Name of the matrix, and which of i, j, k are its row and its column.
    [["A", 0, 2], ["B", 2, 1], ["C", 0, 1]].forEach(([name, row, column], m) => {
      const x = left + m * (side + gap);
      const paint = (i, j) => ctx.fillRect(x + j * cell + 1, top + i * cell + 1, cell - 2, cell - 2);
      label(ctx, name, x + side / 2, 14, c, { align: "center", bold: true, size: 15 });
      ctx.fillStyle = c.border;
      ctx.globalAlpha = 0.45;
      for (let i = 0; i < SIZE; i++) for (let j = 0; j < SIZE; j++) paint(i, j);
      for (let s = Math.max(0, at - TRAIL); s < at; s++) {
        const age = at - 1 - s;
        ctx.globalAlpha = age ? 0.55 * (1 - age / TRAIL) : 1;
        ctx.fillStyle = age ? c.s[COLOR[order.value] - 1] : c.s[1];
        paint(steps[3 * s + row], steps[3 * s + column]);
      }
      ctx.globalAlpha = 1;
      const move = MOVES[order.value][m];
      const jumps = move === "next column";
      label(ctx, move, x + side / 2, top + side + 16, c, { align: "center", size: 12, bold: jumps, color: jumps ? c.s[1] : c.muted });
    });
    if (wide) {
      label(ctx, "·", left + side + gap / 2, top + side / 2, c, { align: "center", size: 26, bold: true });
      label(ctx, "=", left + 2 * side + 1.5 * gap, top + side / 2, c, { align: "center", size: 20 });
    }
  }

  const fig = figure(host, {
    label: "Entries of A, B and C that the loops of a matrix product touch, step by step",
    id: "canvas-loops",
    height: (width) => layout(width).top + layout(width).side + 34,
    caption: "Orange is the current step. Below each matrix: what the inner loop does there. In orange if it jumps.",
    draw,
  });
  const play = player(host, {
    onChange(step) {
      at = step;
      fig.redraw();
    },
  });
  const story = el("p", { class: "lab-note" }, STORY.jki);
  host.append(story);

  function restart() {
    steps = lib.productSteps(SIZE, order.value, BLOCK);
    story.textContent = STORY[order.value];
    play.reset(SIZE ** 3 + 1, { at: TRAIL, run: true, seconds: 22 });
  }
  play.reset(SIZE ** 3 + 1, { at: TRAIL });
  whenSeen(fig.wrap, restart);

  const row = el("div", { class: "lab-row" });
  host.append(row);
  counted(row.appendChild(el("div")), lib);
  measured(row.appendChild(el("div")));
}

/** Lines that the model of a cache fetches, for matrices of 96 × 96 and room for 32 KiB. */
function counted(host, lib) {
  const n = 96;
  host.append(
    el("h3", {}, "Counted: lines fetched"),
    el("p", {}, `A model of a cache with room for 32 KiB, and matrices of ${n} × ${n} numbers. So many lines are fetched for 1000 multiplications:`));
  const show = bars(host, { label: "Cache lines fetched for 1000 multiplications", id: "loops-misses" });
  whenSeen(host, () => show(ORDERS.map(([key, name]) => ({
    name,
    color: COLOR[key],
    value: (1000 * lib.productMisses(n, key, 32, 8, 512)) / n ** 3,
  }))));
  host.append(el("p", { class: "lab-note quiet" },
    "The model forgets the line that was not used for the longest time. A real cache has several levels and guesses which line comes next, so it does better with regular jumps."));
}

function measured(host) {
  host.append(
    el("h3", {}, "Measured: time on your computer"),
    el("p", {}, "Time for one multiplication and addition. Every order computes exactly the same numbers."));
  const plot = chart(host, {
    label: "Time per multiplication over the size of the matrix, for four loop orders",
    id: "loops-time",
    height: 250,
    x: { label: "rows and columns", log: true, format: String, ticks: [32, 64, 128, 256, 400] },
    y: { label: "ns per multiplication", format: (v) => `${digits(v)} ns`, space: 50 },
  });
  const again = controls(host).button("Measure again", run, { id: "loops-run", icon: "again" });
  const note = el("p", { class: "lab-note", id: "loops-result", "aria-live": "polite" });
  host.append(note);

  const bench = new Bench(plot.wrap);
  async function run() {
    again.disabled = true;
    const sizes = [32, 64, 128, 256, 400];
    const jobs = sizes.flatMap((size) => ORDERS.map(([key]) => ["product", size, key, true]));
    const lines = ORDERS.map(([key, name]) => ({ name, color: COLOR[key], points: [], dots: true }));
    const last = [];
    plot.update(lines, { wait: "Measuring …" });
    note.textContent = "Measuring …";
    try {
      await bench.measure(jobs, (index, result) => {
        const each = 2e6 / result.operations;
        const size = sizes[Math.floor(index / ORDERS.length)];
        lines[index % ORDERS.length].points.push([size, each * result.median, each * result.low, each * result.high]);
        last[index % ORDERS.length] = result.median;
        plot.update(lines);
        note.textContent = `Measured ${index + 1} of ${jobs.length} …`;
      });
      note.textContent = `${sizes.at(-1)} × ${sizes.at(-1)}: ${ORDERS.map(([, name], i) => `${name} ${time(last[i])}`).join(", ")}.`;
    } catch (error) {
      note.textContent = `Could not measure: ${error.message}`;
    }
    again.disabled = false;
  }
  whenSeen(host.closest("section"), run);
}
