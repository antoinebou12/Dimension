/**
 * Vectors as arrows: the sum tip to tail, the dot product as a shadow, and the length. All results
 * come from the library (`mathlib/src/linear/combination.rs` and `Vector`).
 */
import { colors, fade } from "../../demos/js/view.js";
import { choice, h, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, plus, size, times } from "./space.js";

const NAMES = ["x", "y", "z"];
const WAYS = { x: ["to the right", "to the left"], y: ["up", "down"], z: ["up", "down"] };
const PRESETS = {
  2: {
    "Any two": [[2, 3], [4, 1]],
    "Right angle": [[2, 1], [-1.5, 3]],
    "Against each other": [[3, 1], [-2, 1]],
    "Same direction": [[1, 0.5], [3, 1.5]],
    "3, 4, 5": [[3, 4], [2, -1]],
  },
  3: {
    "Any two": [[2, 1, 2], [1, 3, 1]],
    "Right angle": [[2, 1, 2], [-1, 3, -0.5]],
    "Against each other": [[2, 1, 2], [-2, 1, -1]],
    "Same direction": [[1, 1, 0.5], [2, 2, 1]],
    "1, 2, 2, 3": [[1, 2, 2], [2, -1, 1]],
  },
};
const degrees = (angle) => `${Math.round((angle * 180) / Math.PI)}°`;
/** Numbers below zero in brackets, for sums and products. */
const term = (x) => (x < 0 ? `(${num(x)})` : num(x));

