/**
 * Matrix × vector: the matrix carries the whole plane along, the columns say where the two base
 * arrows land, and the result is a mix of the columns. The products and the determinant come from the
 * library (`mathlib/src/linear/combination.rs` and `det`).
 */
import { colors, fade } from "../../demos/js/view.js";
import { choice, h, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, column, plus, times } from "./space.js";

const PRESETS = {
  mix: ["Any matrix", [1.5, -1, 0.5, 1], [2, 1]],
  turn: ["Turn", [0.8, -0.6, 0.6, 0.8], [2, 1]],
  stretch: ["Stretch", [2, 0, 0, 0.5], [1.5, 2]],
  shear: ["Shear", [1, 1, 0, 1], [1, 2]],
  mirror: ["Mirror", [0, 1, 1, 0], [3, 1]],
  flat: ["Flatten", [2, 1, 1, 0.5], [1, 1.5]],
};
const REACH = 12;
/** The letter F, because one sees at once if it was turned or mirrored. */
const LETTER = [[0.3, 0.18], [0.3, 0.84], [0.76, 0.84], [0.76, 0.7], [0.45, 0.7], [0.45, 0.57], [0.68, 0.57], [0.68, 0.43], [0.45, 0.43], [0.45, 0.18]];

const apply = (m, p) => [m[0] * p[0] + m[1] * p[1], m[2] * p[0] + m[3] * p[1]];

/** The way from doing nothing to A: it turns and stretches at the same time, so nothing shrinks on the way. */
function between(m, t) {
  const angle = Math.atan2(m[2] - m[1], m[0] + m[3]);
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const stretch = [c * m[0] + s * m[2], c * m[1] + s * m[3], c * m[2] - s * m[0], c * m[3] - s * m[1]];
  const part = blend([1, 0, 0, 1], stretch, t);
  const [ct, st] = [Math.cos(angle * t), Math.sin(angle * t)];
  return [ct * part[0] - st * part[2], ct * part[1] - st * part[3], st * part[0] + ct * part[2], st * part[1] + ct * part[3]];
}

const pair = (p) => `(${p.map(num).join(", ")})`;

