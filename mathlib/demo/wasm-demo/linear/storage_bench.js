/**
 * Starts the sections about storage and about the matrix product (product.js, loops.js, large.js).
 *
 * Storage order: how a loop walks through the memory of a matrix, which cache lines it needs, and
 * how long that takes. The walk, the model of the cache and the timed loops come from the library
 * (`mathlib/src/structure/access.rs`).
 */
import { initLib, byId, showError, needRebuild } from "../shared.js";
import { FONT, axes, chart, controls, digits, dot, el, figure, inside, label, legend, line, memory, player, whenSeen } from "../figure.js";
import { Bench } from "../timing.js";
import { large } from "./large.js";
import { loops } from "./loops.js";
import { product } from "./product.js";

const SIZE = 8; // rows and columns of the small matrix
const PER_LINE = 8; // f64 numbers in a cache line of 64 bytes
const ROOM = 4; // lines in the small cache
const FIELDS = 6; // numbers per step of storageWalk

function pictures(host, lib) {
  const bar = controls(host);
  const stored = bar.choice("Stored", [["column", "column by column"], ["row", "row by row"]], "column", restart);
  const loop = bar.choice("The loop goes", [["down", "down the columns"], ["along", "along the rows"]], "down", restart);
  const note = el("p", { class: "lab-note", "aria-live": "off" });
  const keys = legend(host);
  keys([
    { name: "read now", color: 2 },
    { name: "in the cache", color: 3 },
    { name: "already read", color: 1 },
  ]);

  let steps = [];
  let at = 0;
  const value = (step, field) => steps[step * FIELDS + field];

  /** The lines in the cache after a step, and how many were fetched so far. */
  function cache(step) {
    const inside = new Set();
    let fetched = 0;
    for (let s = 0; s < step; s++) {
      if (value(s, 3)) continue;
      fetched += 1;
      inside.add(value(s, 4));
      inside.delete(value(s, 5));
    }
    return { inside, fetched };
  }

  const memoryOf = (i, j) => (stored.value === "row" ? i * SIZE + j : i + j * SIZE);

  function draw(ctx, width, height, c) {
    const { inside: lines } = cache(at);
    const read = new Set(Array.from({ length: at }, (_, s) => value(s, 2)));
    const now = at ? value(at - 1, 2) : -1;
    const fill = (position) => {
      if (position === now) return c.s[1];
      const cached = lines.has(Math.floor(position / PER_LINE));
      if (cached) return c.s[2];
      return read.has(position) ? c.s[0] : c.border;
    };
    const strength = (position) => (position === now ? 1 : read.has(position) ? 0.85 : 0.35);

    // The matrix.
    const cell = Math.min(24, Math.floor((width - 40) / 2 / SIZE));
    const [gx, gy] = [16, 34];
    label(ctx, "The matrix", gx, 16, c, { bold: true });
    for (let i = 0; i < SIZE; i++) {
      for (let j = 0; j < SIZE; j++) {
        const position = memoryOf(i, j);
        ctx.globalAlpha = strength(position);
        ctx.fillStyle = fill(position);
        ctx.fillRect(gx + j * cell + 1, gy + i * cell + 1, cell - 2, cell - 2);
        ctx.globalAlpha = 1;
        if (cell >= 20) label(ctx, String(position), gx + (j + 0.5) * cell, gy + (i + 0.5) * cell, { ...c, bg: "transparent" }, { align: "center", size: 10, color: position === now ? "#fff" : c.text });
      }
    }

    // The same numbers as one line of memory, and below it the way of the loop.
    const wide = width > 640;
    const [mx, my] = wide ? [gx + SIZE * cell + 48, 34] : [16, gy + SIZE * cell + 42];
    const room = width - mx - 16;
    const total = SIZE * SIZE;
    const step = room / total;
    label(ctx, "The same numbers in memory", mx, my - 18, c, { bold: true });
    for (let p = 0; p < total; p++) {
      ctx.globalAlpha = strength(p);
      ctx.fillStyle = fill(p);
      ctx.fillRect(mx + p * step + 0.5, my, Math.max(1, step - 1), 18);
    }
    ctx.globalAlpha = 1;
    for (let l = 0; l < total / PER_LINE; l++) {
      const x = mx + l * PER_LINE * step;
      ctx.lineWidth = lines.has(l) ? 2 : 1;
      ctx.strokeStyle = lines.has(l) ? c.s[2] : c.muted;
      ctx.strokeRect(x + 0.5, my - 2, PER_LINE * step - 1, 22);
    }
    const top = my + 34;
    const tall = height - top - 24;
    ctx.fillStyle = c.muted;
    ctx.font = `12px ${FONT}`;
    ctx.fillText("position in memory →", mx, height - 10);
    ctx.save();
    ctx.translate(mx - 9, top + tall / 2);
    ctx.rotate(-Math.PI / 2);
    ctx.textAlign = "center";
    ctx.fillText("← time", 0, 0);
    ctx.restore();
    inside(ctx, { left: mx - 4, top: top - 4, width: room + 8, height: tall + 8 }, () => {
      const place = (s) => [mx + (value(s, 2) + 0.5) * step, top + ((s + 0.5) / total) * tall];
      const shown = Array.from({ length: at }, (_, s) => place(s));
      line(ctx, Array.from({ length: total }, (_, s) => place(s)), c.border, 1);
      line(ctx, shown, c.muted, 1.2);
      for (let s = 0; s < at; s++) dot(ctx, ...place(s), value(s, 3) ? c.s[2] : c.s[1], 2.6);
      if (at) dot(ctx, ...shown[at - 1], c.s[1], 5, c.bg);
    });
  }

  const fig = figure(host, {
    label: "A matrix, the same numbers in memory, and the order in which the loop reads them",
    id: "canvas-storage",
    height: (width) => (width > 640 ? 290 : 440),
    caption: "Each box around eight numbers is a cache line. In the lower part, one dot is one step of the loop: orange if a line had to be fetched, green if the number was already there.",
    draw,
  });
  const play = player(host, { onChange: show });
  host.append(note);

  function show(step) {
    at = step;
    const { fetched } = cache(step);
    const good = stored.value === "row" ? loop.value === "along" : loop.value === "down";
    note.textContent = step === 0
      ? "Press Play and watch which boxes light up."
      : `${step} numbers read, ${fetched} ${fetched === 1 ? "line" : "lines"} fetched from memory. ` +
        (step < SIZE * SIZE ? "" : good
          ? "The loop follows the memory, so each line is fetched once and used completely."
          : `The loop jumps from line to line. The small cache only holds ${ROOM} lines, so each one is gone before its second number is needed.`);
    fig.redraw();
  }
  function restart() {
    steps = lib.storageWalk(SIZE, SIZE, stored.value === "row", loop.value === "along", PER_LINE, ROOM);
    play.reset(SIZE * SIZE + 1, { run: true, seconds: 6 });
  }
  // Start in the middle, so that the picture shows something before it runs.
  steps = lib.storageWalk(SIZE, SIZE, false, false, PER_LINE, ROOM);
  play.reset(SIZE * SIZE + 1, { at: 20 });
  whenSeen(host, () => play.reset(SIZE * SIZE + 1, { run: true, seconds: 6 }));
}

