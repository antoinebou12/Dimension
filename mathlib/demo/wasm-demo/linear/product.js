/**
 * What a matrix product means, step by step, with the shopping list of a bakery: A holds what goes
 * into each product, B how many are baked on each day, and A · B what to buy for each day. The
 * library multiplies (`mathlib/src/linear/product.rs`).
 */
import { controls, digits, el, figure, label, player, pointerAt, whenSeen } from "../figure.js";

const EXAMPLES = {
  bakery: {
    title: "a shopping list",
    names: ["for one piece", "pieces to bake", "to buy"],
    rows: ["flour (g)", "butter (g)", "eggs"],
    inner: ["bread", "cake", "waffle"],
    columns: ["Saturday", "Sunday"],
    a: [[500, 250, 60], [0, 200, 25], [0, 4, 1]],
    b: [[8, 3], [2, 5], [10, 20]],
    story: (row, column, value) => `${row.replace(/ \(.*/, "")} for ${column}: ${value}`,
  },
  turn: {
    title: "turn and shift a point",
    names: ["the motion", "corners of a square", "moved corners"],
    rows: ["x", "y", "1"],
    inner: ["x", "y", "1"],
    columns: ["P", "Q", "R", "S"],
    a: [[0, -1, 5], [1, 0, 1], [0, 0, 1]],
    b: [[0, 2, 2, 0], [0, 0, 2, 2], [1, 1, 1, 1]],
    story: (row, column, value) => (row === "1" ? "The last row stays 1, so that the shift works." : `new ${row} of corner ${column}: ${value}`),
  },
};

const number = (x) => String(x).replace("-", "−");