function mount(root, { columnSteps, determinant }) {
  const preset = choice(root, "Matrices", Object.entries(PRESETS).map(([key, [name]]) => [key, name]), "mix", (key) => {
    [, A, v] = PRESETS[key];
    change();
    walk.go(0);
    walk.play();
  });
  const { picture, numbers } = split(root);
  const space = new Space(picture, "The plane with its grid, carried along by the matrix. Drag the tips of the arrows.", { handles });
  let [, A, v] = PRESETS.mix;
  let [parts, y, area] = [[], [], 1];

  const top = gridRow(numbers);
  const sign = (row, text) => row.append(h("b", {}, text));
  const edit = (list, place) => (r, c, value) => {
    const next = list().with(place(r, c), value);
    list === matrix ? (A = next) : (v = next);
    preset.value = "";
    change();
  };
  const [matrix, input] = [() => A, () => v];
  const grids = {};
  grids.A = matrixGrid(top, { name: "A", rows: 2, cols: 2, onEdit: edit(matrix, (r, c) => 2 * r + c) });
  sign(top, "×");
  grids.v = matrixGrid(top, { name: "v", rows: 2, cols: 1, onEdit: edit(input, (r) => r) });
  sign(top, "=");
  grids.y = matrixGrid(top, { name: "y", rows: 2, cols: 1, color: "s3" });
  const below = gridRow(numbers);
  for (const line of [top, below]) line.classList.add("compact");
  grids.first = matrixGrid(below, { rows: 2, cols: 1, color: "s1" });
  sign(below, "+");
  grids.second = matrixGrid(below, { rows: 2, cols: 1, color: "s2" });
  sign(below, "=");
  grids.sum = matrixGrid(below, { name: "y", rows: 2, cols: 1, color: "s3" });
  const out = readouts(numbers, { det: "Determinant of A", area: "An area of 1 becomes", side: "The plane is" });
  const walk = stepper(numbers, { show });

  function handles() {
    const list = [{ at: v, move: (p) => ((v = p), change()) }];
    if (walk.index) {
      for (const j of [0, 1])
        list.push({ at: column(A, 2, j), move: (p) => {
          A = A.map((x, i) => (i % 2 === j ? p[i >> 1] : x));
          preset.value = "";
          change();
        } });
    }
    return list;
  }

  function change() {
    const flat = [...columnSteps(2, A, v)];
    parts = [flat.slice(0, 2), flat.slice(4, 6)];
    y = flat.slice(6, 8);
    area = determinant(2, A);
    const [first, second] = [column(A, 2, 0), column(A, 2, 1)];
    const flatNow = Math.abs(area) < 1e-9;
    out.set({ det: num(area), area: num(Math.abs(area)), side: flatNow ? "flat now" : area < 0 ? "turned over" : "not turned over" });
    walk.set([
      { text: `v = ${pair(v)} is a recipe: ${num(v[0])} times the blue arrow to the right, and ${num(v[1])} times the orange arrow up. Now A carries the whole plane to a new place.` },
      { text: `The columns of A say where the two arrows land: the blue one at ${pair(first)}, the orange one at ${pair(second)}. All grid lines go along. They stay straight, parallel and evenly spaced.` },
      { text: `The recipe stays the same. v₁ = ${num(v[0])} says how much of the first column: ${num(v[0])} · ${pair(first)} = ${pair(parts[0])}.` },
      { text: `Then v₂ = ${num(v[1])} times the second column, which is ${pair(parts[1])}. Together this leads to y = ${pair(y)}. So A v is a mix of the columns of A.` },
      { text: flatNow
        ? "The two columns point along the same line, so the whole plane falls onto it, and the square has no area left. The determinant is 0. Many v end at the same y, so there is no way back."
        : `The square between the two arrows had the area 1. ${Math.abs(Math.abs(area) - 1) < 1e-9 ? "It still has, so the factor for every area is 1." : `Now it is ${num(Math.abs(area))}, and every other area ${Math.abs(area) > 1 ? "grows" : "shrinks"} by the same factor.`} This factor is the determinant.${area < 0 ? " It has a minus, because the plane was turned over, like a page. Look at the letter F." : ""}` },
    ]);
    const corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map((p) => apply(A, p));
    space.aim([[0, 0], [1, 1], v, y, parts[0], parts[1], ...corners], { least: 2.2 });
  }

  function show(_, index) {
    const color = (c) => ((index === 2 && c === 0) || (index === 1 && c === 0) ? "row" : (index === 3 && c === 1) || (index === 1 && c === 1) ? "col" : "");
    grids.A.set(A, { mark: (_, c) => color(c) });
    grids.v.set(v, { mark: (r) => (index === 2 && r === 0 ? "row" : index === 3 && r === 1 ? "col" : "") });
    const empty = [NaN, NaN];
    const [first, second, sum] = [index >= 2 ? parts[0] : empty, index >= 3 ? parts[1] : empty, index >= 3 ? y : empty];
    grids.first.set(first, { name: `${num(v[0])} × column 1`, mark: () => (index === 2 ? "row" : "") });
    grids.second.set(second, { name: `${num(v[1])} × column 2`, mark: () => (index === 3 ? "col" : "") });
    grids.y.set(sum, { mark: () => (index === 3 ? "new" : "") });
    grids.sum.set(sum, { mark: () => (index === 3 ? "new" : "") });
    draw();
  }

  function draw() {
    const { index, t } = walk;
    const now = index === 0 ? [1, 0, 0, 1] : index === 1 ? between(A, t) : A;
    const at = (p) => apply(now, p);
    const zero = [0, 0];
    space.start();
    space.ground({ names: ["", ""] });
    for (let i = -REACH; i <= REACH; i++) {
      const strong = i ? 0.42 : 0.75;
      space.line(at([-REACH, i]), at([REACH, i]), fade(colors.s1, strong), i ? 1.2 : 2, { lift: -40 });
      space.line(at([i, -REACH]), at([i, REACH]), fade(colors.s2, strong), i ? 1.2 : 2, { lift: -40 });
    }
    const last = index === 4;
    space.polygon([[0, 0], [1, 0], [1, 1], [0, 1]].map(at), { fill: fade(colors.s3, last ? 0.2 + 0.25 * t : 0.2), stroke: last ? colors.s3 : undefined, width: 2.5, lift: -30 });
    space.polygon(LETTER.map(at), { fill: fade(colors.ink, 0.55), lift: -25 });
    if (last) {
      const [from, far] = [space.pixel([0, 0]), space.pixel(at([1, 1]))];
      const long = Math.hypot(far[0] - from[0], far[1] - from[1]) || 1;
      space.label([far[0] + ((far[0] - from[0]) / long) * 34, far[1] + ((far[1] - from[1]) / long) * 18], `area ${num(Math.abs(area))}`, colors.s3);
    }

    // The recipe: v₁ steps along the first arrow, then v₂ along the second.
    const [one, two] = [at([1, 0]), at([0, 1])];
    const middle = at(v);
    if (index === 0 || index >= 2) {
      const long = index === 2 ? t : 1;
      const corner = times(one, v[0] * long);
      space.arrow(zero, corner, fade(colors.s1, 0.6), { width: 7, lift: 2 });
      if (index !== 2) space.arrow(corner, plus(corner, two, v[1] * (index === 3 ? t : 1)), fade(colors.s2, 0.6), { width: 7, lift: 2 });
    }
    space.arrow(zero, one, colors.s1, { name: index ? "column 1" : "", lift: 4 });
    space.arrow(zero, two, colors.s2, { name: index ? "column 2" : "", lift: 4 });
    if (index) space.arrow(zero, v, fade(colors.ink, 0.45), { width: 2, name: "v", lift: 3 });
    const done = index === 1 || (index === 3 && t > 0.6) || last;
    if (!index) space.arrow(zero, v, colors.ink, { name: "v", lift: 5 });
    else if (done) space.arrow(zero, middle, colors.s3, { width: 4, name: index === 1 && t < 1 ? "" : "y", lift: 5 });
    handles().forEach(({ at: p }, i) => (i === 0 || t === 1) && space.handle(p, [colors.ink, colors.s1, colors.s2][i]));
    space.finish();
  }

  change();
  return {
    frame(dt) {
      const moved = walk.tick(dt);
      if (space.tick(dt) || moved) draw();
    },
    redraw: draw,
  };
}

lab("sec-matrix-vector", mount);