/** Rows of the square matrices that are timed. Powers of two are left out: there, the lines of a
    column fight for the same places in the cache, which makes jumps look even worse. */
const TIMED = [24, 48, 90, 180, 360, 700, 1400, 2000];

function timing(host) {
  host.append(
    el("h3", {}, "Measured on your computer"),
    el("p", {}, "The same loops, compiled from Rust, add all numbers of a square matrix that is stored column by column. How long does one number take?"));
  const plot = chart(host, {
    label: "Time per number over the size of the matrix, for both loops",
    id: "storage-time",
    x: { label: "size of the matrix", log: true, format: memory, ticks: [4096, 65536, 1048576, 16777216] },
    y: { label: "ns per number", format: (v) => `${digits(v)} ns` , space: 50 },
  });
  const note = el("p", { class: "lab-note", id: "storage-result", "aria-live": "polite" });
  const bar = controls(host);
  const again = bar.button("Measure again", run, { id: "storage-run", icon: "again" });
  host.append(note, el("p", { class: "lab-note quiet" },
    "Median of up to 15 rounds, after a warm-up. The thin bars show the middle half of the rounds. Other programs on your computer disturb the measurement."));

  const bench = new Bench(plot.wrap);
  async function run() {
    again.disabled = true;
    const lines = [{ name: "down the columns", color: 1, points: [], dots: true }, { name: "along the rows", color: 2, points: [], dots: true }];
    const jobs = TIMED.flatMap((n) => [["matrixSum", n, false], ["matrixSum", n, true]]);
    plot.update(lines, { wait: "Measuring …" });
    note.textContent = "Measuring …";
    try {
      await bench.measure(jobs, (index, result) => {
        const each = 1e6 / result.operations;
        lines[index % 2].points.push([result.bytes, each * result.median, each * result.low, each * result.high]);
        plot.update(lines);
        note.textContent = `Measured ${index + 1} of ${jobs.length} …`;
      });
      const [down, along] = lines.map((l) => l.points.at(-1)[1]);
      const [smallDown, smallAlong] = lines.map((l) => l.points[1][1]);
      note.textContent = `For ${TIMED.at(-1)} × ${TIMED.at(-1)} numbers, the loop along the rows takes ${(along / down).toFixed(1)} times as long. ` +
        `For ${TIMED[1]} × ${TIMED[1]} numbers it is ${(smallAlong / smallDown).toFixed(1)} times: the whole matrix fits into the cache.`;
    } catch (error) {
      note.textContent = `Could not measure: ${error.message}`;
    }
    again.disabled = false;
  }
  whenSeen(host.closest("section"), run);
}

try {
  const lib = await initLib();
  if (typeof lib.storageWalk !== "function") {
    byId("storage-lab").textContent = needRebuild;
  } else {
    pictures(byId("storage-lab"), lib);
    timing(byId("storage-lab"));
    product(byId("matrix-product"), lib);
    loops(byId("matrix-loops"), lib);
    large(byId("matrix-large"));
  }
} catch (error) {
  showError(error.message || String(error));
}
