/** SVD: a circle becomes an ellipse, how mathlib computes it, and a picture as a sum of layers. */
import { colors, fade, mix } from "../../demos/js/view.js";
import { choice, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, column, plus, times } from "./space.js";
import { apply, circle, ellipsoid, mirror, note, path } from "./space-view.js";
import { layers } from "./svd-layers.js";

const FLAT = {
  lean: { name: "Stretch and lean", a: [2, 1, 0, 1] },
  shear: { name: "Shear", a: [1, 1, 0, 1] },
  turn: { name: "Only a turn", a: [0.8, -0.6, 0.6, 0.8] },
  mirror: { name: "With a mirror", a: [0.5, 1.5, 1.5, 0.5] },
  line: { name: "Flat: rank 1", a: [1, 2, 0.5, 1] },
};
const SOLID = {
  mixed: { name: "Mixed", a: [1, 2, 0, 1, 1, 1, 0, 1, 2] },
  long: { name: "One long axis", a: [2, 2, 1, 2, 3, 1, 1, 2, 2] },
  flat: { name: "Rank 2", a: [1, 0, 1, 1, 1, 2, 0, 1, 1] },
};
const SMALL = "₁₂₃";
const THREE = ["s1", "s2", "s4"];
const DEGREES = 180 / Math.PI;
/** Where the pair of arrows starts: a place where the images have no right angle. */
const START = -0.35;

const rotation = (angle) => [Math.cos(angle), -Math.sin(angle), Math.sin(angle), Math.cos(angle)];
const product = (a, b, n) => Array.from({ length: n * n }, (_, i) =>
  Array.from({ length: n }, (_, k) => a[Math.floor(i / n) * n + k] * b[k * n + (i % n)]).reduce((x, y) => x + y, 0));
const nameOf = (presets, a) => Object.keys(presets).find((id) => String(presets[id].a) === String(a)) ?? "";
const buttons = (root, presets, first, load) =>
  choice(root, "Matrix", Object.entries(presets).map(([id, p]) => [id, p.name]), first, (id) => load(presets[id].a));

lab("sec-svd", turns, "svd");
lab("sec-svd", sweeps, "svd-steps");
lab("sec-svd", layers, "svd-layers");

