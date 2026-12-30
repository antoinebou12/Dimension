/**
 * LU: a matrix is split into two triangles, one zero at a time. The picture shows its columns as
 * the edges of a box, which leans over with every step and keeps its volume. The steps come from the
 * library (`mathlib/src/linear/elimination.rs`).
 */
import { colors, fade } from "../../demos/js/view.js";
import { choice, h, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, column, plus, times } from "./space.js";

const PRESETS = {
  2: {
    "No swap": [[4, 1, 2, 3], [6, 8]],
    "Swap first": [[1, 3, 2, 1], [7, 4]],
    "Zero on top": [[0, 2, 3, 1], [4, 5]],
    "Flat box": [[4, 2, 2, 1], [3, 5]],
  },
  3: {
    "No swap": [[4, 2, 0, 2, 3, 1, 2, 2, 3], [8, 7, 3]],
    "Swap first": [[2, 3, 1, 4, 2, 0, 2, 2, 3], [7, 8, 3]],
    "Zero on top": [[0, 2, 1, 2, 2, 3, 4, 2, 0], [3, 3, 8]],
    "Flat box": [[4, 2, 2, 2, 3, 1, 2, 1, 1], [4, 3, 1]],
  },
};
const [START, SWAP, SUBTRACT, NO_PIVOT, FORWARD, BACKWARD] = [0, 1, 2, 3, 4, 5];
const LOW = ["₁", "₂", "₃"];
/** Numbers below zero in brackets, for sums and products. */
const term = (x) => (x < 0 ? `(${num(x)})` : num(x));

/** The flat list of the library as objects: 5 numbers for the action, then the order, L and U, y and x. */
export function readSteps(flat, n) {
  const long = 5 + n + n * n + 2 * n;
  return Array.from({ length: flat.length / long }, (_, s) => {
    const part = [...flat.slice(s * long, (s + 1) * long)];
    const [kind, col, row, other, factor] = part;
    const rest = part.slice(5 + n + n * n);
    const step = { kind, column: col, row, other, factor, order: part.slice(5, 5 + n), lu: part.slice(5 + n, 5 + n + n * n), y: rest.slice(0, n), x: rest.slice(n) };
    // Below the diagonal, a number is a stored factor as soon as its zero is made.
    step.stored = (r, c) => r > c && (kind >= FORWARD || c < col || (kind === SUBTRACT && c === col && r <= row));
    step.upper = step.lu.map((x, i) => (step.stored(Math.floor(i / n), i % n) ? 0 : x));
    step.lower = step.lu.map((x, i) => {
      const [r, c] = [Math.floor(i / n), i % n];
      return r === c ? 1 : r < c ? 0 : step.stored(r, c) ? x : NaN;
    });
    return step;
  });
}

