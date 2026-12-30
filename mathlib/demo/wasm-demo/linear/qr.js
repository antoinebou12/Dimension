/** QR with Householder mirrors in space, least squares, and how exact the ways to solve it are. */
import { View, colors } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { choice, controls, h, readouts, stage } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, plus, size, times } from "./space.js";
import { mirror, note } from "./space-view.js";

const PRESETS = {
  two: { name: "Two columns", a: [1, 0.6, 2, -0.8, 2, 2], b: [-0.35, 1.3, 3] },
  line: { name: "Line through three points", a: [1, 0, 1, 1, 1, 2], b: [1, 2, 2] },
  close: { name: "Almost parallel", a: [2, 2, 1, 1.5, 1, 1], b: [1, 2, 2] },
  three: { name: "Three columns", a: [1, 2, 0, 2, 1, 1, 2, 0, 2], b: [1, 2, 1] },
};
const COLORS = ["s1", "s2", "s4"];
const SMALL = "₁₂₃";
/** Column j of a matrix with three rows. */
const column = (m, n, j) => [m[j], m[n + j], m[2 * n + j]];

/** The numbers and the sentences of all steps. */
function stepsOf(trace, n) {
  const stages = Array.from({ length: trace.length + 1 }, (_, i) => ({
    r: Array.from(trace.r(i)), q: Array.from(trace.q(i)), c: Array.from(trace.c(i)),
  }));
  const last = stages.at(-1);
  const steps = [{
    kind: "start", ...stages[0], k: 0,
    text: `${n === 2 ? "Two" : "Three"} columns and a goal b in space. Which mix ${Array.from({ length: n }, (_, j) => `x${SMALL[j]}a${SMALL[j]}`).join(" + ")} comes closest to b? The plan: move everything with mirrors, which change no length and no angle, until the question is easy.`,
  }];
  for (let k = 0; k < trace.length; k++) {
    const [was, now] = [stages[k], stages[k + 1]];
    const [normal, target] = [Array.from(trace.normal(k)), trace.target(k)];
    const name = `Column ${k + 1}`;
    const tip = column(was.r, n, k);
    if (!normal.some(Boolean)) {
      steps.push({ kind: "rest", ...now, k, text: `${name} has only zeros below the diagonal, so it needs no mirror.` });
      continue;
    }
    const goal = tip.map((v, i) => (i < k ? v : i === k ? target : 0));
    const place = { ...was, k, normal, tip, goal };
    steps.push(
      { ...place, kind: "measure", text: k
        ? `Row 1 is done. Below it, ${name.toLowerCase()} has a part of length ${num(Math.abs(target))}. It should lie along axis ${k + 1}, so that only one number remains there: ${num(target)}.`
        : `${name} is ${num(Math.abs(target))} long. It should lie along axis 1 with the same length, as (${num(target)}, 0, 0). Of the two ends of the axis, the farther one is better: then no almost equal numbers are subtracted.` },
      { ...place, kind: "mirror", text: k
        ? "The second mirror also stands halfway. It contains axis 1, so column 1 will not move, and its zeros stay."
        : "A mirror goes halfway between the column and its goal, at a right angle to the dashed line." },
      { ...now, k, normal, was, kind: "reflect", text: k
        ? `Reflect again. ${name} now has a zero in row 3${n === 2 ? ", so both columns lie flat on the floor" : ""}. Q is the product of the two mirrors.`
        : `Reflect everything: all columns and b. Column 1 becomes (${num(target)}, 0, 0). Q collects the mirrors, so that A = Q R at every step.` },
    );
  }
  const x = trace.solve();
  if (!x) {
    steps.push({ kind: "solve", ...last, k: n, text: "One number on the diagonal of R is zero: a column is a mix of the others. Then many x are equally good, and QR alone cannot choose one. The singular value decomposition can." });
    return steps;
  }
  const at = (i, j) => last.r[i * n + j];
  const back = [];
  const factor = (v) => (v < 0 ? `(${num(v)})` : num(v));
  for (let i = n - 1; i >= 0; i--) {
    const known = Array.from({ length: n - 1 - i }, (_, k) => ` − ${factor(at(i, i + k + 1))} · ${factor(x[i + k + 1])}`).join("");
    back.push(`x${SMALL[i]} = ${known ? `(${num(last.c[i])}${known})` : num(last.c[i])} / ${factor(at(i, i))} = ${num(x[i])}`);
  }
  const left = trace.distance();
  const rest = n === 3 ? " Three columns can reach every b, so no error is left."
    : left < 1e-9 ? " Nothing of b is above the floor, so b is reached exactly."
    : ` The floor is all that the columns can reach. The part of b ${last.c[2] < 0 ? "below" : "above"} it, ${num(left)}, is the smallest possible error.`;
  steps.push({ kind: "solve", ...last, k: n, x: Array.from(x), text: `Solve R x = Qᵀb from the bottom up: ${back.join(", then ")}.${rest}` });
  return steps;
}