/** Turn, stretch, turn: what a 2 × 2 matrix does to a circle. */
function turns(root, lib) {
  let a = [...FLAT.lean.a];
  let [pair, parts] = [START, null];
  const preset = buttons(root, FLAT, "lean", (next) => {
    a = [...next];
    pair = START;
    walk.restart();
    change(0);
  });
  const { picture, numbers } = split(root);
  const space = new Space(picture, "A circle with two arrows at right angles, and the ellipse that the matrix makes of it", {
    handles: () => (walk.index ? [] : ends().slice(0, 2).map((p, i) => ({ at: p, move: ([x, y]) => turnTo(Math.atan2(y, x) - (i * Math.PI) / 2) }))),
  });
  const say = note(picture);
  const [first, second] = [gridRow(numbers), gridRow(numbers)];
  const grids = {
    A: matrixGrid(first, { name: "A", rows: 2, cols: 2, onEdit: edit }),
    U: matrixGrid(second, { name: "U", rows: 2, cols: 2 }),
    S: matrixGrid(second, { name: "Σ", rows: 2, cols: 2 }),
    V: matrixGrid(second, { name: "Vᵀ", rows: 2, cols: 2 }),
  };
  const facts = readouts(first, { angle: "Angle between the images", rank: "Rank" });
  const walk = stepper(numbers, { show, interval: 3, move: 1.4 });

  function edit(r, c, value) {
    a[2 * r + c] = value;
    preset.value = nameOf(FLAT, a);
    change();
  }

  /** Turns the pair of arrows by hand. */
  function turnTo(angle) {
    // Close to the right place, it snaps.
    const off = ((angle - parts.angle + Math.PI) / (Math.PI / 2) + 400) % 1;
    const near = Math.min(off, 1 - off) * 90 < 2.5;
    pair = near ? parts.angle + Math.round((angle - parts.angle) / (Math.PI / 2)) * (Math.PI / 2) : angle;
    show(walk.to);
  }

  /** The two arrows on the circle and their images. */
  function ends(angle = pair) {
    const [p, q] = [[Math.cos(angle), Math.sin(angle)], [-Math.sin(angle), Math.cos(angle)]];
    return [p, q, apply(a, p), apply(a, q)];
  }

  function change(at) {
    const [angle, long, short, flip, out] = lib.turnStretchTurn(new Float64Array(a));
    parts = { angle, long, short, flip, out };
    const flat = short < 1e-9 * Math.max(long, 1e-300);
    parts.rank = long < 1e-12 ? 0 : flat ? 1 : 2;
    const [s, t] = [num(long), num(flat ? 0 : short)];
    walk.set([
      { text: "A sends the circle to an ellipse. Follow two arrows at right angles: their images are usually not at right angles. Drag an arrow on the circle and look for the one position where they are." },
      { text: `Found: these are v₁ and v₂, the columns of V. Their images still have a right angle between them, and they are the half axes of the ellipse, ${s} and ${t} long. These lengths are the singular values.` },
      { text: `Now the same in three simple moves. First Vᵀ: turn by ${num(-angle * DEGREES)}° so that v₁ and v₂ lie on the axes. The circle stays a circle.` },
      { text: flat
        ? `Then Σ: stretch the axes by ${s} and by 0. Everything falls onto one line. This is what rank 1 means, and nothing can undo it.`
        : `Then Σ: stretch the horizontal axis by ${s} and the vertical one by ${t}. This is the only move that changes the shape.` },
      { text: `Last U: turn by ${num(out * DEGREES)}°${flip < 0 ? " and mirror, because this matrix turns shapes inside out" : ""}. This is exactly the ellipse of A, so A = U Σ Vᵀ. Every matrix can be split like this.` },
    ], at);
  }

  function show(step) {
    const { angle, long, short, flip, out } = parts;
    const at = walk.index;
    const active = (index) => () => (at === index ? "new" : at > index ? "done" : at === 0 ? "dim" : "");
    const u = product(rotation(out), [1, 0, 0, flip], 2);
    grids.A.set(a);
    grids.U.set(u, { mark: active(4) });
    grids.S.set([long, 0, 0, short], { mark: (r, c) => (r === c ? active(3)() || (at === 1 ? "new" : "") : "zero") });
    const vt = rotation(-angle);
    grids.V.set(vt, { mark: at === 1 ? () => "new" : active(2) });
    const [, , p, q] = ends(at ? angle : pair);
    const [x, y] = [Math.hypot(...p), Math.hypot(...q)];
    const between = Math.acos(Math.max(-1, Math.min(1, (p[0] * q[0] + p[1] * q[1]) / (x * y)))) * DEGREES;
    facts.set({ angle: x * y < 1e-12 ? "one is zero" : `${between.toFixed(1)}°`, rank: parts.rank });
    say(at < 2 ? "Dashed: the circle. Solid: its image, with the images of both arrows." : "The spokes show how the inside moves. Dashed: the ellipse of A, where it has to end.");
    draw(step);
  }

  /** The matrix of what has been done so far in a step, with the current move at `t`. */
  function progress(t) {
    const { angle, long, short, flip, out } = parts;
    const at = walk.index;
    const one = (step) => (at > step ? 1 : at === step ? t : 0);
    const turn = rotation(-angle * one(2));
    const stretch = [1 + (long - 1) * one(3), 0, 0, 1 + (short - 1) * one(3)];
    const last = product(rotation(out * one(4)), [1, 0, 0, flip < 0 ? 1 - 2 * one(4) : 1], 2);
    return product(last, product(stretch, turn, 2), 2);
  }

  function draw() {
    if (!parts) return;
    const at = walk.index;
    const { t } = walk;
    const rim = circle(a);
    space.aim([...rim, [1.05, 1.05], [-1.05, -1.05]], { least: 1.2 });
    space.start();
    space.ground({ names: ["", ""] });
    if (at < 2) {
      const angle = at ? pair + (parts.angle - pair) * t : pair;
      const [p, q, ap, aq] = ends(angle);
      space.polygon(rim, { fill: fade(colors.s1, 0.12), stroke: fade(colors.s1, 0.85), width: 2.5, lift: -50 });
      path(space, circle([1, 0, 0, 1]), colors.muted, 1.8, { dash: [6, 5], lift: -10 });
      const right = Math.abs(ap[0] * aq[0] + ap[1] * aq[1]) < 1e-6;
      if (right) corner(ap, aq);
      space.arrow([0, 0], ap, colors.s1, { width: 4, name: at ? "σ₁u₁" : "A p", lift: 1 });
      space.arrow([0, 0], aq, colors.s2, { width: 4, name: at ? "σ₂u₂" : "A q", lift: 1 });
      space.arrow([0, 0], p, mix(colors.s1, colors.stage, 0.35), { width: 2.2, name: at ? "v₁" : "p", lift: 2 });
      space.arrow([0, 0], q, mix(colors.s2, colors.stage, 0.35), { width: 2.2, name: at ? "v₂" : "q", lift: 2 });
      if (!at) for (const [tip, color] of [[p, "s1"], [q, "s2"]]) space.handle(tip, colors[color]);
    } else {
      const now = progress(t);
      path(space, rim, colors.muted, 1.8, { dash: [6, 5], lift: -10 });
      space.polygon(circle(now), { fill: fade(colors.s1, 0.12), stroke: fade(colors.s1, 0.85), width: 2.5, lift: -50 });
      for (let k = 0; k < 24; k++) {
        const angle = (k / 24) * 2 * Math.PI + parts.angle;
        space.line([0, 0], apply(now, [Math.cos(angle), Math.sin(angle)]), fade(colors.s1, 0.28), 1, { lift: -20 });
      }
      const [v1, v2] = ends(parts.angle);
      const [p, q] = [apply(now, v1), apply(now, v2)];
      corner(p, q);
      space.arrow([0, 0], p, colors.s1, { width: 4, lift: 1 });
      space.arrow([0, 0], q, colors.s2, { width: 4, lift: 1 });
    }
    space.finish();
  }

  /** The little square of a right angle. */
  function corner(p, q) {
    const [x, y] = [Math.hypot(...p), Math.hypot(...q)];
    if (Math.min(x, y) < 0.05) return;
    const long = Math.min(0.16, 0.4 * Math.min(x, y));
    const [u, v] = [times(p, long / x), times(q, long / y)];
    path(space, [u, plus(u, v), v], colors.ink, 1.6, { lift: 3 });
  }

  change(0);
  return {
    frame(dt) {
      const moves = [walk.tick(dt), space.tick(dt)];
      if (moves.some(Boolean)) draw();
    },
    redraw: draw,
  };
}

