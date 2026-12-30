/**
 * Sparse matrices: where they come from (the heat in a plate), how COO, CSR and CSC store them, what
 * that saves, and from which density on a dense matrix is faster. The matrices, the arrays and the
 * solver come from the library (`mathlib/src/structure/`).
 */
import { initLib, byId, showError, needRebuild } from "../shared.js";
import { bars, chart, controls, digits, el, figure, label, memory, player, pointerAt, time, whenSeen } from "../figure.js";
import { Bench } from "../timing.js";

const [WIDE, HIGH] = [8, 6]; // cells of the plate
const BORDER = 20; // °C at the border of the plate
const HEATER = 25; // what a heater adds, in °C
const NEIGHBORS = [[0, -1], [-1, 0], [1, 0], [0, 1]];

/** A plate with heaters next to the matrix of its heat equation. */
function plate(host, lib) {
  host.append(
    el("h3", {}, "Where zeros come from: heat in a plate"),
    el("p", {}, `The border of the plate is kept at ${BORDER} °C. How warm does each cell get? A cell only feels its four neighbors: four times its temperature, minus the temperatures of the neighbors, is the heat that a heater puts in. That is one row of the matrix, with at most five numbers in it. All others are zero. `),
    el("p", {}, "Click cells of the plate to switch heaters on and off, and point at a cell to see its row."));
  const lab = lib.SparseLab.plate(WIDE, HIGH);
  const entries = lab.entries();
  const cells = WIDE * HIGH;
  const heaters = new Set([10, 11, 29]);
  let warm = [];
  let picked = 19;

  const solve = () => {
    const heat = Float64Array.from({ length: cells }, (_, i) => (heaters.has(i) ? HEATER : 0));
    warm = lab.solve(heat);
  };

  /** Places of the plate and of the matrix. */
  function layout(width) {
    const row = width > 620;
    const side = row ? Math.min(330, (width - 80) / 2) : Math.min(330, width - 32);
    const cell = Math.floor(side / WIDE);
    const small = side / cells;
    const total = row ? 2 * side + 48 : side;
    const left = Math.max(16, (width - total) / 2);
    return {
      cell, small, side,
      plate: { x: left, y: row ? 34 + (side - HIGH * cell) / 2 : 34 },
      matrix: row ? { x: left + side + 48, y: 34 } : { x: left, y: 34 + HIGH * cell + 76 },
      height: row ? side + 50 : 34 + HIGH * cell + 76 + side + 12,
    };
  }

  function draw(ctx, width, height, c) {
    const { cell, small, side, plate: p, matrix: m } = layout(width);
    const top = Math.max(20, ...warm);
    const near = NEIGHBORS.map(([dx, dy]) => [(picked % WIDE) + dx, Math.floor(picked / WIDE) + dy])
      .filter(([x, y]) => x >= 0 && y >= 0 && x < WIDE && y < HIGH).map(([x, y]) => x + y * WIDE);

    label(ctx, "The plate", p.x, p.y - 18, c, { bold: true });
    for (let i = 0; i < cells; i++) {
      const [x, y] = [p.x + (i % WIDE) * cell, p.y + Math.floor(i / WIDE) * cell];
      ctx.globalAlpha = 0.07 + (0.93 * warm[i]) / top;
      ctx.fillStyle = c.s[1];
      ctx.fillRect(x, y, cell, cell);
      ctx.globalAlpha = 1;
      if (cell > 30) label(ctx, `${Math.round(BORDER + warm[i])}°`, x + cell / 2, y + cell / 2, { ...c, bg: "transparent" }, { align: "center", size: 12 });
      if (heaters.has(i)) {
        ctx.lineWidth = 2;
        ctx.strokeStyle = c.text;
        ctx.strokeRect(x + 3, y + 3, cell - 6, cell - 6);
      }
    }
    const frame = (i, color) => {
      ctx.lineWidth = 3;
      ctx.strokeStyle = color;
      ctx.strokeRect(p.x + (i % WIDE) * cell + 1, p.y + Math.floor(i / WIDE) * cell + 1, cell - 2, cell - 2);
    };
    near.forEach((i) => frame(i, c.s[0]));
    frame(picked, c.s[2]);
    label(ctx, "□ heater", p.x, p.y + HIGH * cell + 14, c, { size: 12, color: c.muted });

    label(ctx, `Its matrix: ${cells} × ${cells}`, m.x, m.y - 18, c, { bold: true });
    ctx.strokeStyle = c.border;
    ctx.lineWidth = 1;
    ctx.strokeRect(m.x - 1.5, m.y - 1.5, side + 3, side + 3);
    ctx.globalAlpha = 0.18;
    ctx.fillStyle = c.s[2];
    ctx.fillRect(m.x, m.y + picked * small, side, small);
    ctx.globalAlpha = 1;
    for (let e = 0; e < entries.length; e += 3) {
      const [i, j] = [entries[e], entries[e + 1]];
      ctx.fillStyle = i === j ? c.s[2] : c.s[0];
      ctx.globalAlpha = i === picked ? 1 : 0.55;
      ctx.fillRect(m.x + j * small + 0.4, m.y + i * small + 0.4, small - 0.8, small - 0.8);
    }
    ctx.globalAlpha = 1;
  }

  const fig = figure(host, {
    label: "Temperatures of a plate, and the matrix of its heat equation with entries near the diagonal",
    id: "canvas-sparse",
    height: (width) => layout(width).height,
    draw,
  });
  const note = el("p", { class: "lab-note" });
  host.append(note);

  const cellAt = (event) => {
    const { cell, small, side, plate: p, matrix: m } = layout(fig.size.width);
    const [x, y] = pointerAt(fig.canvas, event);
    const [column, row] = [Math.floor((x - p.x) / cell), Math.floor((y - p.y) / cell)];
    if (column >= 0 && row >= 0 && column < WIDE && row < HIGH) return { cell: column + row * WIDE, plate: true };
    const line = Math.floor((y - m.y) / small);
    return x >= m.x && x < m.x + side && line >= 0 && line < cells ? { cell: line } : null;
  };
  function show() {
    const zeros = cells * cells - entries.length / 3;
    note.textContent = `Row ${picked}, counted from 0: ${digits(BORDER + warm[picked])} °C in this cell. ` +
      `${entries.length / 3} of the ${cells * cells} numbers are not zero, ${digits((100 * zeros) / (cells * cells))} % are zeros.`;
    fig.redraw();
  }
  fig.canvas.addEventListener("pointermove", (event) => {
    const found = cellAt(event);
    fig.canvas.style.cursor = found?.plate ? "pointer" : "";
    if (!found || found.cell === picked) return;
    picked = found.cell;
    show();
  });
  fig.canvas.addEventListener("click", (event) => {
    const found = cellAt(event);
    if (!found?.plate) return;
    picked = found.cell;
    if (!heaters.delete(picked)) heaters.add(picked);
    solve();
    show();
  });
  solve();
  show();
}