lab("sec-qr", (root, lib) => {
  let { a, b } = PRESETS.two;
  let [n, grids] = [0, null];
  const preset = choice(root, "Example", Object.entries(PRESETS).map(([id, p]) => [id, p.name]), "two", (id) => load(PRESETS[id]));
  const { picture, numbers } = split(root);
  picture.classList.add("tall-stage");
  const space = new Space(picture, "The columns of the matrix and b as arrows in space, and the mirror that puts a column onto an axis", { flat: false });
  space.view.yaw = -0.62;
  space.view.pitch = 0.3;
  note(picture)("Axes 1, 2 and 3 are the three rows. Drag to look from another side.");
  const [first, second] = [gridRow(numbers), gridRow(numbers)];
  const walk = stepper(numbers, { show, interval: 3, move: 1.2 });

  function load(next) {
    [a, b] = [[...next.a], [...next.b]];
    const columns = a.length / 3;
    if (columns !== n) {
      n = columns;
      first.replaceChildren();
      second.replaceChildren();
      numbers.classList.toggle("slim", n === 3);
      grids = {
        A: matrixGrid(first, { name: "A | b", rows: 3, cols: n + 1, bar: n, onEdit: edit }),
        R: matrixGrid(first, { name: "R | Qᵀb", rows: 3, cols: n + 1, bar: n }),
        Q: matrixGrid(second, { name: "Q", rows: 3, cols: 3 }),
        x: matrixGrid(second, { name: "x", rows: n, cols: 1 }),
      };
    }
    walk.restart();
    change(0);
  }

  function edit(r, c, value) {
    if (c === n) b[r] = value;
    else a[r * n + c] = value;
    preset.value = Object.keys(PRESETS).find((id) => String(PRESETS[id].a) === String(a)) ?? "";
    change();
  }

  function change(at) {
    const trace = new lib.WasmHouseholderSteps(3, n, new Float64Array(a), new Float64Array(b));
    const steps = stepsOf(trace, n);
    trace.free();
    walk.set(steps, at);
  }

  const joined = (m, c) => Array.from({ length: 3 * (n + 1) }, (_, i) => {
    const [r, k] = [Math.floor(i / (n + 1)), i % (n + 1)];
    return k === n ? c[r] : m[r * n + k];
  });

  function show(step) {
    const { kind, k, r, q, c, x } = step;
    grids.A.set(joined(a, b));
    grids.R.set(joined(r, c), {
      name: kind === "solve" ? "R | Qᵀb" : ["Becomes R | Qᵀb", "After one mirror", "After two mirrors"][kind === "reflect" || kind === "rest" ? k + 1 : k],
      mark: (i, j) => {
        if (kind === "start") return "";
        if (kind === "solve") return j === n ? (i < n ? "col" : "stored") : i === j ? "pivot" : i < j ? "row" : "zero";
        const done = kind === "reflect" || kind === "rest" ? k : k - 1;
        if (j <= done && i > j) return "zero";
        if (kind === "reflect") return j === k && i === k ? "pivot" : i >= k ? "new" : "done";
        if (kind === "rest") return "done";
        return j === k && i >= k ? "col" : i < k || j < k ? "done" : "";
      },
    });
    grids.Q.set(q, { mark: () => (kind === "reflect" ? "new" : "") });
    grids.x.set(x ?? Array(n).fill(NaN), { mark: () => (x ? "new" : "") });
    draw();
  }

  function draw() {
    const step = walk.to;
    if (!step) return;
    const { t } = walk;
    const { kind, normal, was } = step;
    // A point goes straight through the mirror and ends as far behind it as it was in front.
    const shift = (p) => (kind === "reflect" ? plus(p, normal, -2 * t * p.reduce((sum, v, i) => sum + v * normal[i], 0)) : p);
    const from = kind === "reflect" ? was : step;
    const tips = Array.from({ length: n }, (_, j) => column(from.r, n, j));
    const reach = Math.max(1, ...[...Array(n).keys()].map((j) => size(column(a, n, j))), size(b));
    space.aim([[-0.7, -0.7, -0.6], [0.7, 0.7, 0.75]].map((p) => times(p, reach)), { least: 0.5 });
    space.start();
    space.ground({ names: ["1", "2", "3"], reach: reach * 0.95 });
    const zero = [0, 0, 0];
    if (kind === "measure" || kind === "mirror") {
      const color = colors[COLORS[step.k]];
      const { tip, goal, k } = step;
      const low = tip.map((v, i) => (i < k ? 0 : v));
      const flat = goal.map((v, i) => (i < k ? 0 : v));
      space.arrow(zero, flat, color, { width: 1.8, name: "goal", lift: 0.5 });
      space.line(low, flat, colors.ink, 1.8, { dash: [6, 6], lift: 0.5 });
      if (k) space.line(tip, low, color, 1.5, { dash: [3, 5] });
      if (k) space.arrow(zero, low, color, { width: 1.8, lift: 0.5 });
      if (kind === "mirror") {
        mirror(space, normal, reach * 0.9, colors.s3, t);
        space.dot(times(plus(low, flat), 0.5), colors.ink, { radius: 4 });
      }
    }
    if (kind === "reflect") mirror(space, normal, reach * 0.9, colors.s3, 1 - 0.75 * t);
    tips.forEach((tip, j) => {
      const to = shift(tip);
      if (kind === "reflect" && t > 0) space.line(tip, to, colors[COLORS[j]], 1.5, { dash: [3, 5] });
      space.arrow(zero, to, colors[COLORS[j]], { name: `a${SMALL[j]}`, lift: 1 });
    });
    const goal = shift(from.c);
    space.arrow(zero, goal, colors.s3, { name: "b", lift: 1 });
    if (kind === "solve" && step.x) {
      let at = zero;
      tips.forEach((tip, j) => {
        const to = plus(at, tip, step.x[j] * t);
        space.line(at, to, colors[COLORS[j]], 5, { lift: 2 });
        at = to;
      });
      if (n === 2) {
        space.line([goal[0], goal[1], 0], goal, colors.bad, 3, { dash: [6, 6], lift: 2 });
        if (Math.abs(goal[2]) > 0.05 * reach) space.label(space.pixel([goal[0], goal[1], goal[2] * 0.8], -28), "error", colors.bad);
      }
      space.dot(at, colors.ink, { radius: 5, lift: 3 });
    }
    space.finish();
  }

  load(PRESETS.two);
  return {
    frame(dt) {
      const moves = [walk.tick(dt), space.tick(dt)];
      if (moves.some(Boolean)) draw();
    },
    redraw: draw,
  };
});

