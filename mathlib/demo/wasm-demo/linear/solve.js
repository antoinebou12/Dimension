/**
 * Solving A x = b by elimination: every equation is a line or a plane, and each step turns one of
 * them around the point that they share. Steps, answers and the condition number come from the
 * library (`mathlib/src/linear/elimination.rs`).
 */
import { colors, fade } from "../../demos/js/view.js";
import { choice, controls, h, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, plus, size, times } from "./space.js";

const NAMES = ["x", "y", "z"];
const PRESETS = {
  2: {
    "One answer": [[2, 1, -1, 2], [5, 0]],
    "Swap first": [[1, 2, 4, -1], [4, 7]],
    "Nearly parallel": [[1, 1, 1, 1.2], [3, 3.2]],
    "No answer": [[2, -1, 4, -2], [2, -4]],
    "Many answers": [[1, 2, 2, 4], [4, 8]],
  },
  3: {
    "One answer": [[2, 1, 1, 1, 3, -1, -1, 1, 2], [4, 6, -3]],
    "Swap first": [[0, 2, 1, 1, 1, 1, 2, -1, 1], [5, 4, 1]],
    "Nearly parallel": [[1, 1, 1, 1, 1.5, 1, 1, 1, 1.4], [3, 3.5, 3.4]],
    "No answer": [[1, 1, 1, 1, -1, 2, 2, 0, 3], [3, 1, 7]],
    "A whole line": [[1, 1, 1, 1, -1, 2, 2, 0, 3], [3, 1, 4]],
  },
};
const [START, SWAP, SUBTRACT, NO_PIVOT] = [0, 1, 2, 3];
const REACH = 3; // half the edge of the cube around the crossing point

/** "2x − y = 4" */
function equation(row, right) {
  const terms = row.map((v, i) => [v, NAMES[i]]).filter(([v]) => Math.abs(v) > 1e-12);
  const left = terms.map(([v, name], i) => `${i ? (v < 0 ? " − " : " + ") : v < 0 ? "−" : ""}${Math.abs(v) === 1 ? "" : num(Math.abs(v))}${name}`);
  return `${left.join("") || "0"} = ${num(right)}`;
}
const point = (p) => `(${p.map(num).join(", ")})`;