function mount(root, { WasmVector, dotSteps, shadowOn }) {
  const bar = h("div", { class: "lab-bar" });
  root.append(bar);
  const mode = choice(bar, "What to do", [["sum", "Add"], ["dot", "Dot product"], ["length", "Length"]], "sum", () => {
    walk.restart();
    change(0);
  });
  const dims = choice(bar, "Dimensions", [[2, "2D"], [3, "3D"]], 2, (n) => {
    space.flat = n === 2;
    build();
    pick("Any two");
  });
  const { picture, numbers } = split(root);
  const space = new Space(picture, "The vectors a and b as arrows. Drag their tips.", { handles });
  const row = gridRow(numbers);
  const presets = h("div", { class: "example-selector", role: "group", "aria-label": "Examples" });
  const out = readouts(numbers, { sum: "a + b", dot: "a · b", a: "Length of a", b: "Length of b", angle: "Angle" });
  numbers.append(presets);
  const walk = stepper(numbers, { show });
  let [a, b] = PRESETS[2]["Any two"];
  let [grids, facts] = [{}, {}];

  /** The library works with its own vectors. They are given back as soon as the numbers are read. */
  function compute() {
    const all = [a, b].map((v) => WasmVector.fromArray(v));
    all.push(all[0].add(all[1]));
    const [sum, long] = [[...all[2].toArray()], all.map((v) => v.norm())];
    all.forEach((v) => v.free());
    const both = (u, v) => {
      const flat = [...dotSteps(u, v)];
      return u.map((_, i) => ({ product: flat[2 * i], sum: flat[2 * i + 1] }));
    };
    const [length, angle, ...rest] = shadowOn(a, b);
    const n = a.length;
    facts = { sum, long, dot: both(a, b), squares: both(a, a), length, angle, along: rest.slice(0, n), across: rest.slice(n) };
  }

  function handles() {
    const arrows = [{ at: a, move: (p) => ((a = p), change()) }];
    if (mode.value !== "length") arrows.push({ at: b, move: (p) => ((b = p), change()) });
    return arrows;
  }

  function pick(name) {
    [a, b] = PRESETS[dims.value][name];
    for (const button of presets.children) button.classList.toggle("active", button.textContent === name);
    change();
  }

  function build() {
    const n = dims.value;
    row.replaceChildren();
    const edit = (name) => (r, _, value) => {
      if (name === "a") a = a.with(r, value);
      else b = b.with(r, value);
      change();
    };
    const sign = () => row.appendChild(h("b"));
    const grid = (name, options) => matrixGrid(row, { name, rows: n, cols: 1, ...options });
    grids = { a: grid("a", { color: "s1", onEdit: edit("a") }), sign: sign(), b: grid("b", { color: "s2", onEdit: edit("b") }), equal: sign(), result: grid("", { color: "s3" }) };
    grids.total = matrixGrid(row, { name: "sum", rows: 1, cols: 1, color: "s3" });
    presets.replaceChildren(...Object.keys(PRESETS[n]).map((name) => h("button", { type: "button", onclick: () => pick(name) }, name)));
  }

  const STEPS = {
    sum: () => {
      const go = a.map((x, i) => `${num(Math.abs(x))} ${dims.value === 3 && i < 2 ? `along ${NAMES[i]}` : WAYS[NAMES[i]][x < 0 ? 1 : 0]}`).join(", ");
      return [
        { text: `A vector says how far to go in each direction. The arrow a goes ${go}. Drag the tips, or type other numbers.` },
        { text: "To add two vectors, walk along a first and then along b. So b moves to the tip of a. It keeps its length and direction." },
        { text: `The sum leads straight from the start to the end of this walk. Each row is added on its own: ${a.map((x, i) => `${num(x)} + ${term(b[i])} = ${num(facts.sum[i])}`).join(", ")}.`, sum: true },
        { text: "First b and then a leads to the same place. Both walks together form a parallelogram, and the sum is its diagonal.", sum: true },
      ];
    },
    dot: () => {
      const total = facts.dot.at(-1).sum;
      const turn = Math.abs(total) < 1e-9 ? "It is zero, so a and b meet at a right angle"
        : total > 0 ? "It is positive, so a and b point roughly the same way, with less than 90° between them"
          : "It is negative, so a and b point away from each other, with more than 90° between them";
      return [
        { text: `The dot product makes one number out of two vectors. It tells how much they point the same way. The angle here is ${Number.isNaN(facts.angle) ? "not defined, because an arrow has no length" : degrees(facts.angle)}.`, rows: 0 },
        ...facts.dot.map(({ product, sum }, i) => ({
          text: `Multiply the ${NAMES[i]} of both: ${num(a[i])} · ${term(b[i])} = ${num(product)}.${i ? ` Together with the numbers before, that is ${num(sum)}.` : ""}`,
          rows: i + 1,
        })),
        { text: `The sum ${num(total)} is the dot product a · b. ${turn}.`, rows: 3, done: true },
        { text: `The same number as a picture: light falls straight onto the line through b, and a throws a shadow of length ${num(facts.length)}${facts.length < 0 ? ", with a minus because it points against b" : ""}. Shadow × length of b = ${num(facts.length)} · ${num(facts.long[1])} = ${num(total)}.`, rows: 3, done: true, shadow: true },
      ];
    },
    length: () => {
      const total = facts.squares.at(-1).sum;
      return [
        { text: "How long is the arrow a? Its numbers are steps along the axes, and these steps meet at right angles.", rows: 0 },
        ...facts.squares.map(({ product, sum }, i) => ({
          text: i === 0 ? `The first step is ${num(Math.abs(a[0]))} long. Its square is ${num(product)}.`
            : i === 1 ? `The second step, ${num(Math.abs(a[1]))}, is at a right angle to the first. Pythagoras adds the squares: ${num(facts.squares[0].product)} + ${num(product)} = ${num(sum)}.`
              : `The third step, ${num(Math.abs(a[2]))}, goes straight up from the floor. That is one more right angle, so its square is added too: ${num(sum)}.`,
          rows: i + 1,
        })),
        { text: `The length is the root of the sum: √${num(total)} = ${num(facts.long[0])}. This sum is a · a, so the length of any vector is the root of its dot product with itself.`, rows: 3, done: true },
      ];
    },
  };

  function change(at) {
    compute();
    out.set({ sum: `(${facts.sum.map(num).join(", ")})`, dot: num(facts.dot.at(-1).sum), a: num(facts.long[0]), b: num(facts.long[1]), angle: Number.isNaN(facts.angle) ? "–" : degrees(facts.angle) });
    walk.set(STEPS[mode.value](), at);
    space.aim([a.map(() => 0), a, ...(mode.value === "length" ? [] : [b]), ...(mode.value === "sum" ? [facts.sum] : [facts.along])]);
  }

  function show(step, index) {
    const { sum, dot, squares } = facts;
    const only = mode.value === "length";
    const adding = mode.value === "sum";
    const active = !adding && step.rows && !step.done ? step.rows - 1 : -1;
    const mark = (r) => (r === active ? "row" : "");
    grids.a.set(a, { mark });
    grids.b.set(b, { mark });
    grids.b.element.hidden = grids.sign.hidden = only;
    for (const cell of numbers.querySelectorAll("[data-value]")) cell.parentElement.hidden = only && cell.dataset.value !== "a";
    grids.sign.textContent = adding ? "+" : "·";
    grids.equal.textContent = only ? "→" : "=";
    const products = (only ? squares : dot).map(({ product }, i) => (i < step.rows ? product : NaN));
    grids.result.set(adding ? (step.sum ? sum : a.map(() => NaN)) : products, {
      name: adding ? "a + b" : only ? "squares" : "products",
      mark: (r) => (r === active || (adding && index === 2) ? "new" : ""),
    });
    grids.total.element.hidden = adding;
    if (!adding) {
      const upTo = (only ? squares : dot)[Math.min(step.rows, a.length) - 1]?.sum ?? NaN;
      grids.total.set([only && step.done ? facts.long[0] : upTo], { name: only && step.done ? "length" : "sum", mark: () => (step.rows ? "new" : "") });
    }
    draw();
  }

  function draw() {
    space.start();
    const zero = a.map(() => 0);
    space.ground({ reach: Math.max(2, ...a.map(Math.abs), ...b.map(Math.abs)) });
    ({ sum: drawSum, dot: drawDot, length: drawLength })[mode.value](zero, walk.index, walk.t);
    if (space.flat === false) for (const [p, color] of mode.value === "length" ? [] : [[a, colors.s1], [b, colors.s2]]) plumb(p, color);
    for (const { at } of handles()) space.handle(at, at === a ? colors.s1 : colors.s2);
    space.finish();
  }

  /** In space, a dashed line down to the floor shows how high a point is. */
  function plumb(p, color) {
    space.line(p, [p[0], p[1], 0], fade(color, 0.7), 1.3, { dash: [3, 4] });
    space.line([0, 0, 0], [p[0], p[1], 0], fade(color, 0.35), 1.3, { dash: [3, 4] });
  }

  function drawSum(zero, index, t) {
    const { sum } = facts;
    const slide = index === 0 ? 0 : index === 1 ? t : 1;
    if (index === 3) space.polygon([zero, a, sum, b], { fill: fade(colors.s3, 0.14 * t), lift: -10 });
    space.arrow(zero, a, colors.s1, { name: "a", away: index ? sum.map((x) => x / 2) : undefined });
    if (index) space.arrow(zero, b, fade(colors.s2, index === 3 ? 0.3 + 0.7 * t : 0.3), { width: 2.4 });
    const start = times(a, slide);
    space.arrow(start, plus(start, b), colors.s2, { name: "b", away: index ? times(sum, 0.5) : undefined });
    if (index === 3) space.arrow(b, plus(b, a), fade(colors.s1, 0.3 + 0.5 * t), { width: 2.4 });
    if (index >= 2) space.arrow(zero, index === 2 ? times(sum, t) : sum, colors.s3, { width: 4.2, name: "a + b", away: index === 2 ? a : undefined, lift: 1 });
  }

  function drawDot(zero, index, t) {
    const { along, across, angle, long } = facts;
    const step = walk.to;
    const shine = step.shadow ? t : 0;
    if (long[1] > 0) {
      const far = times(b, 40 / long[1]);
      space.line(times(far, -1), far, fade(colors.s2, 0.45), 1.3, { dash: [6, 5], lift: -20 });
    }
    drawAngle(angle, across, long);
    if (step.shadow && long[1] > 0) {
      const foot = blend(a, along, shine);
      space.polygon([zero, a, foot], { fill: fade(colors.s3, 0.12), lift: -5 });
      for (const part of [0.25, 0.5, 0.75, 1]) space.line(times(a, part), blend(times(a, part), times(along, part), shine), fade(colors.muted, 0.8), 1.3, { dash: [3, 4] });
      space.line(zero, times(along, shine), colors.s3, 8, { lift: 3 });
      if (shine === 1) space.beside(zero, along, `shadow ${num(facts.length)}`, colors.s3, a);
    }
    space.arrow(zero, a, colors.s1, { name: "a", lift: 4 });
    space.arrow(zero, b, colors.s2, { name: "b", lift: 4 });
  }

  /** The angle between a and b as an arc, or as a small square if it is a right one. */
  function drawAngle(angle, across, long) {
    if (Number.isNaN(angle)) return;
    const reach = Math.min(0.32 * Math.min(long[0], long[1]), 60 / space.view.scale);
    const u = times(b, reach / long[1]);
    const v = size(across) > 1e-9 ? times(across, reach / size(across)) : a.map(() => 0);
    const at = (w) => plus(times(u, Math.cos(w)), v, Math.sin(w));
    const right = Math.abs(angle - Math.PI / 2) < 1e-6;
    const points = right ? [times(u, 0.55), times(plus(u, v), 0.55), times(v, 0.55)] : Array.from({ length: 25 }, (_, i) => at((angle * i) / 24));
    points.slice(1).forEach((p, i) => space.line(points[i], p, colors.ink, 1.8, { lift: 2 }));
    space.label(space.pixel(times(at(angle / 2), 1.0 + 24 / space.view.scale / reach)), degrees(angle), colors.ink);
  }

  function drawLength(zero, index, t) {
    const { long } = facts;
    const steps = Math.min(walk.to.rows, a.length);
    const legs = [colors.s2, colors.s3, colors.low];
    const corners = [zero, ...a.map((_, i) => a.map((x, k) => (k <= i ? x : 0)))];
    for (let i = 0; i < steps; i++) {
      const grown = i === steps - 1 && !walk.to.done ? t : 1;
      space.line(corners[i], blend(corners[i], corners[i + 1], grown), legs[i], 4, { lift: 1 });
      if (Math.abs(a[i]) > 0.05 && grown === 1) space.beside(corners[i], corners[i + 1], num(Math.abs(a[i])), legs[i], i ? zero : a);
      if (i && grown === 1) corner(corners[i], times(corners[i], -1), plus(corners[i + 1], corners[i], -1));
    }
    if (a.length === 3 && steps >= 2) space.line(zero, corners[2], fade(colors.ink, 0.6), 1.6, { dash: [5, 4] });
    const name = walk.to.done ? `a, length ${num(long[0])}` : "a";
    space.arrow(zero, a, colors.s1, { name, away: walk.to.done ? corners[1] : undefined, width: walk.to.done ? 4.5 : 3.2, lift: 3 });
  }

  /** A small square where two ways from a point meet at a right angle. */
  function corner(at, ...ways) {
    if (ways.some((way) => size(way) < 1e-9)) return;
    const [u, v] = ways.map((way) => times(way, 12 / space.view.scale / size(way)));
    space.line(plus(at, u), plus(plus(at, u), v), colors.ink, 1.3, { lift: 2 });
    space.line(plus(at, v), plus(plus(at, u), v), colors.ink, 1.3, { lift: 2 });
  }

  build();
  pick("Any two");
  return {
    frame(dt) {
      const moved = walk.tick(dt);
      if (space.tick(dt) || moved) draw();
    },
    redraw: draw,
  };
}

lab("sec-vector", mount);