/** Turns two columns or two rows of B, as `Turn` in svd_steps.rs. */
function turnB(b, [fromRight, p, q], angle) {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const out = [...b];
  for (let k = 0; k < 3; k++) {
    const [i, j] = fromRight ? [3 * k + p, 3 * k + q] : [3 * p + k, 3 * q + k];
    [out[i], out[j]] = [b[i] * c + b[j] * s, b[j] * c - b[i] * s];
  }
  return out;
}

/** How mathlib gets there: mirrors, then sweeps of small turns. */
function sweeps(root, lib) {
  let a = [...SOLID.mixed.a];
  const preset = buttons(root, SOLID, "mixed", (next) => {
    a = [...next];
    walk.restart();
    change(0);
  });
  const { picture, numbers } = split(root);
  const space = new Space(picture, "The shape that B makes of a ball, with the columns of B as arrows", { flat: false });
  space.view.yaw = -0.6;
  space.view.pitch = 0.32;
  note(picture)("What B makes of a ball. The arrows are the columns of B: where the three axes go. Drag to turn it.");
  const [first, second] = [gridRow(numbers), gridRow(numbers)];
  const grids = {
    A: matrixGrid(first, { name: "A", rows: 3, cols: 3, onEdit: edit }),
    B: matrixGrid(first, { name: "B, becomes Σ", rows: 3, cols: 3 }),
    U: matrixGrid(second, { name: "U", rows: 3, cols: 3 }),
    V: matrixGrid(second, { name: "V", rows: 3, cols: 3 }),
  };
  const walk = stepper(numbers, { show, interval: 3.4, move: 1.8 });
  const facts = readouts(numbers, { beside: "Largest number above the diagonal, sweep by sweep" });

  function edit(r, c, value) {
    a[3 * r + c] = value;
    preset.value = nameOf(SOLID, a);
    change();
  }

  function change(at) {
    const trace = new lib.WasmSvdSteps(3, 3, new Float64Array(a));
    const raw = Array.from({ length: trace.length }, (_, i) => ({
      action: trace.action(i), index: trace.index(i), b: Array.from(trace.b(i)), u: Array.from(trace.u(i)), v: Array.from(trace.v(i)),
      normal: Array.from(trace.normal(i)), turns: Array.from(trace.turns(i)),
    }));
    trace.free();
    walk.set(explain(raw), at);
  }

  function show(step) {
    const { action, index, b, u, v } = step;
    grids.A.set(a);
    grids.B.set(b, {
      mark: (r, c) => {
        if (action === "finish") return r === c ? "new" : "zero";
        if (action === "start") return "";
        if (action === "left") return c < index ? (r === c || r + 1 === c ? "done" : "zero") : c === index && r > c ? "zero" : r >= index ? "new" : "";
        if (action === "right") return (r > c && c <= index) || (r <= index && c > r + 1) ? "zero" : c > index ? "new" : "done";
        return r === c ? "done" : r + 1 === c ? (Math.abs(b[3 * r + c]) < 1e-9 ? "zero" : "col") : "zero";
      },
    });
    const both = action === "sweep" || action === "signs" || action === "finish";
    grids.U.set(u, { mark: (_, c) => ((action === "left" && c >= index) || both ? "new" : "") });
    grids.V.set(v, { mark: (_, c) => ((action === "right" && c > index) || both ? "new" : "") });
    facts.set({ beside: step.beside });
    draw();
  }

  /** B in the middle of a step, and the matrix whose shape is shown. */
  function between(step, t) {
    const from = step.from ?? step.b;
    if (t >= 1 || step === walk.from) return [step.b, step.b];
    if (step.action === "left") {
      const moved = from.map((x, i) => x - 2 * t * step.normal[Math.floor(i / 3)] * [0, 1, 2].reduce((sum, k) => sum + step.normal[k] * from[3 * k + (i % 3)], 0));
      return [moved, moved];
    }
    if (step.action === "right") {
      const moved = from.map((x, i) => x - 2 * t * step.normal[i % 3] * [0, 1, 2].reduce((sum, k) => sum + step.normal[k] * from[3 * Math.floor(i / 3) + k], 0));
      return [moved, from];
    }
    if (step.action === "sweep") {
      let [now, rest] = [from, t * (step.turns.length / 4)];
      for (let i = 0; rest > 0; i += 4, rest--) now = turnB(now, step.turns.slice(i, i + 3), step.turns[i + 3] * Math.min(1, rest));
      return [now, now];
    }
    const mixed = blend(from, step.b, t);
    return [mixed, step.b];
  }

  function draw() {
    const step = walk.to;
    if (!step) return;
    const { t } = walk;
    const [b, shape] = between(step, t);
    const reach = Math.max(0.5, Math.hypot(...a));
    space.aim([[-0.8, -0.65, -0.6], [0.8, 0.65, 0.65]].map((p) => times(p, reach)), { least: 0.5 });
    space.start();
    space.ground({ names: ["1", "2", "3"], reach });
    ellipsoid(space, shape, colors.s1, { alpha: 0.16 });
    if (step.action === "left") mirror(space, step.normal, reach * 0.72, colors.s3, 1 - 0.8 * t);
    for (let j = 0; j < 3; j++) {
      const tip = column(b, 3, j);
      if (Math.hypot(...tip) > 1e-6) space.arrow([0, 0, 0], tip, colors[THREE[j]], { width: 4, name: `b${SMALL[j]}`, lift: 1 });
    }
    space.finish();
  }

  change(0);
  return {
    frame(dt) {
      const moves = [walk.tick(dt), space.tick(dt)];
      if (moves.some(Boolean)) draw();
    },
    redraw: draw,
  };
}