function mount(root, { solveSteps, solveAnswer, solveCorners, conditionNumber }) {
  const bar = h("div", { class: "lab-bar" });
  root.append(bar);
  const presets = h("div", { class: "example-selector", role: "group", "aria-label": "Examples" });
  bar.append(presets);
  const dims = choice(bar, "Unknowns", [[2, "2 unknowns"], [3, "3 unknowns"]], 2, () => {
    build();
    pick("One answer");
  });
  const { picture, numbers } = split(root);
  const space = new Space(picture, "Each equation as a line or a plane. The place that they share is the answer.", { handles });
  const row = h("div", { class: "grid-row" });
  numbers.append(row);
  const out = readouts(numbers, { x: "Answer", condition: "Condition number", off: "Answer is off by up to" });
  const error = controls(picture).slider("Each number of b is off by up to", { min: 0, max: 0.5, step: 0.05, value: 0, format: (v) => `±${num(v)}` }, () => change());
  const walk = stepper(numbers, { show });
  let [n, a, b] = [2, [], []];
  let [grids, answer, corners] = [{}, {}, []];
  let shared = [0, 0];

  function handles() {
    // A line can be dragged, which changes the number on the right.
    if (n !== 2) return [];
    return [0, 1].flatMap((i) => {
      const at = grip(i);
      return at ? [{ at, move: (p) => {
        b = b.with(i, Math.round((a[2 * i] * p[0] + a[2 * i + 1] * p[1]) * 10) / 10);
        mark("");
        change();
      } }] : [];
    });
  }

  /** The place on line i where one can take hold of it. */
  function grip(i) {
    const normal = [a[2 * i], a[2 * i + 1]];
    const long = size(normal);
    if (long < 1e-9) return null;
    const { view } = space;
    const middle = [view.target[0], view.target[1]];
    const foot = plus(middle, normal, (b[i] - normal[0] * middle[0] - normal[1] * middle[1]) / long ** 2);
    const along = times([-normal[1], normal[0]], (normal[1] > 0 ? -1 : 1) / long);
    return plus(foot, along, ((0.36 + 0.07 * i) * Math.min(view.width, 1.4 * view.height)) / view.scale);
  }

  function mark(name) {
    for (const button of presets.children) button.classList.toggle("active", button.textContent === name);
  }

  function pick(name) {
    [a, b] = PRESETS[n][name];
    mark(name);
    error.value = name === "Nearly parallel" ? 0.2 : 0;
    walk.restart();
    space.goal = null;
    change(0);
  }

  function build() {
    n = dims.value;
    space.flat = n === 2;
    row.replaceChildren();
    const edit = (r, c, value) => {
      if (c < n) a = a.with(r * n + c, value);
      else b = b.with(r, value);
      mark("");
      change();
    };
    const heads = [...NAMES.slice(0, n), "="];
    grids = {
      start: matrixGrid(row, { name: "Your equations", rows: n, cols: n + 1, bar: n, heads, onEdit: edit }),
      now: matrixGrid(row, { name: "After this step", rows: n, cols: n + 1, bar: n, heads }),
    };
    presets.replaceChildren(...Object.keys(PRESETS[n]).map((name) => h("button", { type: "button", onclick: () => pick(name) }, name)));
  }

  /** The flat list of the library as objects: 5 numbers for the action, then the order, A and b. */
  function read() {
    const flat = [...solveSteps(n, a, b)];
    const long = 5 + n + n * n + n;
    return Array.from({ length: flat.length / long }, (_, s) => {
      const part = flat.slice(s * long, (s + 1) * long);
      const [kind, column, line, other, factor] = part;
      const rows = Array.from({ length: n }, (_, i) => part.slice(5 + n + i * n, 5 + n + (i + 1) * n));
      return { kind, column, row: line, other, factor, order: part.slice(5, 5 + n), rows, b: part.slice(5 + n + n * n) };
    });
  }

  function readAnswer() {
    const [count, ...rest] = solveAnswer(n, a, b);
    if (count === 1) return { x: rest };
    if (count === 0) return { row: rest[0] };
    const directions = [];
    for (let i = n; i < rest.length; i += n) directions.push(rest.slice(i, i + n));
    return { point: rest.slice(0, n), directions };
  }

  function explain(step, before, steps) {
    const thing = n === 2 ? "line" : "plane";
    const { kind, column, row: line, other, factor } = step;
    const now = equation(step.rows[line], step.b[line]);
    if (kind === START)
      return n === 2
        ? "Every equation is a line: all points (x, y) for which it is true. We look for the point where both are true. Drag a line, or change the numbers."
        : "Every equation is a plane: all points (x, y, z) for which it is true. We look for the point where all three are true. Drag to look around.";
    if (kind === SWAP) {
      const [here, there] = [before.rows[line][column], before.rows[other][column]];
      const why = here === 0 ? `Row ${line + 1} has a 0 where we need a number to divide by` : `Row ${other + 1} has the larger number in front of ${NAMES[column]}, ${num(there)} against ${num(here)}`;
      return `${why}, so the two rows change places. The ${thing}s stay as they are.`;
    }
    if (kind === SUBTRACT) {
      const how = `Row ${line + 1} ${factor < 0 ? "plus" : "minus"} ${num(Math.abs(factor))} times row ${other + 1} leaves ${now}, without ${NAMES[column]}.`;
      const gone = step.rows[line].every((v) => v === 0);
      if (gone && Math.abs(step.b[line]) > 1e-12) return `${how} Its ${thing} runs away to infinity, because it shares no point with the other${n === 2 ? "" : "s"}.`;
      if (gone) return `${how} Its ${thing} is gone, because it said the same as the others.`;
      return `${how} Its ${thing} turns, but the point that they share stays where it is.`;
    }
    if (kind === NO_PIVOT) {
      if (step !== steps.at(-1)) return `No row is left with a number in front of ${NAMES[column]}, so the next row looks at the next unknown.`;
      if (answer.point) return `No number is left in front of ${NAMES[column]}, and 0 = 0 is always true. So ${NAMES[column]} can be anything: every point ${n === 2 ? "of this line" : "that all planes share"} is an answer.`;
      return `The last row says 0 = ${num(step.b[answer.row])}, and that is never true. There is no answer: no point lies on ${n === 2 ? "both lines" : "all three planes"}.`;
    }
    const known = NAMES.slice(line + 1, n);
    const old = equation(before.rows[line], before.b[line]);
    const how = known.length ? `Put ${known.map((name, i) => `${name} = ${num(step.b[line + 1 + i])}`).join(" and ")} into ${old}` : `${old} has only one unknown left`;
    const end = line ? "" : ` The answer is ${point(answer.x)}.`;
    return `${how}: ${NAMES[line]} = ${num(step.b[line])}. Now this ${thing} is ${n === 2 ? (line ? "level" : "upright") : `at a right angle to the ${NAMES[line]} axis`}.${end}`;
  }

  function change(at) {
    const steps = read();
    answer = readAnswer();
    steps.forEach((step, i) => (step.text = explain(step, steps[i - 1], steps)));
    const condition = conditionNumber(n, a);
    corners = [];
    if (answer.x && error.value) {
      const flat = [...solveCorners(n, a, b, error.value)];
      corners = Array.from({ length: 2 ** n }, (_, i) => flat.slice(i * n, (i + 1) * n));
    }
    const off = Math.max(0, ...corners.map((corner) => size(plus(corner, answer.x ?? corner, -1))));
    out.set({
      x: answer.x ? point(answer.x) : answer.point ? "many" : "none",
      condition: Number.isFinite(condition) ? num(Number(condition.toPrecision(3))) : "∞",
      off: answer.x ? num(off) : "–",
    });
    shared = answer.x ?? answer.point ?? middle();
    if (n === 2) space.aim([shared.map((x) => x - 3), shared.map((x) => x + 3), ...(size(shared) < 7 ? [[0, 0]] : []), ...corners]);
    else space.aim([[-1, -1, -1], [1, 1, 1]].map((d) => plus(shared, d, REACH)));
    walk.set(steps, at);
  }

  /** Between the lines, if they never meet: the mean of the points that are closest to zero. */
  function middle() {
    const feet = b.map((d, i) => {
      const normal = a.slice(i * n, (i + 1) * n);
      const long = size(normal);
      return long ? times(normal, d / long ** 2) : normal;
    });
    return feet.reduce((sum, p) => plus(sum, p), Array(n).fill(0)).map((x) => x / n);
  }

  const paint = (i) => [colors.s1, colors.s2, colors.s3][i];
  const tags = (order) => order.map((i) => [`${i + 1}`, `s${i + 1}`]);

  function show(step) {
    const { kind, column, row: line, other } = step;
    const flat = step.rows.flatMap((r, i) => [...r, step.b[i]]);
    grids.start.set(a.flatMap((x, i) => (i % n === n - 1 ? [x, b[(i + 1) / n - 1]] : [x])), { tags: tags(b.map((_, i) => i)) });
    grids.now.set(flat, {
      tags: tags(step.order),
      mark(r, c) {
        if (kind === START) return "";
        if (kind === SWAP) return r === line && c === column ? "pivot" : r === line || r === other ? "row" : "";
        if (kind === SUBTRACT) {
          if (r === other) return c === column ? "pivot" : "row";
          if (r === line) return c === column ? "zero new" : c > column ? "new" : "zero";
        }
        if (kind === NO_PIVOT) return r >= column && c < n ? "zero col" : r >= column ? "col" : "";
        if (kind > NO_PIVOT && r === line) return c === n ? "new" : c === r ? "row" : "zero";
        return c < n && step.rows[r][c] === 0 ? "zero" : kind > NO_PIVOT && r > line ? "done" : "";
      },
    });
    draw();
  }

  /** Equation e between two steps, as a direction and a number. Both ends are true at the same points. */
  function moving(e) {
    const { from, to, t } = walk;
    const [f, g] = [from, to].map((step) => {
      const i = step.order.indexOf(e);
      const long = size(step.rows[i]);
      return long > 1e-9 ? { normal: times(step.rows[i], 1 / long), d: step.b[i] / long } : { normal: step.rows[i], d: step.b[i], gone: true };
    });
    if (f.gone || g.gone) return { normal: blend(f.normal, g.normal, t), d: f.d + (g.d - f.d) * t };
    const turn = f.normal.reduce((sum, x, i) => sum + x * g.normal[i], 0) < 0 ? -1 : 1;
    return { normal: blend(times(f.normal, turn), g.normal, t), d: f.d * turn + (g.d - f.d * turn) * t };
  }

  function draw() {
    space.start();
    if (n === 2) drawLines();
    else drawPlanes();
    if (answer.x) {
      space.dot(answer.x, colors.ink, { radius: 7, lift: 9e4 });
      space.label(space.pixel(answer.x, 0, -24), point(answer.x));
    }
    space.finish();
  }

  function drawLines() {
    space.ground();
    const moved = walk.index > 0;
    const started = b.map((d, i) => [[a[2 * i], a[2 * i + 1]], d]);
    if (corners.length) {
      // All lines that b could mean, and the points where two of them can meet.
      started.forEach(([normal, d], i) => {
        const wide = (2 * error.value * space.view.scale) / size(normal);
        space.wholeLine(normal, d, fade(paint(i), 0.2), wide, { lift: -30 });
      });
      space.polygon([0, 1, 3, 2].map((i) => corners[i]), { fill: fade(colors.low, 0.4), stroke: colors.low, width: 2, lift: 10 });
    }
    if (moved) started.forEach(([normal, d], i) => space.wholeLine(normal, d, fade(paint(i), 0.5), 1.6, { dash: [6, 5], lift: -5 }));
    for (const e of [0, 1]) {
      const { normal, d } = moving(e);
      space.wholeLine(normal, d, paint(e), corners.length && !walk.index ? 1.8 : 3.4);
    }
    handles().forEach(({ at }) => {
      const i = started.findIndex(([normal, d]) => Math.abs(normal[0] * at[0] + normal[1] * at[1] - d) < 1e-6 * (1 + size(normal)));
      space.handle(at, paint(i));
    });
  }

  function drawPlanes() {
    space.cube(shared, REACH);
    space.planes([0, 1, 2].map((e) => {
      const { normal, d } = moving(e);
      return [normal, d, paint(e)];
    }), shared, REACH);
    if (answer.directions?.length === 1) {
      const [way] = answer.directions;
      const far = times(way, REACH / Math.max(...way.map(Math.abs)));
      space.line(plus(shared, far, -1), plus(shared, far), colors.ink, 4.5, { lift: 100 });
    }
    if (corners.length)
      for (let bits = 0; bits < 8; bits++)
        for (const bit of [1, 2, 4]) if (!(bits & bit)) space.line(corners[bits], corners[bits | bit], colors.low, 2, { lift: 200 });
  }

  build();
  pick("One answer");
  return {
    frame(dt) {
      const moved = walk.tick(dt);
      if (space.tick(dt) || moved) draw();
    },
    redraw: draw,
  };
}

lab("sec-solve", mount);