export function product(host, lib) {
  const bar = controls(host);
  const pick = bar.choice("Example", Object.entries(EXAMPLES).map(([key, e]) => [key, e.title]), "bakery", () => load(true));
  const view = bar.choice("Read it as", [["row", "row times column"], ["mix", "a mix of the columns of A"]], "row", () => load(true));
  let example = null;
  let result = null;
  let at = 0;

  /** Rows of all three matrices, multiplied by the library. */
  function load(run) {
    example = structuredClone({ ...EXAMPLES[pick.value], story: null });
    example.story = EXAMPLES[pick.value].story;
    multiply();
    play.reset(steps() + 1, { at: run ? 0 : steps() - 1, run });
  }
  function multiply() {
    const { a, b } = example;
    const flat = (m) => m[0].flatMap((_, j) => m.map((row) => row[j]));
    const left = lib.WasmMatrix.fromArray(a.length, a[0].length, flat(a));
    const right = lib.WasmMatrix.fromArray(b.length, b[0].length, flat(b));
    const c = left.mul(right);
    result = c.toArray();
    [left, right, c].forEach((m) => m.free());
  }
  const size = () => [example.a.length, example.b.length, example.b[0].length];
  const value = (i, j) => result[i + j * example.a.length];
  // Row times column finishes one entry per step. The mix adds one column of A per step.
  const steps = () => {
    const [m, inner, n] = size();
    return view.value === "row" ? m * n : inner * n;
  };
  /** What the current step reads and writes. */
  function now() {
    const [m, inner] = size();
    const s = at - 1;
    if (s < 0) return {};
    if (view.value === "row") return { i: s % m, j: Math.floor(s / m) };
    return { k: s % inner, j: Math.floor(s / inner) };
  }

  /** Places of the three tables: B stands above C, so that each row and column meets its number. */
  function layout(width) {
    const [m, inner, n] = size();
    const names = width > 560 ? 86 : 46;
    const gap = width > 560 ? 56 : 16;
    const cell = Math.min(64, (width - names - gap - (width > 560 ? names : 6)) / (inner + n));
    const tall = Math.min(38, cell * 0.8);
    const wide = names + (inner + n) * cell + gap + names * 0.4;
    const left = Math.max(names, (width - wide) / 2 + names);
    const top = 62;
    return { names, cell, tall, a: [left, top + inner * tall + 56], b: [left + inner * cell + gap, top], c: [left + inner * cell + gap, top + inner * tall + 56], bottom: top + (inner + m) * tall + 56 };
  }

  function draw(ctx, width, height, c) {
    const { names, cell, tall, a, b, c: out } = layout(width);
    const [m, inner, n] = size();
    const { i, j, k } = now();
    const small = Math.min(14, cell * 0.3);
    const table = ([x, y], values, look) => {
      values.forEach((row, r) => row.forEach((v, col) => {
        const [color, strength, text] = look(r, col);
        ctx.globalAlpha = strength;
        ctx.fillStyle = color;
        ctx.beginPath();
        ctx.roundRect(x + col * cell + 1.5, y + r * tall + 1.5, cell - 3, tall - 3, 5);
        ctx.fill();
        ctx.globalAlpha = 1;
        if (v != null) label(ctx, number(v), x + (col + 0.5) * cell, y + (r + 0.5) * tall, { ...c, bg: "transparent" }, { align: "center", size: Math.max(11, small), bold: strength === 1, color: text ?? c.text });
      }));
    };
    const quiet = [c.border, 0.45];
    const isRow = view.value === "row";
    table(a, example.a, (r, col) => (isRow ? r === i : col === k) ? [c.s[0], 1, "#fff"] : quiet);
    table(b, example.b, (r, col) => col === j && (isRow || r === k) ? [c.s[1], 1, "#fff"] : quiet);
    const done = (r, col) => (isRow ? r + col * m < at : (col + 1) * inner <= at);
    const partial = (r) => example.a[r].slice(0, k + 1).reduce((sum, v, q) => sum + v * example.b[q][j], 0);
    const shown = example.a.map((_, r) => example.b[0].map((_, col) => (done(r, col) ? value(r, col) : !isRow && col === j ? partial(r) : null)));
    table(out, shown, (r, col) => col === j && (isRow ? r === i : true) ? [c.s[2], 1, "#fff"] : done(r, col) ? [c.s[2], 0.28] : quiet);

    const side = { size: width > 560 ? 12 : 11, color: c.muted };
    ctx.font = "600 13px DM Sans, sans-serif";
    const title = (text, x, y) => label(ctx, text, Math.min(x, width - ctx.measureText(text).width - 10), y, c, { bold: true, size: 13 });
    title(`A: ${example.names[0]}`, a[0], a[1] - 30);
    title(`B: ${example.names[1]}`, b[0], b[1] - 32);
    example.rows.forEach((text, r) => label(ctx, names < 60 ? text.replace(/ \(.*/, "") : text, a[0] - 8, a[1] + (r + 0.5) * tall, c, { ...side, align: "right" }));
    example.inner.forEach((text, q) => {
      label(ctx, text, a[0] + (q + 0.5) * cell, a[1] - 11, c, { ...side, align: "center" });
      label(ctx, text, b[0] - 8, b[1] + (q + 0.5) * tall, c, { ...side, align: "right" });
    });
    example.columns.forEach((text, q) => {
      label(ctx, cell < 56 ? text.slice(0, 3) : text, b[0] + (q + 0.5) * cell, b[1] - 12, c, { ...side, align: "center" });
    });
    title(`A · B: ${example.names[2]}`, out[0], out[1] + m * tall + 16);

    // The row and the column meet at the number that they give.
    if (isRow && i != null) {
      ctx.strokeStyle = c.s[2];
      ctx.lineWidth = 2;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.moveTo(a[0] + inner * cell + 3, a[1] + (i + 0.5) * tall);
      ctx.lineTo(out[0] - 2, a[1] + (i + 0.5) * tall);
      ctx.moveTo(b[0] + (j + 0.5) * cell, b[1] + inner * tall + 3);
      ctx.lineTo(b[0] + (j + 0.5) * cell, out[1] - 2);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }

  const fig = figure(host, {
    label: "Two matrices and their product. The highlighted row of A and column of B give the highlighted number",
    id: "canvas-matrix",
    height: (width) => (example ? layout(width).bottom + 34 : 300),
    draw,
  });
  const sum = el("p", { class: "lab-sum", id: "out-matrix" });
  const play = player(host, { onChange: show, interval: 1.1 });
  const note = el("p", { class: "lab-note" });
  host.append(sum, note);

  function show(step) {
    if (!example) return;
    at = step;
    const { i, j, k } = now();
    const piece = (text, color) => el("b", { style: `--key: var(--c${color})` }, number(text));
    if (!step) {
      sum.textContent = "Press Play, or point at a number of the result.";
      note.textContent = "";
    } else if (view.value === "row") {
      const terms = example.a[i].flatMap((v, q) => [q ? " + " : "", piece(v, 1), " · ", piece(example.b[q][j], 2)]);
      sum.replaceChildren(...terms, " = ", piece(value(i, j), 3));
      note.textContent = example.story(example.rows[i], example.columns[j], number(value(i, j)));
    } else {
      sum.replaceChildren(piece(example.b[k][j], 2), " times the column ", piece(example.inner[k], 1), " of A is added to the column ", piece(example.columns[j], 3), " of the result");
      note.textContent = "The same multiplications in another order. The fast loops further down work like this, column by column.";
    }
    fig.redraw();
  }

  fig.canvas.addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch") return;
    point(event);
  });
  fig.canvas.addEventListener("click", point);
  function point(event) {
    const { cell, tall, c: out } = layout(fig.size.width);
    const [x, y] = pointerAt(fig.canvas, event);
    const [col, row] = [Math.floor((x - out[0]) / cell), Math.floor((y - out[1]) / tall)];
    const [m, inner, n] = size();
    if (row < 0 || col < 0 || row >= m || col >= n) return;
    play.go(view.value === "row" ? 1 + row + col * m : (col + 1) * inner);
  }

  load(false);
  whenSeen(fig.wrap, () => load(true));
  const [m, inner, n] = size();
  host.append(el("p", { class: "lab-note quiet" },
    `This product takes ${m} × ${n} × ${inner} = ${m * n * inner} multiplications. For two matrices with n rows and columns there are n³: twice the size means eight times the work.`,
    el("br"), `Two matrices with 1000 rows and columns need ${digits(1)} billion multiplications.`));
}