lab("sec-qr", exactness, "qr-exact");

const WAYS = [
  ["mirrors", "Mirrors", "s1", 2],
  ["gram", "Gram–Schmidt", "s4", 3],
  ["normal", "AᵀA", "s2", 1],
];

/** How many digits of x are right, against how close two columns are to each other. */
function exactness(root, lib) {
  const { picture, numbers } = split(root);
  picture.classList.add("low-stage");
  const view = new View(stage(picture, "Line chart: right digits of x for three methods, for columns that get closer to each other"), { flat: true });
  const right = (error) => (Number.isNaN(error) ? 0 : Math.max(0, Math.min(16, -Math.log10(Math.max(error, 1e-16)))));
  const measure = (power) => {
    const all = lib.leastSquaresErrors(10 ** power);
    return Object.fromEntries(WAYS.map(([id, , , at]) => [id, right(all[at])]));
  };
  const curve = Array.from({ length: 73 }, (_, i) => ({ power: -i / 8, ...measure(-i / 8) }));
  let power = -5;
  controls(numbers).slider("Distance ε between the columns", {
    min: -9, max: 0, step: 0.125, value: power, format: (v) => num(10 ** v),
  }, (value) => {
    power = value;
    draw();
  });
  const facts = readouts(numbers, { mirrors: "Right digits with mirrors", gram: "With mathlib::Qr (Gram–Schmidt)", normal: "With AᵀA" });
  const say = h("p", { class: "caption" });
  numbers.append(say);

  function draw() {
    view.dirty = false;
    view.clear();
    const plot = new Plot(view, { x: [1, 1e-9], y: [0, 17], log: true, box: [40, 28, -16, -44] });
    const powers = [0, -2, -4, -6, -8].map((p) => 10 ** p);
    plot.axes({ x: "distance ε between the columns", y: "right digits of x", xs: powers, ys: [0, 4, 8, 12, 16], formatX: (v) => num(v) });
    plot.stroke([[plot.px(10 ** power), plot.top], [plot.px(10 ** power), plot.bottom]], colors.muted, 1.5, [4, 4]);
    const now = measure(power);
    for (const [id, , color] of WAYS) plot.line(curve.map((p) => [10 ** p.power, p[id]]), colors[color], 2.5, id === "gram" ? [7, 5] : []);
    for (const [id, , color] of WAYS) plot.dot([10 ** power, now[id]], 6, colors[color]);
    plot.label(plot.px(10 ** -6.6), plot.py(13.6), "Mirrors", { color: colors.s1 });
    plot.label(plot.px(10 ** -3.2), plot.py(3.4), "AᵀA", { color: colors.s2, align: "right" });
    plot.label(plot.px(10 ** -4.6), plot.py(9), "Gram–Schmidt", { color: colors.s4 });
    facts.set(Object.fromEntries(WAYS.map(([id]) => [id, now[id] ? String(Math.floor(now[id])) : "none"])));
    const e = 10 ** power;
    say.textContent = 1 + e * e === 1
      ? "ε² is so small that 1 + ε² gives exactly 1. All four numbers of AᵀA are the same now, so the difference between the columns is gone. The mirrors still see it."
      : `AᵀA needs 1 + ε² = 1 + ${num(e * e)}. A number has about 16 digits, and about ${Math.max(0, Math.round(-2 * power))} of them get lost between the 1 and the ε². Mirrors never square ε, so they keep all digits here.`;
  }
  draw();
  return { frame: () => view.dirty && draw(), redraw: draw };
}