function mount(root, { luSteps, determinant }) {
  const bar = h("div", { class: "lab-bar" });
  root.append(bar);
  const presets = h("div", { class: "example-selector", role: "group", "aria-label": "Examples" });
  bar.append(presets);
  const dims = choice(bar, "Size", [[2, "2 × 2"], [3, "3 × 3"]], 3, () => {
    build();
    pick("Swap first");
  });
  const { picture, numbers } = split(root);
  const space = new Space(picture, "The columns of A as arrows that span a box. Each step makes the box lean over, until it stands on the axes.", { flat: false, handles });
  const out = readouts(picture, { det: "Determinant", pivots: "Product of the pivots", x: "Answer x" });
  const walk = stepper(root, { show });
  let [n, A, b] = [3, [], []];
  let [grids, steps, det] = [{}, [], 0];

  /** At the start, the arrows can be dragged. */
  function handles() {
    if (walk.index) return [];
    return Array.from({ length: n }, (_, j) => ({
      at: column(A, n, j),
      move: (p) => {
        A = A.map((x, i) => (i % n === j ? p[Math.floor(i / n)] : x));
        mark("");
        change();
      },
    }));
  }

  function mark(name) {
    for (const button of presets.children) button.classList.toggle("active", button.textContent === name);
  }

  function pick(name) {
    [A, b] = PRESETS[n][name];
    mark(name);
    walk.restart();
    space.goal = null;
    change(0);
  }

  function build() {
    n = dims.value;
    space.flat = n === 2;
    numbers.replaceChildren();
    const edited = () => {
      mark("");
      change();
    };
    const sign = (row, text) => row.append(h("b", {}, text));
    const top = gridRow(numbers);
    grids = {};
    grids.A = matrixGrid(top, { name: "A", rows: n, cols: n, onEdit: (r, c, value) => ((A = A.with(r * n + c, value)), edited()) });
    grids.b = matrixGrid(top, { name: "b", rows: n, cols: 1, onEdit: (r, _, value) => ((b = b.with(r, value)), edited()) });
    const middle = gridRow(numbers);
    middle.id = "lu-triangles";
    grids.L = matrixGrid(middle, { name: "L", rows: n, cols: n });
    sign(middle, "×");
    grids.U = matrixGrid(middle, { name: "U", rows: n, cols: n });
    const below = gridRow(numbers);
    for (const row of [top, middle, below]) row.classList.add("compact");
    grids.lu = matrixGrid(below, { name: "Both in one place", rows: n, cols: n });
    grids.y = matrixGrid(below, { name: "y", rows: n, cols: 1 });
    grids.x = matrixGrid(below, { name: "x", rows: n, cols: 1 });
    presets.replaceChildren(...Object.keys(PRESETS[n]).map((name) => h("button", { type: "button", onclick: () => pick(name) }, name)));
  }

  const [thing, content] = [() => (n === 2 ? "parallelogram" : "box"), () => (n === 2 ? "area" : "volume")];

  function explain(step, before, last) {
    const { kind, column: col, row, other, factor, order, lu, y, x } = step;
    const at = (r, c) => lu[r * n + c];
    if (kind === START)
      return `We look for two triangles L and U whose product is A, because equations with triangles are easy. In the picture, the columns of A span a ${thing()} with the ${content()} ${num(Math.abs(det))}. Drag the arrows, or type other numbers.`;
    if (kind === SWAP) {
      const [here, there] = [before.lu[row * n + col], before.lu[other * n + col]];
      return `We will divide by the pivot, so it should be large. ${num(there)} is larger than ${num(here)}, so rows ${row + 1} and ${other + 1} change places. The ${thing()} is mirrored, and P remembers the swap.`;
    }
    if (kind === SUBTRACT) {
      const above = before.lu[row * n + col];
      const what = `Row ${row + 1} minus ${num(above)} / ${term(at(col, col))} = ${num(factor)} times row ${other + 1} makes a zero in column ${col + 1}. This place now stores ${num(factor)}, a number of L.`;
      return last
        ? `${what} Now the ${thing()} stands on the axes, and U is done.`
        : `${what} The ${thing()} leans over, but its ${content()} stays the same.`;
    }
    if (kind === NO_PIVOT)
      return `Only zeros are left where pivot ${col + 1} should be. The ${thing()} is flat and its ${content()} is 0, so A x = b has no answer or many. The library reports an error here.`;
    const sum = (list) => list.map((j) => ` − ${term(at(row, j))} · ${term((kind === FORWARD ? y : x)[j])}`).join("");
    if (kind === FORWARD) {
      const known = Array.from({ length: row }, (_, j) => j);
      const start = b[order[row]];
      const why = row ? "" : "L and U are ready for any b. First L y = P b, from top to bottom, because row 1 of L has only one number. ";
      return `${why}y${LOW[row]} = ${num(start)}${sum(known)} = ${num(y[row])}. ${row ? "The point moves like the arrows did before." : `Row 1 of P b is row ${order[0] + 1} of b.`}`;
    }
    const known = Array.from({ length: n - 1 - row }, (_, j) => row + 1 + j);
    const why = row === n - 1 ? `Then U x = y, from bottom to top. Only column ${n} of U reaches up, so it alone has to bring us to the height of y. ` : "";
    const top = known.length ? `(${num(y[row])}${sum(known)})` : num(y[row]);
    const end = row ? "" : ` We arrive at y, so x = (${x.map(num).join(", ")}) is the answer.`;
    return `${why}x${LOW[row]} = ${top} / ${term(at(row, row))} = ${num(x[row])}.${end}`;
  }

  function change(at) {
    steps = readSteps(luSteps(n, A, b, true, false), n);
    det = determinant(n, A);
    const lastCut = steps.findLastIndex((step) => step.kind <= NO_PIVOT);
    steps.forEach((step, i) => (step.text = explain(step, steps[i - 1], i === lastCut)));
    walk.set(steps, at);
  }

  function show(step) {
    const { kind, column: col, row, other, order, y, x } = step;
    const cutting = kind <= NO_PIVOT;
    const tags = order.map((i) => [String(i + 1), "muted"]);
    // Rows of U that are ready: those above the column at work, and all of them at the end.
    const ready = cutting ? col + Number(kind === SUBTRACT || kind === NO_PIVOT) : n;
    const marks = (r, c) => {
      if (kind === SWAP) return r === col && c === col ? "pivot" : r === row || r === other ? "row" : "";
      if (kind === SUBTRACT) {
        if (r === col && c >= col) return c === col ? "pivot" : "row";
        if (r === row && c > col) return "new";
      }
      if (kind === NO_PIVOT && r >= col && c === col) return "col";
      if (kind === BACKWARD && r === row && c >= r) return c === r ? "pivot" : "row";
      return "";
    };
    const lower = (r, c) => {
      if (kind === FORWARD && r === row && c < r) return "row";
      if (kind === SUBTRACT && r === row && c === col) return "stored new";
      return step.stored(r, c) ? "stored" : "";
    };
    grids.A.set(A, { tags: A.slice(0, n).map((_, i) => [String(i + 1), "muted"]) });
    grids.b.set(b, { mark: (r) => (kind === FORWARD && r === order[row] ? "row" : "") });
    grids.L.set(step.lower, { mark: (r, c) => (r <= c ? "zero" : lower(r, c) || "dim") });
    grids.U.set(step.upper, { name: ready >= n ? "U" : "what becomes U", mark: (r, c) => marks(r, c) || (r > c && step.upper[r * n + c] === 0 ? "zero" : r < ready ? "done" : "") });
    grids.lu.set(step.lu, { tags, mark: (r, c) => (r > c && lower(r, c)) || marks(r, c) || (r < ready ? "done" : "") });
    const known = (list, r) => (Number.isNaN(list[r]) ? "" : "done");
    grids.y.set(y, { mark: (r) => (kind === FORWARD && r === row ? "new" : kind === FORWARD && r < row ? "row" : known(y, r)) });
    grids.x.set(x, { mark: (r) => (kind === BACKWARD && r === row ? "new" : known(x, r)) });
    const swapped = steps.slice(0, walk.index + 1).filter((s) => s.kind === SWAP).length % 2;
    const pivots = Array.from({ length: Math.min(ready, n) }, (_, i) => num(step.lu[i * n + i]));
    out.set({ det: num(det), pivots: pivots.length ? `${swapped ? "−" : ""}${pivots.map((p, i) => (p[0] === "−" && (i || swapped) ? `(${p})` : p)).join(" · ")}` : "–", x: Number.isNaN(x[0]) ? "–" : `(${x.map(num).join(", ")})` });
    look(step);
    draw();
  }

  /** Keeps the box and the ways to b and y in the picture. */
  function look({ kind, upper, x, y, order }) {
    const cols = Array.from({ length: n }, (_, j) => column(upper, n, j));
    const points = corners(cols);
    if (kind >= FORWARD) points.push(order.map((i, r) => (Number.isNaN(y[r]) ? b[i] : y[r])), b.map((_, r) => steps.at(-1).y[r]));
    if (kind === BACKWARD) for (let j = n - 1, p = Array(n).fill(0); j >= 0; j--) if (!Number.isNaN(x[j])) points.push((p = plus(p, cols[j], x[j])));
    space.aim(points);
  }

  /** All corners of the box, bit j of the place says if column j is part of it. */
  function corners(cols) {
    return Array.from({ length: 2 ** n }, (_, bits) => cols.reduce((p, c, j) => (bits >> j & 1 ? plus(p, c) : p), Array(n).fill(0)));
  }

  function draw() {
    const { from, to, t, index } = walk;
    const [zero, solving] = [Array(n).fill(0), to.kind >= FORWARD];
    const now = blend(from.upper, to.upper, t);
    const cols = Array.from({ length: n }, (_, j) => column(now, n, j));
    const paint = [colors.s1, colors.s2, colors.s3];
    const all = corners(cols);
    space.start();
    space.ground({ reach: Math.max(3, ...all.flat().map(Math.abs)) * 0.75, names: n === 2 ? ["", ""] : ["1", "2", "3"] });
    const strong = solving ? 0.35 : 1;
    if (n === 2) space.polygon([0, 1, 3, 2].map((i) => all[i]), { fill: fade(colors.s1, 0.2 * strong), stroke: fade(colors.s1, 0.6 * strong), width: 1.5, lift: -10 });
    else drawBox(all, strong);
    cols.forEach((col, j) => space.arrow(zero, col, solving ? fade(paint[j], 0.55) : paint[j], { width: solving ? 2.4 : 3.6, name: `${steps.indexOf(to) && (to.kind >= FORWARD || index === steps.findLastIndex((s) => s.kind <= NO_PIVOT)) ? "u" : "a"}${LOW[j]}`, lift: 3 }));
    if (solving) drawSolve(cols, paint, zero);
    for (const [j, { at }] of handles().entries()) space.handle(at, paint[j]);
    space.finish();
  }

  function drawBox(all, strong) {
    for (const [u, v, w] of [[1, 2, 4], [1, 4, 2], [2, 4, 1]])
      for (const base of [0, w])
        space.polygon([base, base | u, base | u | v, base | v].map((i) => all[i]), { fill: fade(colors.s1, 0.12 * strong) });
    for (let bits = 0; bits < 8; bits++)
      for (const bit of [1, 2, 4]) if (!(bits & bit)) space.line(all[bits], all[bits | bit], fade(colors.s1, 0.65 * strong), 1.6);
  }

  function drawSolve(cols, paint, zero) {
    const { from, to, t } = walk;
    const place = ({ kind, y, order }) => order.map((i, r) => (kind < FORWARD || Number.isNaN(y[r]) ? b[i] : y[r]));
    const goal = blend(place(from), place(to), t);
    const start = b.map((_, r) => b[to.order[r]]);
    if (to.kind === FORWARD) {
      // The way of the point along one axis after the other.
      const way = [start, ...Array.from({ length: to.row }, (_, i) => start.map((x, r) => (r <= i ? to.y[r] : x))), goal];
      way.slice(1).forEach((p, i) => space.line(way[i], p, colors.muted, 2, { dash: [5, 4], lift: 5 }));
      space.dot(start, colors.muted, { radius: 5, lift: 6 });
    }
    let p = zero;
    for (let j = n - 1; j >= 0 && to.kind === BACKWARD; j--) {
      if (Number.isNaN(to.x[j])) break;
      const next = plus(p, cols[j], to.x[j] * (j === to.row ? t : 1));
      space.arrow(p, next, paint[j], { width: 5, name: j === to.row && t < 1 ? "" : `x${LOW[j]} · u${LOW[j]}`, away: plus(times(goal, 0.5), cols[j], 0.01), lift: 8 });
      p = next;
    }
    if (to.kind === BACKWARD && to.row) space.line(p, goal, colors.muted, 1.8, { dash: [5, 4], lift: 7 });
    space.dot(goal, colors.ink, { radius: 7, lift: 1e3 });
    space.label(space.pixel(goal, 0, -20), to.kind === FORWARD && to.row < n - 1 ? "P b → y" : "y");
  }

  build();
  pick("Swap first");
  return {
    frame(dt) {
      const moved = walk.tick(dt);
      if (space.tick(dt) || moved) draw();
    },
    redraw: draw,
  };
}

lab("sec-lu", mount, "lu");