/** The arrays of the three formats, filled entry by entry, and the product that reads them. */
function formats(host, lib) {
  host.append(
    el("h3", {}, "Three ways to store only what is not zero"),
    el("p", {}, "This is the matrix of a plate with 3 × 2 cells. Click a cell of the matrix to add or remove an entry, and step through what happens."));
  const bar = controls(host);
  const format = bar.choice("Format", [["coo", "COO"], ["csr", "CSR"], ["csc", "CSC"]], "csr", restart);
  const task = bar.choice("Do", [["fill", "store the matrix"], ["times", "multiply with x"]], "fill", restart);
  const about = el("p", { class: "lab-note" });
  const row = el("div", { class: "lab-row" });
  const cells = el("div", { class: "lab-cells", id: "sparse-cells" });
  const arrays = el("div", { id: "sparse-arrays" });
  host.append(about);
  row.append(el("div", {}, cells), arrays);
  const size = 6;
  let values = new Map();
  let lab = lib.SparseLab.plate(3, 2);
  const x = [1, 2, 3, 4, 5, 6];
  const readEntries = () => {
    const flat = lab.entries();
    values = new Map();
    for (let e = 0; e < flat.length; e += 3) values.set(flat[e] * size + flat[e + 1], flat[e + 2]);
  };
  readEntries();

  cells.style.gridTemplateColumns = `repeat(${size}, auto)`;
  const buttons = Array.from({ length: size * size }, (_, at) =>
    el("button", { type: "button", onclick: () => toggle(at) }));
  cells.append(...buttons);

  function toggle(at) {
    if (!values.delete(at)) values.set(at, 1);
    const flat = [...values].sort((a, b) => a[0] - b[0]).flatMap(([k, v]) => [Math.floor(k / size), k % size, v]);
    lab.free();
    lab = lib.SparseLab.fromEntries(size, size, Float64Array.from(flat));
    restart(null, false);
  }

  host.append(row);
  const play = player(host, { onChange: show, interval: 0.45 });
  const note = el("p", { class: "lab-note", id: "sparse-note" });
  host.append(note);

  /** Everything that a step needs, prepared once for a matrix and a format. */
  let data = null;
  function prepare() {
    const flat = lab.entries();
    const list = Array.from({ length: flat.length / 3 }, (_, e) => ({ i: flat[3 * e], j: flat[3 * e + 1], v: flat[3 * e + 2] }));
    const columns = format.value === "csc";
    const slots = format.value === "coo" ? list.map((_, e) => e) : [...lab.slots(columns)];
    const placed = [];
    slots.forEach((slot, e) => (placed[slot] = list[e]));
    data = { list, slots, placed, starts: [...lab.starts(columns)], columns, times: lab.timesSteps(Float64Array.from(x), format.value) };
  }

  const ABOUT = {
    coo: "COO, a list of coordinates: row, column and value of each entry, in the order in which they arrive. Easy to build, but the row is written down again and again.",
    csr: "CSR, compressed rows: the entries are sorted by row. So the row does not have to be stored, only where each row starts. That is the format for products.",
    csc: "CSC, compressed columns: the same, sorted by column. It is the CSR format of the transposed matrix.",
  };

  function array(name, items, color, on) {
    return el("div", { class: "lab-array" }, el("b", {}, name),
      el("div", { style: `--key: var(--c${color})` }, ...items.map((item, at) =>
        el("span", { class: `${item == null ? "empty" : ""} ${at === on || on?.includes?.(at) ? "on" : ""}` }, item == null ? "0" : String(item).replace("-", "−")))));
  }

  function show(step) {
    if (!data) return;
    const { list, slots, placed, starts, columns, times } = data;
    const compressed = format.value !== "coo";
    const word = columns ? "column" : "row";
    const filling = task.value === "fill";
    // Two steps in front for the starts of the compressed formats.
    const lead = filling && compressed ? 2 : 0;
    const done = filling ? Math.max(0, step - lead) : list.length;
    const entry = filling ? (step > lead ? step - lead - 1 : -1) : -1;
    const at = filling ? slots[entry] ?? -1 : step - 1;
    const current = filling ? list[entry] : placed[at];
    const here = placed.map((p, slot) => (filling && slots.indexOf(slot) >= done ? null : p));

    buttons.forEach((button, k) => {
      const [i, j] = [Math.floor(k / size), k % size];
      const value = values.get(k);
      const order = filling ? list.findIndex((p) => p.i === i && p.j === j) < done : placed.findIndex((p) => p.i === i && p.j === j) <= at;
      const on = current && current.i === i && current.j === j;
      button.className = value == null ? "zero" : on ? "on" : order ? "done" : "";
      button.textContent = value == null ? "0" : String(value).replace("-", "−");
      button.setAttribute("aria-label", `row ${i + 1}, column ${j + 1}: ${value ?? 0}`);
    });

    const counts = starts.slice(1).map((s, k) => s - starts[k]);
    const group = current ? (columns ? current.j : current.i) : -1;
    const rows = [];
    if (compressed) {
      const shown = !filling || step >= 2 ? starts : step === 1 ? [...counts, null] : starts.map(() => null);
      rows.push(array(filling && step === 1 ? "count" : `${word} start`, shown, 3, group < 0 ? null : [group, group + 1]));
    } else {
      rows.push(array("row", here.map((p) => p?.i), 3, at));
    }
    rows.push(array(columns ? "row" : "column", here.map((p) => p && (columns ? p.i : p.j)), 1, at));
    rows.push(array("value", here.map((p) => p?.v), 2, at));
    if (!filling) {
      const y = Array(size).fill(0);
      for (let s = 0; s < step; s++) y[times[4 * s + 1]] = times[4 * s + 3];
      rows.push(array("x", x, 5, current?.j), array("y = A·x", y, 6, current?.i));
    }
    arrays.replaceChildren(...rows);

    note.textContent = filling ? fillNote() : timesNote();
    function fillNote() {
      if (!step) return "Nothing is stored yet.";
      if (compressed && step === 1) return `First count the entries of each ${word}.`;
      if (compressed && step === 2) return `Then add up the counts. Now it is known where each ${word} starts, and at the end the number of all entries.`;
      const text = `The entry ${digits(current.v)} from row ${current.i}, column ${current.j} goes to place ${at}`;
      return compressed ? `${text}, the next free one of its ${word}.` : `${text}, the end of the list.`;
    }
    function timesNote() {
      if (!step) return "y = A·x: each entry is multiplied with one number of x and added to one number of y.";
      return `y[${current.i}] grows by ${digits(current.v)} · ${x[current.j]}. ` + (columns
        ? `Column by column, x[${current.j}] stays the same and the place in y jumps.`
        : compressed ? `Row by row, y[${current.i}] stays the same until its row is done.` : "Row and column are read from the list each time.");
    }
  }

  function restart(_, run = true) {
    prepare();
    about.textContent = ABOUT[format.value];
    const lead = task.value === "fill" && format.value !== "coo" ? 2 : 0;
    play.reset(data.list.length + lead + 1, { run, at: run ? 0 : data.list.length + lead });
  }
  prepare();
  about.textContent = ABOUT.csr;
  play.reset(data.list.length + 3, { at: data.list.length + 2 });
  whenSeen(cells, () => restart());
}