const above = (b) => Math.max(Math.abs(b[1]), Math.abs(b[5]));

/** Adds the sentences, and joins the mirrors that only flip a sign. */
function explain(raw) {
  const steps = [];
  const sizes = [];
  let [from, sweep] = [raw[0].b, 0];
  for (const step of raw) {
    const alone = step.normal.filter((x) => Math.abs(x) > 1e-12).length === 1;
    const mirrors = step.action === "left" || step.action === "right";
    const last = steps.at(-1);
    if (mirrors && alone && last?.action === "signs") {
      Object.assign(last, { ...step, action: "signs", from: last.from, normal: [], turns: [] });
    } else {
      if (step.action === "sweep") sizes.push(above(step.b));
      steps.push({ ...step, from, sweep: step.action === "sweep" ? ++sweep : sweep, action: mirrors && alone ? "signs" : step.action });
    }
    if ((mirrors || step.action === "start") && step.action !== "sweep") sizes[0] = above(step.b);
    from = step.b;
  }
  for (const step of steps) {
    step.text = sentence(step);
    const seen = sizes.slice(0, step.sweep + 1).map((x) => (x < 1e-14 ? "0" : num(x)));
    step.beside = ["start", "left", "right"].includes(step.action) ? "–" : seen.join(" → ");
  }
  return steps;
}

