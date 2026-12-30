/** Cholesky, column by column: the numbers, the bowl that they take apart, and random points. */
import { colors, fade } from "../../demos/js/view.js";
import { choice, digits, h, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, column, plus, times } from "./space.js";
import { apply, bowl, circle, cloud, net, note, path } from "./space-view.js";

const PRESETS = {
  bowl: { name: "Bowl", a: [4, 2, 2, 5], b: [6, 7] },
  valley: { name: "Long valley", a: [4, 3.6, 3.6, 4], b: [4, 2] },
  saddle: { name: "Saddle", a: [1, 2, 2, 1], b: [1, 1] },
  three: { name: "Three unknowns", a: [4, 2, -2, 2, 5, 1, -2, 1, 3], b: [4, 8, 2] },
  hidden: { name: "Hidden saddle", a: [4, 2, 2, 2, 5, 3, 2, 3, 1], b: [1, 2, 3] },
};
const COLORS = ["s1", "s2", "s4"];
const SMALL = "₁₂₃";
const POINTS = 420;

/** The sentence of a step. `was` is the rest before it. */
function explain({ action, column: j, l, was, n, downhill }) {
  const at = (m, r, c) => m[r * n + c];
  const pivot = num(at(was, j, j));
  if (action === "start")
    return "We look for a triangle L that gives A when it is multiplied by its own mirror image: L Lᵀ = A. Nothing is found yet, so the rest is all of A.";
  if (action === "root") return `Column ${j + 1} starts with the root of the corner of the rest: √${pivot} = ${num(at(l, j, j))}.`;
  if (action === "divide") {
    const parts = [];
    for (let i = j + 1; i < n; i++) parts.push(`${num(at(was, i, j))} / ${num(at(l, j, j))} = ${num(at(l, i, j))}`);
    return `Divide the numbers below that corner by the root: ${parts.join(" and ")}. Column ${j + 1} of L is complete.`;
  }
  if (action === "subtract")
    return j + 1 < n
      ? `Take column ${j + 1} times itself away from the rest. Its first row and column become zero, so a smaller matrix is left, and the same three steps start again.`
      : "Nothing is left: A = L Lᵀ. The solid shape fills the net, so the bowl is a sum of squares, one for each column.";
  const way = Array.from(downhill, num).join(", ");
  return at(was, j, j) < 0
    ? `Stop: the next number would be √${pivot}, and no real number has a negative square. Along x = (${way}) the height is ${pivot}. So this is a saddle and not a bowl.`
    : `Stop: the next root is zero, and nothing can be divided by it. Along x = (${way}) the height stays zero. So this is a valley with a flat bottom and not a bowl.`;
}