/** Memory of the plate problem in all formats. */
function savings(host, lib) {
  host.append(el("h3", {}, "What it saves"));
  const bar = controls(host);
  const cells = bar.slider("Plate", { min: 5, max: 300, step: 5, value: 100, format: (v) => `${Math.round(v)} × ${Math.round(v)} cells` }, show);
  const update = bars(host, { label: "Memory of the matrix in four formats", id: "sparse-bytes", format: memory });
  const note = el("p", { class: "lab-note" });
  host.append(note);
  function show() {
    const n = Math.round(cells.value);
    const lab = lib.SparseLab.plate(n, n);
    const [dense, coo, csr, csc] = lab.bytes();
    lab.free();
    update([
      { name: "all numbers", value: dense, color: 2 },
      { name: "COO", value: coo, color: 5 },
      { name: "CSR", value: csr, color: 1 },
      { name: "CSC", value: csc, color: 4 },
    ]);
    note.textContent = `${(n * n).toLocaleString("en")} unknown temperatures. Stored with all its zeros, the matrix takes ${Math.round(dense / csr).toLocaleString("en")} times the memory of CSR.`;
  }
  show();
}

/** Time of matrix times vector over the share of numbers that are not zero. */
function density(host) {
  const n = 600;
  host.append(
    el("h3", {}, "When is a dense matrix faster?"),
    el("p", {}, `A sparse product looks up a column for every number, and the numbers of x that it needs are spread over the memory. A dense product does more work, but simple work. Here, ${n} × ${n} matrices with entries at random places are multiplied with a vector, on your computer.`));
  const plot = chart(host, {
    label: "Time of matrix times vector over the share of entries that are not zero",
    id: "sparse-time",
    x: { label: "share of numbers that are not zero", log: true, format: (v) => `${digits(100 * v)} %`, ticks: [0.002, 0.01, 0.05, 0.2, 1] },
    y: { label: "time of one product", log: true, format: time, space: 52 },
  });
  const again = controls(host).button("Measure again", run, { id: "sparse-run", icon: "again" });
  const note = el("p", { class: "lab-note", id: "out-sparse-bench", "aria-live": "polite" });
  host.append(note, el("p", { class: "lab-note quiet" },
    "Median of up to 15 rounds after a warm-up. The thin bars show the middle half. The dense time does not depend on the zeros, so it is measured once."));

  const counts = [1, 3, 10, 30, 80, 160, 300, 600];
  const kinds = [["csr", "CSR", 1], ["csc", "CSC", 4], ["coo", "COO", 5]];
  const bench = new Bench(plot.wrap);
  async function run() {
    again.disabled = true;
    const jobs = [["matrixVector", n, n, "dense"], ...counts.flatMap((count) => kinds.map(([kind]) => ["matrixVector", n, count, kind]))];
    const dense = { name: "dense", color: 2, points: [] };
    const lines = kinds.map(([, name, color]) => ({ name, color, points: [], dots: true }));
    plot.update([dense, ...lines], { wait: "Measuring …" });
    note.textContent = "Measuring …";
    try {
      await bench.measure(jobs, (index, { median, low, high }) => {
        if (!index) dense.points = counts.map((count) => [count / n, median]);
        else lines[(index - 1) % 3].points.push([counts[Math.floor((index - 1) / 3)] / n, median, low, high]);
        plot.update([dense, ...lines]);
        note.textContent = `Measured ${index + 1} of ${jobs.length} …`;
      });
      note.textContent = verdict(lines[0].points, dense.points[0][1]);
    } catch (error) {
      note.textContent = `Could not measure: ${error.message}`;
    }
    again.disabled = false;
  }
  function verdict(csr, dense) {
    const slower = csr.findIndex(([, ms]) => ms > dense);
    if (slower < 0) return "On this computer, CSR was faster at every density.";
    if (!slower) return "On this computer, the dense matrix was faster at every density.";
    return `CSR wins up to ${digits(100 * csr[slower - 1][0])} % of numbers that are not zero, the dense matrix from ${digits(100 * csr[slower][0])} % on. ` +
      `With one entry per row, CSR is ${digits(dense / csr[0][1], 2)} times as fast.`;
  }
  whenSeen(host.closest("section"), run);
}

try {
  const lib = await initLib();
  const host = byId("sparse-lab");
  if (typeof lib.SparseLab !== "function") {
    host.textContent = needRebuild;
  } else {
    plate(host, lib);
    formats(host, lib);
    savings(host, lib);
    density(host);
  }
} catch (error) {
  showError(error.message || String(error));
}