function sentence({ action, index: i, b, turns, sweep }) {
  if (action === "start") return "B starts as A. The goal: each arrow on its own axis. Then only the diagonal of B is not zero, and it has the singular values.";
  if (action === "left")
    return i === 0
      ? "A mirror from the left moves the whole picture. It puts b₁ onto axis 1, as in a QR decomposition, and that clears column 1 below the diagonal."
      : `The next mirror from the left contains axis 1, so b₁ stays. It clears column ${i + 1} below the diagonal.`;
  if (action === "right")
    return "A mirror from the right mixes the columns b₂ and b₃. The shape stays where it is, and the two arrows only slide over it, until the last number of row 1 is zero.";
  if (action === "signs") return "Two more mirrors have only one number each, so they just flip signs. Now B has two diagonals left. No fixed number of mirrors can clear the upper one, so from here on it goes in rounds.";
  if (action === "sweep") {
    const count = turns.length / 4;
    const small = above(b);
    return `Sweep ${sweep}: ${count} small turns, one from the right and one from the left in alternation. The first aims at the smallest singular value, and the others repair what it disturbs. ${small < 1e-14 ? "The numbers above the diagonal are gone." : `Above the diagonal, at most ${num(small)} is left.`}`;
  }
  return `Make the values positive and sort them: σ = ${[b[0], b[4], b[8]].map((x) => num(x)).join(", ")}. They are the half axes of the shape.${b[8] < 1e-9 * b[0] ? " One is zero, so the shape is flat and the matrix does not have full rank." : ""}`;
}