lab("sec-cholesky", (root, lib) => {
  let { a, b } = PRESETS.bowl;
  let n = 2;
  const preset = choice(root, "Matrix", Object.entries(PRESETS).map(([id, p]) => [id, p.name]), "bowl", (id) => load(PRESETS[id]));
  const { picture, numbers } = split(root);
  picture.classList.add("two-stages");
  const hill = new Space(picture, "The height xᵀAx over two directions as a net, and the part that L already explains as a solid shape", { flat: false });
  hill.view.yaw = -2.25;
  const hillNote = note(picture);
  const dots = new Space(picture, "Random points, moved by the columns of L that are known so far");
  note(picture)("Random points z, moved to L z. The first column puts them on a line, and each further one adds a direction.");
  const [first, second] = [gridRow(numbers), gridRow(numbers)];
  const walk = stepper(numbers, { show, interval: 2.8 });
  const facts = readouts(numbers, { shape: "Shape", curves: "Flattest and steepest curve" });
  let grids, shape, points;

  function load(next) {
    [a, b] = [[...next.a], [...next.b]];
    if (b.length !== n || !grids) {
      n = b.length;
      build();
    }
    walk.restart();
    change(0);
  }

  function build() {
    first.replaceChildren();
    second.replaceChildren();
    grids = {
      A: matrixGrid(first, { name: "A | b", rows: n, cols: n + 1, bar: n, onEdit: edit }),
      L: matrixGrid(first, { name: "L", rows: n, cols: n }),
      rest: matrixGrid(second, { name: "Rest: A − L Lᵀ", rows: n, cols: n }),
      y: matrixGrid(second, { name: "y", rows: n, cols: 1 }),
      x: matrixGrid(second, { name: "x", rows: n, cols: 1 }),
    };
    const flat = lib.normalPoints(n, POINTS, 5);
    points = Array.from({ length: POINTS }, (_, i) => Array.from(flat.subarray(n * i, n * i + n)));
    dots.flat = n === 2;
  }

  /** A stays symmetric: the mirror image of a cell changes with it. */
  function edit(r, c, value) {
    if (c === n) b[r] = value;
    else a[r * n + c] = a[c * n + r] = value;
    preset.value = Object.keys(PRESETS).find((id) => String(PRESETS[id].a) === String(a)) ?? "";
    change();
  }

  function change(at) {
    const trace = new lib.WasmCholeskySteps(n, new Float64Array(a));
    const downhill = trace.downhill();
    const zero = Array(n * n).fill(0);
    const steps = Array.from({ length: trace.length }, (_, i) => {
      const step = { action: trace.action(i), column: trace.column(i), l: Array.from(trace.l(i)), rest: Array.from(trace.rest(i)), n, downhill };
      step.was = i ? Array.from(trace.rest(i - 1)) : step.rest;
      return { ...step, text: explain(step) };
    });
    const answer = trace.solve(new Float64Array(b));
    trace.free();
    if (answer) {
      const [y, x] = [Array.from(answer.subarray(0, n)), Array.from(answer.subarray(n))];
      const { l } = steps.at(-1);
      const more = { l, rest: zero, was: zero, n, y };
      steps.push(
        { ...more, action: "forward", text: `Now A x = b is easy. First solve L y = b from the top down: y₁ = ${num(b[0])} / ${num(l[0])} = ${num(y[0])}, and every row after it has only one new unknown. In the lower picture, y says how far to go along each column to reach b.` },
        { ...more, x, action: "backward", text: `Then solve Lᵀ x = y from the bottom up, again with one new unknown per row. This gives x = (${x.map(num).join(", ")}).` },
      );
    }
    shape = axes(steps.at(-1).l);
    const [flattest, steepest] = shape.curves;
    const none = 1e-9 * Math.max(Math.abs(flattest), Math.abs(steepest));
    facts.set({
      shape: flattest > none ? "bowl" : steepest <= none ? "not a bowl" : flattest < -none ? "saddle" : "flat valley",
      curves: `${digits(Math.abs(flattest) < none ? 0 : flattest)} and ${digits(steepest)}`.replaceAll("-", "−"),
    });
    walk.set(steps, at);
  }

  /** The two directions of the upper picture. With three unknowns, it cuts along the extreme ones. */
  function axes(l) {
    const all = lib.bowlAxes(n, new Float64Array(a));
    const curves = [all[0], all[n - 1]];
    const axis = (j) => Array.from(all.subarray(n + n * j, n + n * j + n));
    hillNote(n === 2
      ? "Net: the height xᵀAx. Solid: the squares that L explains so far."
      : "Net: the height xᵀAx along two directions. Solid: the squares that L explains so far.");
    const most = Math.max(1e-9, ...curves.map(Math.abs));
    // A bowl is cut off at the same height all around. A saddle has no such edge.
    const narrow = curves[0] > 1e-9 * most ? Math.max(0.2, Math.sqrt(curves[0] / curves[1])) : 1;
    const squares = l.reduce((sum, x) => sum + x * x, 0);
    const top = curves[0] > 1e-9 * most ? Math.max(curves[0], curves[1] * narrow ** 2) : Math.max(most, squares);
    return { curves, narrow, scale: 0.9 / top, across: [axis(0), axis(n - 1)] };
  }

  function drawHill(l, step) {
    const { across, narrow, scale, curves } = shape;
    const inner = (u, v) => u.reduce((sum, x, i) => sum + x * v[i], 0);
    /** A place of the unit circle on a surface with the given height above x. */
    const surface = (height) => (s, t) => {
      const x = plus(times(across[0], s), across[1], t * narrow);
      return [...(n === 2 ? x : [s, t * narrow]), scale * height(x)];
    };
    const all = surface((x) => inner(x, apply(a, x)));
    const found = surface((x) => l.reduce((sum, _, j) => (j < n ? sum + inner(column(l, n, j), x) ** 2 : sum), 0));
    const lowest = Math.min(0, scale * curves[0]);
    hill.aim([[-0.6, -0.6, lowest && lowest - 0.15], [0.6, 0.6, 0.9]], { least: 0.5 });
    hill.start();
    hill.ground({ names: n === 2 ? ["x₁", "x₂", ""] : ["flattest", "steepest", ""], reach: 1 });
    if (l.some(Boolean)) bowl(hill, found, colors.s1, { alpha: step.action === "stop" ? 0.4 : 0.92 });
    net(hill, all, fade(colors.ink, 0.42));
    if (step.action === "stop") {
      // With three unknowns, the picture has only the flattest direction and not the exact one of the text.
      const way = n === 2 ? step.downhill : across[0];
      const long = Math.hypot(...way);
      const along = Array.from({ length: 41 }, (_, i) => {
        const x = times(way, (i / 20 - 1) / long);
        return [...(n === 2 ? x : [i / 20 - 1, 0]), scale * inner(x, apply(a, x))];
      });
      path(hill, along, colors.s2, 4.5, { lift: 1 });
      hill.label(hill.pixel(along.at(-1), 0, 16), "no way up", colors.s2);
    }
    hill.finish();
  }

  function drawDots(l, step) {
    const wide = Array.from({ length: n }, (_, i) => (n === 2 ? 2.1 : 1.4) * Math.sqrt(Math.max(0.1, a[i * n + i])));
    dots.aim([wide, times(wide, -1), b], { least: 1 });
    dots.start();
    dots.ground({ names: n === 2 ? ["", ""] : ["1", "2", "3"], reach: Math.max(...wide) * 0.8 });
    cloud(dots, points.map((z) => apply(l, z)), colors.s1);
    if (n === 2 && l[3]) for (const r of [1, 2]) path(dots, circle(l, r), fade(colors.ink, 0.55), 1.5);
    const zero = Array(n).fill(0);
    const { y } = step;
    let from = zero;
    for (let j = 0; j < n; j++) {
      const own = column(l, n, j);
      if (!own.some(Boolean)) continue;
      const color = colors[COLORS[j]];
      dots.arrow(zero, own, color, { name: `l${SMALL[j]}`, lift: 2 });
      if (!y) continue;
      const to = plus(from, own, y[j]);
      dots.line(from, to, color, 3, { dash: [7, 6], lift: 1 });
      from = to;
    }
    if (y) {
      dots.dot(b, colors.s3, { radius: 7 });
      dots.label(dots.pixel(b, 0, -18), "b", colors.s3);
    }
    dots.finish();
  }

  function draw() {
    const step = walk.to;
    if (!step || !grids) return;
    const l = blend(walk.from.l, step.l, walk.t);
    drawHill(l, step);
    drawDots(l, step);
  }

  function show(step) {
    const { action, column: j, l, rest, y, x } = step;
    const using = y ? n : j;
    const now = { root: "pivot", stop: "bad" }[action];
    grids.A.set(Array.from({ length: n * (n + 1) }, (_, i) => (i % (n + 1) === n ? b[Math.floor(i / (n + 1))] : a[Math.floor(i / (n + 1)) * n + (i % (n + 1))])), {
      mark: (_, c) => (c === n && action === "forward" ? "col" : ""),
    });
    grids.L.set(l, {
      mark: (r, c) => {
        if (c > r) return "zero";
        if (action === "forward" || action === "backward") return r === c ? "pivot" : "row";
        if (c === using && ((action === "root" && r === c) || (action === "divide" && r > c))) return "new";
        if (c === using && action === "divide" && r === c) return "pivot";
        if (c === using && action === "subtract") return "col";
        return c < using || (c === using && action !== "start" && action !== "stop") ? "done" : "dim";
      },
    });
    grids.rest.set(action === "root" || action === "divide" ? step.was : rest, {
      mark: (r, c) => {
        if (y) return "zero";
        if (now && r === j && c === j) return now;
        if (action === "divide" && c === j && r > j) return "col";
        if (action === "subtract" && r > j && c > j) return "new";
        return r < j || c < j || (action === "subtract" && (r === j || c === j)) ? "zero" : "";
      },
    });
    grids.y.set(y ?? Array(n).fill(NaN), { mark: () => (action === "forward" ? "new" : y ? "col" : "") });
    grids.x.set(x ?? Array(n).fill(NaN), { mark: () => (x ? "new" : "") });
    draw();
  }

  load(PRESETS.bowl);
  return {
    frame(dt) {
      const moves = [walk.tick(dt), hill.tick(dt), dots.tick(dt)];
      if (moves.some(Boolean)) draw();
    },
    redraw: draw,
  };
});
