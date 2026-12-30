/** Damped least squares at the hand of a robot arm: the exact answer explodes, a damped one does not. */
import { View, colors, fade, mix } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { choice, controls, h, readouts, stage } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split, stepper } from "./matrix-grid.js";
import { Space, blend, plus, size, times } from "./space.js";
import { apply, circle, note, path } from "./space-view.js";

const LINKS = [1.1, 0.9];
const PRESETS = {
  straight: { name: "Arm almost straight", joints: [0.55, 0.08], b: [-0.7, 0.5] },
  bent: { name: "Bent arm", joints: [0.2, 1.7], b: [-0.5, -0.4] },
  close: { name: "Almost parallel columns", a: [1, 1, 0.9, 1], b: [0.3, 0.6] },
  flat: { name: "Parallel columns", a: [1, 0.5, 1, 0.5], b: [0.2, 0.7] },
};
/** For this many seconds, the picture shows how the arm would go on. */
const AHEAD = 0.25;

const round = (x) => Number(x.toFixed(3));
const short = (x) => Number(x.toFixed(2));

lab("sec-damped", (root, lib) => {
  let { joints, b } = structuredClone(PRESETS.straight);
  let [a, arm, lambda, now] = [null, null, 0.2, null];
  const preset = choice(root, "Example", Object.entries(PRESETS).map(([id, p]) => [id, p.name]), "straight", (id) => load(PRESETS[id]));
  const { picture, numbers } = split(root);
  picture.classList.add("tall-stage");
  const space = new Space(picture, "A robot arm, the wanted velocity b of its hand, and the velocity that the joints give it", { handles });
  const say = note(picture);
  const [first, second] = [gridRow(numbers), gridRow(numbers)];
  const grids = {
    A: matrixGrid(first, { name: "A | b", rows: 2, cols: 3, bar: 2, onEdit: edit }),
    x: matrixGrid(first, { name: "x", rows: 2, cols: 1 }),
    S: matrixGrid(second, { name: "A Aᵀ", rows: 2, cols: 2 }),
    y: matrixGrid(second, { name: "y", rows: 2, cols: 1 }),
  };
  const walk = stepper(numbers, { show, interval: 3.6, move: 1.1 });
  const bar = controls(numbers);
  bar.slider("Damping λ", { min: -2.5, max: 0.5, step: 0.05, value: Math.log10(lambda), format: (v) => num(round(10 ** v)) }, (v) => {
    lambda = 10 ** v;
    change(Math.max(4, walk.index));
  });
  const facts = readouts(numbers, { size: "Size of x: exact and damped", error: "Error of the damped x" });
  const charts = split(root);
  charts.picture.classList.add("low-stage");
  charts.numbers.classList.add("low-stage");
  const balance = new View(stage(charts.picture, "Curve of the error against the size of x for every damping"), { flat: true });
  note(charts.picture)("Every damping λ is one point of the curve. The knee is a good choice: x is already small, and the error is still small.");
  const gains = new View(stage(charts.numbers, "The factor from b to x for each singular value, with and without damping"), { flat: true });
  note(charts.numbers)("Dashed: without damping, the factor 1/σ grows without end. Solid: with damping, it falls back to zero for σ below λ.");

  function load(next) {
    b = [...next.b];
    joints = next.joints && [...next.joints];
    a = next.a && [...next.a];
    walk.restart();
    change(0);
  }

  function edit(r, c, value) {
    if (c === 2) b[r] = value;
    else {
      a = a.map((x, i) => (i === 2 * r + c ? value : round(x)));
      joints = null;
      preset.value = Object.keys(PRESETS).find((id) => String(PRESETS[id].a) === String(a)) ?? "";
    }
    change();
  }

  /** The hand moves the whole arm, and the tip of b changes what the hand should do. */
  function handles() {
    if (!now) return [];
    const hand = arm ? arm.hand : [0, 0];
    const list = [{ at: plus(hand, b), move: (p) => { b = plus(p, hand, -1).map(round); change(); } }];
    if (arm) list.push({ at: hand, move: reach });
    return list;
  }

  /** The two angles for a place of the hand, with the elbow on the same side. */
  function reach(p) {
    const [l1, l2] = LINKS;
    const far = Math.min(Math.max(size(p), l1 - l2 + 0.05), l1 + l2 - 1e-4);
    const bend = Math.acos((far * far - l1 * l1 - l2 * l2) / (2 * l1 * l2));
    joints = [Math.atan2(p[1], p[0]) - Math.atan2(l2 * Math.sin(bend), l1 + l2 * Math.cos(bend)), bend];
    preset.value = "";
    change();
  }

  function pose([shoulder, elbow]) {
    const all = Array.from(lib.twoLinkArm(...LINKS, shoulder, elbow));
    return { elbow: all.slice(0, 2), hand: all.slice(2, 4), jacobian: all.slice(4) };
  }

  function change(at) {
    arm = joints && pose(joints);
    if (arm) a = arm.jacobian;
    const [A, B] = [new Float64Array(a), new Float64Array(b)];
    const flat = Array.from(lib.singularDirections(2, 2, A, B));
    const directions = [0, 6].map((i) => ({ sigma: flat[i], share: flat[i + 1], u: flat.slice(i + 2, i + 4), v: flat.slice(i + 4, i + 6) }));
    const solved = new lib.WasmDampedSteps(2, 2, A, B, lambda);
    now = {
      directions, square: Array.from(solved.square()), damped: Array.from(solved.damped()),
      y: Array.from(solved.y()), x: Array.from(solved.x()), error: solved.error, size: solved.size,
    };
    solved.free();
    // Without damping: the share along each direction, divided by σ.
    const weak = directions[1].sigma < 1e-9 * directions[0].sigma;
    now.exact = weak ? null : directions.reduce((sum, d) => plus(sum, d.v, d.share / d.sigma), [0, 0]);
    facts.set({ size: `${now.exact ? num(round(size(now.exact))) : "none"} and ${num(round(now.size))}`, error: num(round(now.error)) });
    walk.set(sentences(), at);
    chart();
  }

  function sentences() {
    const { directions: [strong, weak], exact, x, y, damped } = now;
    const pair = (v) => `(${v.map((t) => num(round(t))).join(", ")})`;
    const [s, share] = [num(round(weak.sigma)), num(round(Math.abs(weak.share)))];
    const speed = arm ? " radians per second" : "";
    return [
      { kind: "task", text: arm
        ? "Each column of A is the velocity of the hand if only one joint turns. The hand should move with the velocity b. How fast must the joints turn, so that A x = b?"
        : "How much of each column must be added to reach b? This is A x = b." },
      { kind: "exact", text: !exact
        ? "Both columns lie on one line, and b does not. There is no exact answer at all."
        : size(exact) > 5 * size(b) / strong.sigma
          ? `The exact answer is x = ${pair(exact)}${speed}. Large numbers of opposite sign nearly cancel each other, only to make the small b.${arm ? " A real arm cannot do that, and it would whirl around." : " The smallest change of b changes them a lot."}`
          : `The exact answer is x = ${pair(exact)}${speed}. Here the columns point in clearly different directions, so nothing explodes and damping is not needed.` },
      { kind: "why", text: `Why? The ellipse shows A x for all x of size 1. In its short direction A reaches only σ₂ = ${s}. The part of b along it is ${share}, and dividing by σ₂ ${exact ? `gives ${num(round(Math.abs(weak.share / weak.sigma)))}` : "is not possible"}.` },
      { kind: "square", text: "So we ask for less: keep the error and x small together, ‖Ax − b‖² + λ²‖x‖². For this, mathlib first multiplies A by its transpose. In A Aᵀ, the same two directions have the strengths σ₁² and σ₂²." },
      { kind: "add", text: `Add λ² = ${num(Number((lambda * lambda).toPrecision(3)))} to the diagonal. Every direction gets stronger by this number, so none is close to zero any more. The strong direction hardly notices it.` },
      { kind: "solve", text: `Solve (A Aᵀ + λ²I) y = b. The matrix is symmetric and all its strengths are positive, so this is a job for Cholesky: y = ${pair(y)}.` },
      { kind: "answer", text: `The answer is x = Aᵀ y = ${pair(x)}${speed}. It misses b by ${num(round(now.error))}, which is the price for calm joints. Move λ, or drag b and ${arm ? "the hand" : "edit A"}.` },
    ].map((step) => ({ ...step, S: ["task", "exact", "why", "square"].includes(step.kind) ? now.square : damped }));
  }

  function show(step) {
    const { kind } = step;
    const late = ["solve", "answer"].includes(kind);
    const shown = kind === "exact" || kind === "why" ? now.exact : kind === "answer" ? now.x : null;
    grids.A.set([a[0], a[1], b[0], a[2], a[3], b[1]].map(short), { mark: (_, c) => (c === 0 ? "row" : c === 1 ? "col" : "new") });
    grids.x.set((shown ?? [NaN, NaN]).map(round), { mark: () => (shown ? (kind === "answer" ? "new" : "bad") : "") });
    grids.S.set(step.S.map((v) => Number(v.toPrecision(3))), {
      name: kind === "add" || late ? "A Aᵀ + λ²I" : "A Aᵀ",
      mark: (r, c) => (kind === "square" ? "new" : kind === "add" ? (r === c ? "new" : "") : late ? (r === c ? "pivot" : "row") : "dim"),
    });
    grids.y.set((late ? now.y : [NaN, NaN]).map(round), { mark: () => (late ? (kind === "solve" ? "new" : "col") : "") });
    say(kind === "why" ? "The ellipse: what the hand can do with joint speeds of size 1."
      : arm ? `Green: the wanted velocity b. Blue and orange: what the two joints add. Pale: the arm after up to ${AHEAD} seconds. Drag the hand or b.`
      : "Green: the goal b. Blue and orange: how much of each column is used.");
    draw();
  }

  function draw() {
    const step = walk.to;
    if (!step || !now) return;
    const { t } = walk;
    const hand = arm ? arm.hand : [0, 0];
    if (arm) space.aim([[-0.35, -0.35], [2.15, 1.75], [hand[0], Math.min(hand[1], -0.35)]], { least: 0.6 });
    else space.aim([[-0.5, -0.5], [1.5, 1.5], b, [a[0], a[2]], [a[1], a[3]]], { least: 0.6 });
    space.start();
    space.ground({ names: ["", ""], numbers: false });
    const columns = [[a[0], a[2]], [a[1], a[3]]];
    const { kind } = step;
    const early = kind === "exact" || kind === "why";
    const x = kind === "answer" ? now.x : kind === "exact" ? now.exact : null;
    if (arm && x) for (let k = 6; k >= 1; k--) limbs(pose(plus(joints, x, (AHEAD * k * t) / 6)), 0.12 + 0.055 * k);
    if (arm) limbs(arm, 1);
    const goal = plus(hand, b);
    if (kind === "why") {
      const rim = circle(a).map((p) => plus(p, hand));
      space.polygon(rim, { fill: fade(colors.s4, 0.14), stroke: colors.s4, width: 2, lift: 1 });
      now.directions.forEach((d, i) => {
        const tip = plus(hand, d.u, d.sigma);
        space.line(hand, tip, colors.s4, 3, { lift: 2 });
        if (i) space.label(space.pixel(plus(hand, d.u, d.sigma + 0.12)), "σ₂", colors.s4);
        else space.beside(hand, tip, "σ₁", colors.s4, goal);
      });
    }
    if (kind === "task") columns.forEach((c, i) => space.arrow(hand, plus(hand, c), colors[i ? "s2" : "s1"], { name: `a${"₁₂"[i]}`, lift: 2 }));
    if (x) {
      // One column after the other, each as long as its joint turns.
      const middle = plus(hand, columns[0], x[0] * t);
      const end = plus(middle, columns[1], x[1] * t);
      space.arrow(hand, middle, colors.s1, { width: 4.5, lift: 2 });
      space.arrow(middle, end, colors.s2, { width: 4.5, lift: 2 });
      if (!early) {
        space.line(end, plus(hand, b), colors.bad, 2.5, { dash: [5, 5], lift: 3 });
        space.dot(end, colors.ink, { radius: 4.5, lift: 4 });
      }
    }
    space.arrow(hand, goal, colors.s3, { width: 4, name: "b", lift: 5 });
    space.handle(goal, colors.s3);
    space.finish();
  }

  /** The two links and the joints of an arm. */
  function limbs({ elbow, hand }, strength) {
    const { view } = space;
    const [shoulder, middle, end] = [[0, 0], elbow, hand].map((p) => space.pixel(p));
    const wide = 0.17 * view.scale;
    view.push(-20 + strength, (c) => {
      c.lineCap = c.lineJoin = "round";
      c.strokeStyle = fade(colors.shape, strength);
      c.lineWidth = wide;
      c.beginPath();
      c.moveTo(...shoulder);
      c.lineTo(...middle);
      c.lineTo(...end);
      c.stroke();
      if (strength < 1) return;
      for (const [x, y] of [shoulder, middle, end]) {
        c.beginPath();
        c.arc(x, y, 0.3 * wide, 0, 7);
        c.fillStyle = colors.stage;
        c.fill();
        c.strokeStyle = colors.ink;
        c.lineWidth = 2;
        c.stroke();
      }
    });
  }

  function chart() {
    for (const view of [balance, gains]) {
      view.dirty = false;
      view.clear();
    }
    drawBalance();
    drawGains();
  }

  function drawBalance() {
    const powers = Array.from({ length: 121 }, (_, i) => -3 + i / 30);
    const flat = lib.dampedTradeOff(2, 2, new Float64Array(a), new Float64Array(b), Float64Array.from(powers, (p) => 10 ** p));
    const points = powers.map((_, i) => [Math.max(flat[2 * i + 1], 1e-3), flat[2 * i]]);
    const sizes = points.map((p) => p[0]);
    const ends = [Math.min(...sizes) / 1.3, Math.max(...sizes, 1) * 1.6];
    const most = Math.max(size(b), 1e-3);
    const plot = new Plot(balance, { x: ends, y: [0, most * 1.08], log: true, box: [48, 30, -18, -44] });
    const xs = [0.01, 0.1, 1, 10, 100, 1000].filter((v) => v > ends[0] && v < ends[1]);
    plot.axes({ x: "size of x", y: "error ‖Ax − b‖", xs });
    plot.line(points, colors.s1, 3);
    const at = [Math.max(now.size, 1e-3), now.error];
    const last = plot.px(at[0]) > plot.right - 70;
    plot.dot(at, 7, colors.s3);
    plot.label(plot.px(at[0]) + (last ? 0 : 10), plot.py(at[1]) - 12, `λ = ${num(round(lambda))}`, { color: colors.s3, align: last ? "center" : "left" });
    plot.label(plot.px(points[0][0]) - 16, plot.py(points[0][1]) - 7, "no damping", { color: colors.muted, align: "right", light: true });
    ["a lot of", "damping"].forEach((text, i) =>
      plot.label(plot.px(points.at(-1)[0]), plot.py(points.at(-1)[1]) + 36 + 15 * i, text, { color: colors.muted, light: true }));
  }

  function drawGains() {
    const { directions } = now;
    const wide = Math.max(directions[0].sigma, 3 * lambda) * 1.12;
    const top = Math.max(1 / (2 * lambda), 1 / Math.max(directions[0].sigma, 1e-3)) * 1.7;
    const plot = new Plot(gains, { x: [0, wide], y: [0, top], box: [48, 30, -18, -44] });
    plot.axes({ x: "singular value σ", y: "factor from b to x" });
    const grid = Array.from({ length: 160 }, (_, i) => ((i + 0.5) / 160) * wide);
    const beside = plot.px(1 / (top * (1 - 26 / (plot.bottom - plot.top)))) + 10;
    plot.clip(() => {
      plot.line(grid.filter((s) => 1 / s < top * 2).map((s) => [s, 1 / s]), colors.bad, 2, [6, 6]);
      plot.line([0, ...grid].map((s) => [s, lib.dampedGain(s, lambda)]), colors.s1, 3);
    });
    plot.stroke([[plot.px(lambda), plot.bottom], [plot.px(lambda), plot.py(1 / (2 * lambda))]], colors.muted, 1.3, [3, 4]);
    plot.label(plot.px(lambda) + 6, plot.bottom - 9, "σ = λ", { color: colors.muted, light: true });
    directions.forEach(({ sigma }, i) => {
      const [x, exact, calm] = [plot.px(sigma), 1 / sigma, lib.dampedGain(sigma, lambda)];
      const high = Math.max(plot.py(exact), plot.top);
      plot.stroke([[x, high], [x, plot.py(calm)]], fade(colors.s4, 0.7), 2);
      if (exact < top) plot.dot([sigma, exact], 5, colors.bad);
      else plot.label(beside, plot.top + 20, `up to ${sigma > 1e-9 ? num(Number(exact.toPrecision(3))) : "∞"}`, { color: colors.bad });
      plot.dot([sigma, calm], 6, colors.s4);
      plot.label(x + 9, plot.py(calm) - 9, i ? "σ₂" : "σ₁", { color: colors.s4 });
    });
  }

  load(PRESETS.straight);
  return {
    frame(dt) {
      const moves = [walk.tick(dt), space.tick(dt)];
      if (moves.some(Boolean)) draw();
      if (balance.dirty || gains.dirty) chart();
    },
    redraw() {
      draw();
      chart();
    },
  };
});
